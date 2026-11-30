//! A Laravel app's HTTP routes, read from its route files without running
//! them (opening a folder must not execute its code).
//!
//! A small PHP tokenizer and a reader for `Route::` call chains, covering
//! what the Laravel docs (Routing, Controllers) show:
//! - verbs: `get`, `post`, `put`, `patch`, `delete`, `options`, `query`
//!   (Laravel 13), `any`,
//!   `match`, `view`, `redirect`, `permanentRedirect`, `fallback`;
//!   `Volt::route`;
//! - resources: `resource`, `apiResource`, `resources`, `apiResources`,
//!   `softDeletableResources`, `singleton`, `apiSingleton`, nested
//!   (`photos.comments`), with `only`, `except`, `names`, `parameters`,
//!   `scoped`, `shallow`, `creatable`, `destroyable`;
//! - groups: `prefix`, `name`/`as`, `controller` chains and
//!   `Route::group([...], fn)`, nested; a group that loads a file
//!   (`->group(base_path('routes/webhooks.php'))`, also in `withRouting(then:)`)
//!   and `require __DIR__.'/auth.php'` pass their prefix on to that file.
//!
//! Routes made in loops, by packages or by macros aren't seen: this is
//! what the files say.

use std::collections::HashMap;

/// One route as written in a route file.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// "GET", "POST", "PUT|PATCH", "GET|POST", "ANY" …
    pub method: String,
    /// "/orders/{order}" (prefixes applied).
    pub uri: String,
    pub name: Option<String>,
    /// "OrderController@show", "MyDashboard", "Closure", "view: welcome" …
    pub action: String,
    /// 1-based line of the route in its file.
    pub line: usize,
    /// The file it is defined in, relative to the project (set by
    /// detection; empty from [`parse_routes`]).
    pub file: String,
}

impl Route {
    /// A GET route without parameters: it can be opened in a browser.
    pub fn openable(&self) -> bool {
        matches!(self.method.as_str(), "GET" | "ANY") && !self.uri.contains('{')
    }
}

/// The URI and name prefix routes get from the groups around them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scope {
    pub prefix: String,
    pub name: String,
}

/// What a route file says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub routes: Vec<Route>,
    /// Route files loaded from here (file name, e.g. `webhooks.php`) and
    /// the scope they get.
    pub includes: Vec<(String, Scope)>,
}

// ---------------------------------------------------------------- tokens

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Str(String),
    Ident(String),
    Var,
    /// `::`, `->`, `?->`, `=>` or one character.
    Punct(&'static str),
    Other(char),
}

struct Token {
    tok: Tok,
    at: usize,
}

const PUNCT: &[&str] = &[
    "::", "?->", "->", "=>", "(", ")", "[", "]", "{", "}", ",", ";", ".",
];

fn tokenize(text: &str) -> Vec<Token> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if text[i..].starts_with("//") || (c == b'#' && b.get(i + 1) != Some(&b'[')) {
            i = text[i..].find('\n').map_or(b.len(), |n| i + n);
        } else if text[i..].starts_with("/*") {
            i = text[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2);
        } else if c == b'\'' || c == b'"' {
            let start = i;
            let mut s = String::new();
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == b'\\' && i + 1 < b.len() && (b[i + 1] == c || b[i + 1] == b'\\') {
                    s.push(b[i + 1] as char);
                    i += 2;
                    continue;
                }
                let ch = text[i..].chars().next().unwrap_or(' ');
                s.push(ch);
                i += ch.len_utf8();
            }
            i += 1;
            out.push(Token {
                tok: Tok::Str(s),
                at: start,
            });
        } else if c == b'$' {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Token {
                tok: Tok::Var,
                at: start,
            });
        } else if c.is_ascii_alphabetic() || c == b'_' || c == b'\\' || c >= 0x80 {
            let start = i;
            while i < b.len()
                && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'\\' || b[i] >= 0x80)
            {
                i += 1;
            }
            out.push(Token {
                tok: Tok::Ident(text[start..i].to_string()),
                at: start,
            });
        } else if let Some(p) = PUNCT.iter().find(|p| text[i..].starts_with(**p)) {
            out.push(Token {
                tok: Tok::Punct(p),
                at: i,
            });
            i += p.len();
        } else {
            let ch = text[i..].chars().next().unwrap_or(' ');
            out.push(Token {
                tok: Tok::Other(ch),
                at: i,
            });
            i += ch.len_utf8();
        }
    }
    out
}

fn is_punct(t: Option<&Token>, p: &str) -> bool {
    matches!(t, Some(Token { tok: Tok::Punct(x), .. }) if *x == p)
}

fn ident(t: Option<&Token>) -> Option<&str> {
    match t {
        Some(Token {
            tok: Tok::Ident(s), ..
        }) => Some(s),
        _ => None,
    }
}

// ---------------------------------------------------------------- helpers

/// `a/b` + `c` → `a/b/c` (no leading or trailing slashes).
fn join(prefix: &str, uri: &str) -> String {
    [prefix, uri]
        .iter()
        .map(|s| s.trim_matches('/'))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// The short class name of `App\Http\Controllers\OrderController`.
fn short(class: &str) -> String {
    class.rsplit('\\').next().unwrap_or(class).to_string()
}

/// Laravel's resource parameter: `photos` → `photo`, `categories` →
/// `category`, `user-posts` → `user_post` (English names).
fn singular(word: &str) -> String {
    let w = word.replace('-', "_");
    if let Some(stem) = w.strip_suffix("ies") {
        format!("{stem}y")
    } else if w.ends_with("ss") || w.ends_with("us") {
        w
    } else if let Some(stem) = w.strip_suffix("ses").filter(|s| s.ends_with('s')) {
        format!("{stem}s")
    } else if let Some(stem) = w.strip_suffix('s') {
        stem.to_string()
    } else {
        w
    }
}

// ---------------------------------------------------------------- resources

#[derive(Debug, Clone, Copy, PartialEq)]
enum ResKind {
    Resource,
    Api,
    Singleton,
    ApiSingleton,
}

/// A resource call and the modifiers chained after it.
#[derive(Debug, Clone)]
struct ResSpec {
    kind: ResKind,
    /// (name, controller) — several for `resources([...])`.
    items: Vec<(String, String)>,
    only: Option<Vec<String>>,
    except: Vec<String>,
    names: HashMap<String, String>,
    /// `->names('photo')`: the base of every name.
    base_name: Option<String>,
    parameters: HashMap<String, String>,
    scoped: HashMap<String, String>,
    shallow: bool,
    creatable: bool,
    destroyable: bool,
    line: usize,
}

impl ResSpec {
    fn new(kind: ResKind, items: Vec<(String, String)>, line: usize) -> Self {
        ResSpec {
            kind,
            items,
            only: None,
            except: Vec::new(),
            names: HashMap::new(),
            base_name: None,
            parameters: HashMap::new(),
            scoped: HashMap::new(),
            shallow: false,
            creatable: false,
            destroyable: false,
            line,
        }
    }

    /// `{photo}` for the segment `photos` (with `parameters` and `scoped`).
    fn param(&self, seg: &str) -> String {
        let p = self
            .parameters
            .get(seg)
            .cloned()
            .unwrap_or_else(|| singular(seg));
        match self.scoped.get(&p) {
            Some(field) => format!("{{{p}:{field}}}"),
            None => format!("{{{p}}}"),
        }
    }

    fn routes(&self, scope: &Scope) -> Vec<Route> {
        let mut out = Vec::new();
        for (res, ctrl) in &self.items {
            let segs: Vec<&str> = res.split('.').filter(|s| !s.is_empty()).collect();
            let Some((last, parents)) = segs.split_last() else {
                continue;
            };
            let mut parent = String::new();
            for s in parents {
                parent = join(&join(&parent, s), &self.param(s));
            }
            let base = join(&parent, last);
            let item = join(&base, &self.param(last));
            // (action, verb, uri, shallow uri)
            let rows: Vec<(&str, &str, String)> = match self.kind {
                ResKind::Resource | ResKind::Api => {
                    let own = if self.shallow {
                        join(last, &self.param(last))
                    } else {
                        item.clone()
                    };
                    let mut v = vec![
                        ("index", "GET", base.clone()),
                        ("create", "GET", join(&base, "create")),
                        ("store", "POST", base.clone()),
                        ("show", "GET", own.clone()),
                        ("edit", "GET", join(&own, "edit")),
                        ("update", "PUT|PATCH", own.clone()),
                        ("destroy", "DELETE", own),
                    ];
                    if self.kind == ResKind::Api {
                        v.retain(|(a, _, _)| *a != "create" && *a != "edit");
                    }
                    v
                }
                ResKind::Singleton | ResKind::ApiSingleton => {
                    let api = self.kind == ResKind::ApiSingleton;
                    let mut v = Vec::new();
                    if self.creatable && !api {
                        v.push(("create", "GET", join(&base, "create")));
                    }
                    if self.creatable {
                        v.push(("store", "POST", base.clone()));
                    }
                    v.push(("show", "GET", base.clone()));
                    if !api {
                        v.push(("edit", "GET", join(&base, "edit")));
                    }
                    v.push(("update", "PUT|PATCH", base.clone()));
                    if self.creatable || self.destroyable {
                        v.push(("destroy", "DELETE", base.clone()));
                    }
                    v
                }
            };
            for (action, verb, uri) in rows {
                if self
                    .only
                    .as_ref()
                    .is_some_and(|o| !o.iter().any(|x| x == action))
                    || self.except.iter().any(|x| x == action)
                {
                    continue;
                }
                let shallow_own = self.shallow
                    && matches!(self.kind, ResKind::Resource | ResKind::Api)
                    && matches!(action, "show" | "edit" | "update" | "destroy");
                let name = match (self.names.get(action), &self.base_name) {
                    (Some(n), _) => n.clone(),
                    (None, Some(b)) => format!("{b}.{action}"),
                    (None, None) if shallow_own => format!("{last}.{action}"),
                    (None, None) => format!("{res}.{action}"),
                };
                out.push(Route {
                    method: verb.into(),
                    uri: format!("/{}", join(&scope.prefix, &uri)),
                    name: Some(format!("{}{name}", scope.name)),
                    action: if ctrl.is_empty() {
                        action.to_string()
                    } else {
                        format!("{ctrl}@{action}")
                    },
                    line: self.line,
                    file: String::new(),
                });
            }
        }
        out
    }
}

// ---------------------------------------------------------------- reading

#[derive(Debug, Clone, Default)]
struct Ctx {
    scope: Scope,
    controller: Option<String>,
}

/// Group closures nested deeper than this aren't read (a crafted file
/// must not overflow the stack).
const MAX_DEPTH: usize = 64;
/// Tokens scanned in all (bracket matching included) before reading stops:
/// unbalanced brackets in a huge file must not take quadratic time.
const MAX_WORK: usize = 20_000_000;

struct Reader<'a> {
    toks: &'a [Token],
    lines: Vec<usize>,
    out: Parsed,
    depth: usize,
    work: std::cell::Cell<usize>,
}

const VERBS: &[&str] = &[
    "get",
    "post",
    "put",
    "patch",
    "delete",
    "options",
    // Laravel 13: the QUERY verb.
    "query",
    "any",
    "match",
    "view",
    "redirect",
    "permanentRedirect",
    "fallback",
];

/// What a chain has made so far.
enum Made {
    Nothing,
    /// Plain routes from `out.routes[from..]`.
    Routes(usize),
    Resource(Box<ResSpec>),
}

impl Reader<'_> {
    fn line(&self, i: usize) -> usize {
        let at = self.toks.get(i).map_or(0, |t| t.at);
        self.lines.partition_point(|s| *s <= at)
    }

    /// The index of the bracket closing the one at `open` (or `end`).
    fn closing(&self, open: usize, end: usize) -> usize {
        let end = self.closing_at(open, end);
        self.work
            .set(self.work.get() + end.saturating_sub(open) + 1);
        end
    }

    fn closing_at(&self, open: usize, end: usize) -> usize {
        let mut depth = 0i32;
        for (j, t) in self.toks.iter().enumerate().take(end).skip(open) {
            match &t.tok {
                Tok::Punct("(" | "[" | "{") => depth += 1,
                Tok::Punct(")" | "]" | "}") => {
                    depth -= 1;
                    if depth == 0 {
                        return j;
                    }
                }
                _ => {}
            }
        }
        end
    }

    /// Top-level comma-separated token ranges in `from..to`.
    fn args(&self, from: usize, to: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let (mut start, mut j) = (from, from);
        while j < to {
            match &self.toks[j].tok {
                Tok::Punct("(" | "[" | "{") => j = self.closing(j, to) + 1,
                Tok::Punct(",") => {
                    out.push((start, j));
                    j += 1;
                    start = j;
                }
                _ => j += 1,
            }
        }
        if start < to {
            out.push((start, to));
        }
        out
    }

    /// A named argument (`name: 'x'`) without its name.
    fn value_range(&self, (a, b): (usize, usize)) -> (usize, usize) {
        if ident(self.toks.get(a)).is_some()
            && matches!(
                self.toks.get(a + 1),
                Some(Token {
                    tok: Tok::Other(':'),
                    ..
                })
            )
        {
            (a + 2, b)
        } else {
            (a, b)
        }
    }

    fn string(&self, r: (usize, usize)) -> Option<String> {
        let (a, b) = self.value_range(r);
        match &self.toks[a..b] {
            [Token {
                tok: Tok::Str(s), ..
            }] => Some(s.clone()),
            _ => None,
        }
    }

    /// `Foo::class` → "Foo".
    fn class(&self, r: (usize, usize)) -> Option<String> {
        let (a, b) = self.value_range(r);
        match &self.toks[a..b] {
            [Token {
                tok: Tok::Ident(c), ..
            }, Token {
                tok: Tok::Punct("::"),
                ..
            }, Token {
                tok: Tok::Ident(k), ..
            }] if k == "class" => Some(short(c)),
            _ => None,
        }
    }

    /// Strings of a `['a', 'b']` (or a single `'a'`) argument.
    fn strings(&self, r: (usize, usize)) -> Vec<String> {
        let (a, b) = self.value_range(r);
        if !is_punct(self.toks.get(a), "[") {
            return self.string((a, b)).into_iter().collect();
        }
        self.args(a + 1, b.saturating_sub(1))
            .into_iter()
            .filter_map(|r| self.string(r))
            .collect()
    }

    /// `'key' => value` pairs of an array argument.
    fn pairs(&self, r: (usize, usize)) -> Vec<(String, (usize, usize))> {
        let (a, b) = self.value_range(r);
        if !is_punct(self.toks.get(a), "[") {
            return Vec::new();
        }
        self.args(a + 1, b.saturating_sub(1))
            .into_iter()
            .filter_map(|(x, y)| {
                let key = self.string((x, (x + 1).min(y)))?;
                is_punct(self.toks.get(x + 1), "=>").then_some((key, (x + 2, y)))
            })
            .collect()
    }

    fn string_map(&self, r: (usize, usize)) -> HashMap<String, String> {
        self.pairs(r)
            .into_iter()
            .filter_map(|(k, v)| Some((k, self.string(v)?)))
            .collect()
    }

    /// A route file named in an argument (`base_path('routes/x.php')`,
    /// `__DIR__.'/x.php'`): its file name.
    fn file_arg(&self, (a, b): (usize, usize)) -> Option<String> {
        self.toks[a..b].iter().find_map(|t| match &t.tok {
            Tok::Str(s) if s.ends_with(".php") => {
                Some(s.rsplit('/').next().unwrap_or(s).to_string())
            }
            _ => None,
        })
    }

    /// What a route runs, from its handler argument.
    fn action(&self, r: Option<(usize, usize)>, ctx: &Ctx) -> String {
        let Some(r) = r else {
            return String::new();
        };
        let (a, b) = self.value_range(r);
        if let Some(c) = self.class((a, b)) {
            return c;
        }
        if let Some(s) = self.string((a, b)) {
            return match &ctx.controller {
                Some(c) if !s.contains('@') => format!("{c}@{s}"),
                _ => short(&s),
            };
        }
        if is_punct(self.toks.get(a), "[") {
            let parts = self.args(a + 1, b.saturating_sub(1));
            let class = parts.first().and_then(|p| self.class(*p));
            if let (Some(c), Some(m)) = (&class, parts.get(1).and_then(|p| self.string(*p))) {
                return format!("{c}@{m}");
            }
            if let Some(c) = class {
                return c;
            }
        }
        if matches!(ident(self.toks.get(a)), Some("function" | "fn" | "static")) {
            return "Closure".into();
        }
        String::new()
    }

    fn push(&mut self, method: String, uri: &str, action: String, line: usize, ctx: &Ctx) {
        self.out.routes.push(Route {
            method,
            uri: format!("/{}", join(&ctx.scope.prefix, uri)),
            // Laravel names a route in a named group after the group even
            // without a `->name()` of its own.
            name: (!ctx.scope.name.is_empty()).then(|| ctx.scope.name.clone()),
            action,
            line,
            file: String::new(),
        });
    }

    /// Group options of `Route::group(['prefix' => …, 'as' => …], fn)`.
    fn group_array(&self, arg: (usize, usize), ctx: &mut Ctx) {
        for (k, v) in self.pairs(arg) {
            match k.as_str() {
                "prefix" => {
                    if let Some(s) = self.string(v) {
                        ctx.scope.prefix = join(&ctx.scope.prefix, &s);
                    }
                }
                "as" => {
                    if let Some(s) = self.string(v) {
                        ctx.scope.name.push_str(&s);
                    }
                }
                "controller" => ctx.controller = self.class(v),
                _ => {}
            }
        }
    }

    /// The `{ … }` of a closure among `args`.
    fn closure_body(&self, args: &[(usize, usize)]) -> Option<(usize, usize)> {
        args.iter().find_map(|&(a, b)| {
            let a = self.value_range((a, b)).0;
            if !matches!(ident(self.toks.get(a)), Some("function" | "static")) {
                return None;
            }
            let open = (a..b).find(|j| is_punct(self.toks.get(*j), "{"))?;
            Some((open + 1, self.closing(open, b)))
        })
    }

    /// The routes of a resource call, or `None` if `name` isn't one.
    fn resource_call(&self, name: &str, args: &[(usize, usize)], line: usize) -> Option<ResSpec> {
        let kind = match name {
            "resource" | "resources" | "softDeletableResources" => ResKind::Resource,
            "apiResource" | "apiResources" => ResKind::Api,
            "singleton" => ResKind::Singleton,
            "apiSingleton" => ResKind::ApiSingleton,
            _ => return None,
        };
        let items = if name.ends_with('s') && name != "singleton" {
            self.pairs(*args.first()?)
                .into_iter()
                .map(|(k, v)| (k, self.class(v).unwrap_or_default()))
                .collect()
        } else {
            let res = self.string(*args.first()?)?;
            let ctrl = args.get(1).and_then(|a| self.class(*a)).unwrap_or_default();
            vec![(res, ctrl)]
        };
        Some(ResSpec::new(kind, items, line))
    }

    /// A verb route (`get`, `match`, `view` …); returns whether it made one.
    fn verb_call(&mut self, v: &str, args: &[(usize, usize)], line: usize, ctx: &Ctx) -> bool {
        if v == "fallback" {
            let action = self.action(args.first().copied(), ctx);
            self.push("GET".into(), "{fallbackPlaceholder}", action, line, ctx);
            return true;
        }
        let uri_at = usize::from(v == "match");
        let Some(uri) = args.get(uri_at).and_then(|a| self.string(*a)) else {
            return false;
        };
        let second = |r: &Self| args.get(1).and_then(|a| r.string(*a)).unwrap_or_default();
        let (method, action) = match v {
            "match" => (
                args.first()
                    .map(|a| self.strings(*a))
                    .unwrap_or_default()
                    .iter()
                    .map(|m| m.to_uppercase())
                    .collect::<Vec<_>>()
                    .join("|"),
                self.action(args.get(2).copied(), ctx),
            ),
            "view" => ("GET".into(), format!("view: {}", second(self))),
            "redirect" | "permanentRedirect" => ("ANY".into(), format!("→ {}", second(self))),
            _ => (v.to_uppercase(), self.action(args.get(1).copied(), ctx)),
        };
        self.push(method, &uri, action, line, ctx);
        true
    }

    /// A `Route::a(…)->b(…)…` chain starting at the method name `i`;
    /// returns the index after it.
    fn chain(&mut self, mut i: usize, end: usize, outer: &Ctx) -> usize {
        let mut ctx = outer.clone();
        let mut made = Made::Nothing;
        let next = loop {
            let Some(name) = ident(self.toks.get(i)).map(str::to_string) else {
                break i;
            };
            if !is_punct(self.toks.get(i + 1), "(") {
                break i + 1;
            }
            let close = self.closing(i + 1, end);
            let args = self.args(i + 2, close);
            let line = self.line(i);
            let first = args.first().copied();
            match (name.as_str(), &mut made) {
                ("prefix", Made::Nothing) => {
                    if let Some(s) = first.and_then(|a| self.string(a)) {
                        ctx.scope.prefix = join(&ctx.scope.prefix, &s);
                    }
                }
                ("name" | "as", Made::Nothing) => {
                    if let Some(s) = first.and_then(|a| self.string(a)) {
                        ctx.scope.name.push_str(&s);
                    }
                }
                ("name" | "as", Made::Routes(from)) => {
                    if let Some(s) = first.and_then(|a| self.string(a)) {
                        let n = format!("{}{s}", ctx.scope.name);
                        for r in &mut self.out.routes[*from..] {
                            r.name = Some(n.clone());
                        }
                    }
                }
                ("controller", Made::Nothing) => {
                    if let Some(c) = first.and_then(|a| self.class(a)) {
                        ctx.controller = Some(c);
                    }
                }
                ("group", Made::Nothing) => {
                    let mut inner = ctx.clone();
                    if args.len() > 1 {
                        self.group_array(args[0], &mut inner);
                    }
                    if let Some((a, b)) = self.closure_body(&args) {
                        self.depth += 1;
                        self.block(a, b, &inner);
                        self.depth -= 1;
                    } else if let Some(f) = args.last().and_then(|a| self.file_arg(*a)) {
                        self.out.includes.push((f, inner.scope));
                    }
                }
                ("only", Made::Resource(r)) => {
                    r.only = Some(args.iter().flat_map(|a| self.strings(*a)).collect());
                }
                ("except", Made::Resource(r)) => {
                    r.except = args.iter().flat_map(|a| self.strings(*a)).collect();
                }
                ("names", Made::Resource(r)) => match first.and_then(|a| self.string(a)) {
                    Some(b) => r.base_name = Some(b),
                    None => r.names = first.map(|a| self.string_map(a)).unwrap_or_default(),
                },
                ("parameters", Made::Resource(r)) => {
                    r.parameters = first.map(|a| self.string_map(a)).unwrap_or_default();
                }
                ("scoped", Made::Resource(r)) => {
                    r.scoped = first.map(|a| self.string_map(a)).unwrap_or_default();
                }
                ("shallow", Made::Resource(r)) => r.shallow = true,
                ("creatable", Made::Resource(r)) => r.creatable = true,
                ("destroyable", Made::Resource(r)) => r.destroyable = true,
                (v, Made::Nothing) => {
                    if let Some(spec) = self.resource_call(v, &args, line) {
                        made = Made::Resource(Box::new(spec));
                    } else if VERBS.contains(&v) {
                        let from = self.out.routes.len();
                        if self.verb_call(v, &args, line, &ctx) {
                            made = Made::Routes(from);
                        }
                    }
                }
                _ => {}
            }
            let after = close + 1;
            if is_punct(self.toks.get(after), "->") || is_punct(self.toks.get(after), "?->") {
                i = after + 1;
            } else {
                break after;
            }
        };
        if let Made::Resource(spec) = made {
            let routes = spec.routes(&ctx.scope);
            self.out.routes.extend(routes);
        }
        next
    }

    /// Every route in `from..to`.
    fn block(&mut self, from: usize, to: usize, ctx: &Ctx) {
        if self.depth > MAX_DEPTH {
            return;
        }
        let mut i = from;
        while i < to && self.work.get() < MAX_WORK {
            self.work.set(self.work.get() + 1);
            let facade = ident(self.toks.get(i)).map(short);
            let static_call = is_punct(self.toks.get(i + 1), "::");
            match facade.as_deref() {
                Some("Route") if static_call => {
                    i = self.chain(i + 2, to, ctx).max(i + 1);
                }
                Some("Volt") if static_call && ident(self.toks.get(i + 2)) == Some("route") => {
                    i = self.volt(i, to, ctx);
                }
                Some("require" | "require_once" | "include" | "include_once") => {
                    let end = (i..to)
                        .find(|j| is_punct(self.toks.get(*j), ";"))
                        .unwrap_or(to);
                    if let Some(f) = self.file_arg((i + 1, end)) {
                        self.out.includes.push((f, ctx.scope.clone()));
                    }
                    i = end;
                }
                _ => i += 1,
            }
        }
    }

    /// `Volt::route('/uri', 'component')->name('…')` at `i`.
    fn volt(&mut self, i: usize, to: usize, ctx: &Ctx) -> usize {
        if !is_punct(self.toks.get(i + 3), "(") {
            return i + 3;
        }
        let close = self.closing(i + 3, to);
        let args = self.args(i + 4, close);
        let Some(uri) = args.first().and_then(|a| self.string(*a)) else {
            return close + 1;
        };
        let comp = args
            .get(1)
            .and_then(|a| self.string(*a))
            .unwrap_or_default();
        let line = self.line(i);
        let at = self.out.routes.len();
        self.push("GET".into(), &uri, format!("Volt: {comp}"), line, ctx);
        let mut j = close + 1;
        while is_punct(self.toks.get(j), "->") && is_punct(self.toks.get(j + 2), "(") {
            let c = self.closing(j + 2, to);
            if ident(self.toks.get(j + 1)) == Some("name") {
                if let Some(n) = self.args(j + 3, c).first().and_then(|a| self.string(*a)) {
                    self.out.routes[at].name = Some(format!("{}{n}", ctx.scope.name));
                }
            }
            j = c + 1;
        }
        j
    }
}

/// The routes of one route file in `scope` (`api` for `routes/api.php`),
/// and the route files it loads.
pub fn parse_routes(text: &str, scope: &Scope) -> Parsed {
    let toks = tokenize(text);
    let mut lines = vec![0];
    lines.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let mut r = Reader {
        toks: &toks,
        lines,
        out: Parsed::default(),
        depth: 0,
        work: std::cell::Cell::new(0),
    };
    let ctx = Ctx {
        scope: Scope {
            prefix: scope.prefix.trim_matches('/').to_string(),
            name: scope.name.clone(),
        },
        controller: None,
    };
    r.block(0, toks.len(), &ctx);
    r.out
}

/// The API prefix set in `bootstrap/app.php` (`apiPrefix: 'api/v1'`),
/// `api` if none.
pub fn api_prefix(bootstrap: Option<&str>) -> String {
    bootstrap
        .and_then(|t| {
            let at = t.find("apiPrefix")?;
            let rest = t[at + "apiPrefix".len()..].trim_start().strip_prefix(':')?;
            match tokenize(rest).into_iter().next()?.tok {
                Tok::Str(s) => Some(s.trim_matches('/').to_string()),
                _ => None,
            }
        })
        .unwrap_or_else(|| "api".into())
}

/// The health check URI of `withRouting(health: '/up')`, if set.
pub fn health_uri(bootstrap: &str) -> Option<String> {
    let toks = tokenize(bootstrap);
    toks.windows(3)
        .find_map(|w| match (&w[0].tok, &w[1].tok, &w[2].tok) {
            (Tok::Ident(k), Tok::Other(':'), Tok::Str(s)) if k == "health" => {
                Some(format!("/{}", s.trim_matches('/')))
            }
            _ => None,
        })
}

/// `APP_URL` from a `.env` text, without a trailing slash.
pub fn app_url(env: &str) -> Option<String> {
    env.lines().find_map(|l| {
        let v = l
            .trim()
            .strip_prefix("APP_URL")?
            .trim_start()
            .strip_prefix('=')?;
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
        (v.starts_with("http://") || v.starts_with("https://"))
            .then(|| v.trim_end_matches('/').to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(text: &str, prefix: &str) -> Vec<String> {
        let scope = Scope {
            prefix: prefix.into(),
            name: String::new(),
        };
        parse_routes(text, &scope)
            .routes
            .iter()
            .map(|r| {
                format!(
                    "{} {} {} {}",
                    r.method,
                    r.uri,
                    r.name.as_deref().unwrap_or("-"),
                    r.action
                )
            })
            .collect()
    }

    #[test]
    fn verbs_groups_and_names() {
        let text = r#"<?php
use App\Http\Controllers\OrderController;
// Route::get('/commented', fn () => 1);
/* Route::get('/block') */
Route::get('/', function () {
    return view('welcome'); // Route::get('/inner')
})->name('home');
Route::post('login', [AuthController::class, 'login'])->middleware('throttle')->name('login');
Route::prefix('admin')->name('admin.')->middleware(['auth'])->group(function () {
    Route::get('/users/{user}', UserShow::class)->name('users.show')->whereNumber('user');
    Route::controller(OrderController::class)->prefix('orders')->group(function () {
        Route::delete('{order}', 'destroy')->name('orders.destroy');
    });
});
Route::group(['prefix' => 'legacy', 'as' => 'legacy.'], function () {
    Route::match(['get', 'post'], 'form', 'FormController@handle')->name('form');
});
Route::domain('{account}.example.com')->group(function () {
    Route::get('/user/{id?}', fn (string $id) => $id);
});
Route::view('/about', 'pages.about', ['name' => 'Taylor']);
Route::redirect('/here', '/there', 301);
Route::permanentRedirect('/old', '/new');
Route::any('/hook', HookController::class);
Route::options('/cors', fn () => 1);
Route::query('/search', SearchController::class);
Route::middleware('auth')->get('/me', MeController::class);
Route::fallback(function () { return 404; });
"#;
        assert_eq!(
            show(text, ""),
            [
                "GET / home Closure",
                "POST /login login AuthController@login",
                "GET /admin/users/{user} admin.users.show UserShow",
                "DELETE /admin/orders/{order} admin.orders.destroy OrderController@destroy",
                "GET|POST /legacy/form legacy.form FormController@handle",
                "GET /user/{id?} - Closure",
                "GET /about - view: pages.about",
                "ANY /here - → /there",
                "ANY /old - → /new",
                "ANY /hook - HookController",
                "OPTIONS /cors - Closure",
                "QUERY /search - SearchController",
                "GET /me - MeController",
                "GET /{fallbackPlaceholder} - Closure",
            ]
        );
    }

    #[test]
    fn resources_as_in_the_docs() {
        let text = r#"<?php
Route::resource('photos', PhotoController::class);
Route::apiResource('categories', CategoryController::class)->only(['index', 'show']);
Route::resource('users', AdminUserController::class)->parameters(['users' => 'admin_user'])->only('show');
Route::resource('posts.comments', CommentController::class)->scoped(['comment' => 'slug'])->only(['show']);
Route::resource('photos.notes', NoteController::class)->shallow();
Route::resource('tags', TagController::class)->except(['create', 'edit', 'store', 'update', 'destroy', 'index'])->names(['show' => 'tags.view']);
Route::resources(['videos' => VideoController::class, 'songs' => SongController::class]);
"#;
        let r = show(text, "");
        assert_eq!(
            r[..7],
            [
                "GET /photos photos.index PhotoController@index",
                "GET /photos/create photos.create PhotoController@create",
                "POST /photos photos.store PhotoController@store",
                "GET /photos/{photo} photos.show PhotoController@show",
                "GET /photos/{photo}/edit photos.edit PhotoController@edit",
                "PUT|PATCH /photos/{photo} photos.update PhotoController@update",
                "DELETE /photos/{photo} photos.destroy PhotoController@destroy",
            ]
        );
        assert_eq!(
            r[7..11],
            [
                "GET /categories categories.index CategoryController@index",
                "GET /categories/{category} categories.show CategoryController@show",
                "GET /users/{admin_user} users.show AdminUserController@show",
                "GET /posts/{post}/comments/{comment:slug} posts.comments.show CommentController@show",
            ]
        );
        // Shallow nesting: the docs' table.
        assert_eq!(
            r[11..18],
            [
                "GET /photos/{photo}/notes photos.notes.index NoteController@index",
                "GET /photos/{photo}/notes/create photos.notes.create NoteController@create",
                "POST /photos/{photo}/notes photos.notes.store NoteController@store",
                "GET /notes/{note} notes.show NoteController@show",
                "GET /notes/{note}/edit notes.edit NoteController@edit",
                "PUT|PATCH /notes/{note} notes.update NoteController@update",
                "DELETE /notes/{note} notes.destroy NoteController@destroy",
            ]
        );
        assert_eq!(r[18], "GET /tags/{tag} tags.view TagController@show");
        assert_eq!(r.len(), 19 + 14);
        assert_eq!(r[19], "GET /videos videos.index VideoController@index");
        assert_eq!(r[26], "GET /songs songs.index SongController@index");
    }

    #[test]
    fn singletons_as_in_the_docs() {
        let text = r#"<?php
Route::singleton('profile', ProfileController::class);
Route::singleton('photos.thumbnail', ThumbnailController::class)->creatable();
Route::singleton('avatar', AvatarController::class)->destroyable();
Route::apiSingleton('settings', SettingsController::class);
Route::apiSingleton('photos.cover', CoverController::class)->creatable();
"#;
        assert_eq!(
            show(text, ""),
            [
                "GET /profile profile.show ProfileController@show",
                "GET /profile/edit profile.edit ProfileController@edit",
                "PUT|PATCH /profile profile.update ProfileController@update",
                "GET /photos/{photo}/thumbnail/create photos.thumbnail.create ThumbnailController@create",
                "POST /photos/{photo}/thumbnail photos.thumbnail.store ThumbnailController@store",
                "GET /photos/{photo}/thumbnail photos.thumbnail.show ThumbnailController@show",
                "GET /photos/{photo}/thumbnail/edit photos.thumbnail.edit ThumbnailController@edit",
                "PUT|PATCH /photos/{photo}/thumbnail photos.thumbnail.update ThumbnailController@update",
                "DELETE /photos/{photo}/thumbnail photos.thumbnail.destroy ThumbnailController@destroy",
                "GET /avatar avatar.show AvatarController@show",
                "GET /avatar/edit avatar.edit AvatarController@edit",
                "PUT|PATCH /avatar avatar.update AvatarController@update",
                "DELETE /avatar avatar.destroy AvatarController@destroy",
                "GET /settings settings.show SettingsController@show",
                "PUT|PATCH /settings settings.update SettingsController@update",
                "POST /photos/{photo}/cover photos.cover.store CoverController@store",
                "GET /photos/{photo}/cover photos.cover.show CoverController@show",
                "PUT|PATCH /photos/{photo}/cover photos.cover.update CoverController@update",
                "DELETE /photos/{photo}/cover photos.cover.destroy CoverController@destroy",
            ]
        );
    }

    #[test]
    fn included_files_get_their_scope() {
        let bootstrap = r#"<?php
return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        apiPrefix: 'api/admin',
        health: '/up',
        then: function () {
            Route::middleware('api')
                ->prefix('webhooks')
                ->name('webhooks.')
                ->group(base_path('routes/webhooks.php'));
        },
    )->create();
"#;
        let p = parse_routes(bootstrap, &Scope::default());
        assert!(p.routes.is_empty());
        assert_eq!(
            p.includes,
            [(
                "webhooks.php".to_string(),
                Scope {
                    prefix: "webhooks".into(),
                    name: "webhooks.".into()
                }
            )]
        );
        assert_eq!(api_prefix(Some(bootstrap)), "api/admin");
        assert_eq!(health_uri(bootstrap).as_deref(), Some("/up"));
        assert_eq!(health_uri("->withRouting(web: 'x')"), None);
        assert_eq!(api_prefix(None), "api");
        let web = "<?php\nRoute::prefix('app')->group(function () {\n    require __DIR__.'/auth.php';\n});\n";
        assert_eq!(
            parse_routes(web, &Scope::default()).includes,
            [(
                "auth.php".to_string(),
                Scope {
                    prefix: "app".into(),
                    name: String::new()
                }
            )]
        );
        let scope = Scope {
            prefix: "webhooks".into(),
            name: "webhooks.".into(),
        };
        let r = parse_routes(
            "<?php Route::post('stripe', StripeHook::class)->name('stripe');",
            &scope,
        );
        assert_eq!(r.routes[0].uri, "/webhooks/stripe");
        assert_eq!(r.routes[0].name.as_deref(), Some("webhooks.stripe"));
    }

    #[test]
    fn lines_volt_and_odd_input() {
        let text = "<?php\n\nRoute::get('/a', A::class);\n\n\nVolt::route('/b', 'pages.b')->name('b');\nRoute::get(\nRoute::\n";
        let r = parse_routes(text, &Scope::default()).routes;
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].line, r[1].line), (3, 6));
        assert_eq!(r[1].action, "Volt: pages.b");
        assert_eq!(r[1].name.as_deref(), Some("b"));
        assert!(r[0].openable());
        assert!(parse_routes("", &Scope::default()).routes.is_empty());
        assert!(
            parse_routes("<?php $x = 'Route::get(\"/no\")';", &Scope::default())
                .routes
                .is_empty()
        );
    }

    /// Crafted files: deep nesting doesn't overflow the stack, unbalanced
    /// brackets in a big file don't take quadratic time.
    #[test]
    fn crafted_files_stay_cheap() {
        let deep = format!(
            "<?php\n{}Route::get('/deep', D::class);{}",
            "Route::prefix('a')->group(function () {\n".repeat(20_000),
            "});".repeat(20_000)
        );
        let t = std::time::Instant::now();
        let r = parse_routes(&deep, &Scope::default());
        assert!(r.routes.is_empty(), "below the depth limit");
        let open = "Route::get('/x', [A::class, (".repeat(100_000);
        assert!(parse_routes(&open, &Scope::default()).routes.len() <= 100_000);
        assert!(
            t.elapsed() < std::time::Duration::from_secs(10),
            "{:?}",
            t.elapsed()
        );
        // Normal nesting still works.
        let ok = "<?php Route::prefix('a')->group(function () { Route::prefix('b')->group(function () { Route::get('c', C::class); }); });";
        assert_eq!(parse_routes(ok, &Scope::default()).routes[0].uri, "/a/b/c");
    }

    #[test]
    fn singular_and_app_url() {
        assert_eq!(singular("categories"), "category");
        assert_eq!(singular("user-posts"), "user_post");
        assert_eq!(singular("addresses"), "address");
        assert_eq!(singular("status"), "status");
        assert_eq!(
            app_url("APP_NAME=x\nAPP_URL=\"https://shop.test/\"\n").as_deref(),
            Some("https://shop.test")
        );
        assert_eq!(app_url("APP_URL=\n"), None);
    }
}
