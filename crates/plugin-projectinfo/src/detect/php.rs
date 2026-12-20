//! Laravel (standard commands, the app's own Artisan commands, routes)
//! and Composer scripts.

use super::*;

/// (name, command, description, icon)
fn laravel_commands() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    vec![
        ("serve", "php artisan serve", tr!("desc.serve"), "globe"),
        (
            "migrate",
            "php artisan migrate",
            tr!("desc.migrate"),
            "database",
        ),
        (
            "migrate:fresh --seed",
            "php artisan migrate:fresh --seed",
            tr!("desc.migrate_fresh"),
            "database",
        ),
        ("test", "php artisan test", tr!("desc.tests"), "check"),
        (
            "tinker",
            "php artisan tinker",
            tr!("desc.tinker"),
            "terminal",
        ),
        (
            "route:list",
            "php artisan route:list",
            tr!("desc.routes"),
            "list",
        ),
        (
            "optimize:clear",
            "php artisan optimize:clear",
            tr!("desc.optimize_clear"),
            "refresh",
        ),
        (
            "queue:work",
            "php artisan queue:work",
            tr!("desc.queue"),
            "lightning",
        ),
    ]
}

/// Where Laravel finds an app's own command classes (Laravel 11+ loads
/// every class there by itself).
const ARTISAN_DIR: &str = "app/Console/Commands";
/// Closure commands (`Artisan::command`).
const CONSOLE_ROUTES: &str = "routes/console.php";

/// PHP files below `dir` (a few levels, skipping huge trees), sorted.
fn php_files(dir: &str, depth: usize, watch: &mut Vec<String>, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(super::local(dir)) else {
        return;
    };
    watch.push(dir.to_string());
    let mut entries: Vec<(String, bool)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().ok()?.is_dir();
            (!name.starts_with('.')).then(|| (pj(dir, &name), is_dir))
        })
        .collect();
    entries.sort();
    for (path, is_dir) in entries {
        if out.len() >= 400 {
            return;
        }
        if is_dir {
            if depth > 0 {
                php_files(&path, depth - 1, watch, out);
            }
        } else if path.ends_with(".php") {
            out.push(path);
        }
    }
}

/// The app's own Artisan commands, read from its PHP source (never run:
/// opening a folder must not execute its code). Commands the Laravel
/// section already offers are left out.
fn artisan_section(p: &mut Project, root: &str, laravel: &Section) -> Option<Section> {
    let mut files = Vec::new();
    php_files(&pj(root, ARTISAN_DIR), 3, &mut p.watch, &mut files);
    let routes = pj(root, CONSOLE_ROUTES);
    p.watch.push(routes.clone());
    let mut found: Vec<parsers::ArtisanCommand> = Vec::new();
    for f in &files {
        p.watch.push(f.clone());
        let parsed = read_cached(f, "artisan-class", MB, |t| {
            Ok(parsers::parse_artisan_class(t))
        });
        if let Ok(Some(c)) = parsed.as_deref() {
            found.push(c.clone());
        }
    }
    if let Ok(cmds) = read_cached(&routes, "console-routes", MB, |t| {
        Ok(parsers::parse_console_routes(t))
    }) {
        found.extend(cmds.iter().cloned());
    }
    let taken: HashSet<&str> = laravel.scripts.iter().map(|s| s.name.as_str()).collect();
    let mut seen = HashSet::new();
    found.retain(|(name, _, _)| !taken.contains(name.as_str()) && seen.insert(name.clone()));
    if found.is_empty() {
        return None;
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let mut sec = new_section(
        "artisan",
        tr!("section.artisan"),
        "laravel",
        Some("php artisan".into()),
    );
    for (name, desc, needs) in found {
        let detail = desc
            .clone()
            .unwrap_or_else(|| format!("php artisan {name}"));
        let detail = if needs {
            tr!("detail.needs_args", detail = detail)
        } else {
            detail
        };
        sec.scripts.push(script_args(
            "artisan",
            &name,
            format!("php artisan {}", q(&name)),
            Some(detail),
            desc,
            "terminal",
            needs,
        ));
    }
    Some(sec)
}

/// Route files that hold no HTTP routes.
const NOT_HTTP_ROUTES: &[&str] = &["console.php", "channels.php"];

/// A section per route file (`routes/web.php` → "Routes · web"), web and
/// api first. Routes are read, not run (see [`routes`]); a file loaded by
/// a group (`->group(base_path(…))`, `require`) gets that group's prefix.
fn route_sections(p: &mut Project, root: &str) -> Vec<Section> {
    let dir = pj(root, "routes");
    let boot_path = pj(root, "bootstrap/app.php");
    p.watch.push(dir.clone());
    p.watch.push(boot_path.clone());
    let mut files: Vec<String> = std::fs::read_dir(super::local(&dir))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".php") && !n.starts_with('.'))
                .filter(|n| !NOT_HTTP_ROUTES.contains(&n.as_str()))
                .collect()
        })
        .unwrap_or_default();
    let rank = |n: &str| match n {
        "web.php" => 0,
        "api.php" => 1,
        _ => 2,
    };
    files.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.cmp(b)));
    let boot = read_text(&boot_path);
    let api = routes::api_prefix(boot.as_deref().map(String::as_str));
    let mut scopes: HashMap<String, Scope> = HashMap::new();
    if let Some(b) = &boot {
        for (f, s) in routes::parse_routes(b, &Scope::default()).includes {
            scopes.entry(f).or_insert(s);
        }
    }
    let mut out = Vec::new();
    for f in files.iter().take(40) {
        let path = pj(&dir, f);
        p.watch.push(path.clone());
        let Some(text) = read_text(&path) else {
            continue;
        };
        let scope = scopes.get(f).cloned().unwrap_or_else(|| Scope {
            prefix: if f == "api.php" {
                api.clone()
            } else {
                String::new()
            },
            name: String::new(),
        });
        let parsed = routes::parse_routes(&text, &scope);
        for (inc, s) in parsed.includes {
            scopes.entry(inc).or_insert(s);
        }
        let stem = f.trim_end_matches(".php");
        let rel = format!("routes/{f}");
        let mut sec = new_section(
            &format!("routes-{stem}"),
            &tr!("section.routes", file = stem),
            "laravel",
            Some(rel.clone()),
        );
        sec.routes = parsed
            .routes
            .into_iter()
            .map(|r| routes::Route {
                file: rel.clone(),
                ..r
            })
            .collect();
        if f == "web.php" {
            let health = boot.as_deref().and_then(|b| routes::health_uri(b));
            if let Some(uri) = health {
                sec.routes.push(routes::Route {
                    method: "GET".into(),
                    uri,
                    name: None,
                    action: tr!("route.health").into(),
                    line: 1,
                    file: "bootstrap/app.php".into(),
                });
            }
        }
        if !sec.routes.is_empty() {
            out.push(sec);
        }
    }
    out
}

pub(super) fn detect_php(p: &mut Project, _chain: &[String]) {
    let root = p.root.clone();
    let path = pj(&root, "composer.json");
    let comp = match read_json(&path) {
        Ok(v) => Some(v),
        Err(e) => {
            if is_file(&path) {
                p.problems.push(format!("composer.json: {}", e.problem()));
            }
            None
        }
    };
    p.watch.push(path.clone());
    p.watch.push(pj(&root, "artisan"));
    let is_laravel = has_any(&root, &["artisan"]).is_some();
    if comp.is_none() && !is_laravel {
        return;
    }
    let comp: Arc<V> = comp.unwrap_or_else(|| Arc::new(V::Map(Vec::new())));
    if let Some(n) = comp.get_str("name") {
        p.names
            .push(Some(n.rsplit('/').next().unwrap_or(n).to_string()));
    }
    let lock_path = pj(&root, "composer.lock");
    p.watch.push(lock_path.clone());
    let versions = read_cached(&lock_path, "composer-lock", 16 * MB, composer_lock_versions).ok();
    let version = |name: &str| {
        versions
            .as_ref()
            .and_then(|v| v.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()))
    };
    let php = comp
        .get_map("require")
        .and_then(|r| r.get_str("php"))
        .map(str::to_string);
    if is_laravel {
        let mut sec = new_section("laravel", "Laravel", "laravel", Some("artisan".into()));
        for (name, cmd, desc, icon) in laravel_commands() {
            sec.scripts.push(script(
                "laravel",
                name,
                cmd.into(),
                None,
                Some(desc.into()),
                icon,
            ));
        }
        let sail = pj(&root, "vendor/bin/sail");
        p.watch.push(sail.clone());
        if is_file(&sail) {
            sec.scripts.push(script(
                "laravel",
                "sail up -d",
                "./vendor/bin/sail up -d".into(),
                None,
                Some(tr!("desc.sail_up").into()),
                "stack",
            ));
            sec.scripts.push(script(
                "laravel",
                "sail down",
                "./vendor/bin/sail down".into(),
                None,
                Some(tr!("desc.sail_down").into()),
                "stop",
            ));
        }
        let own = artisan_section(p, &root, &sec);
        let ver = version("laravel/framework").filter(|v| !v.is_empty());
        let tag = match &ver {
            Some(v) => format!("Laravel {}", v.split('.').next().unwrap_or("")),
            None => "Laravel".into(),
        };
        if let Some(v) = ver {
            p.info.push(("Laravel".into(), v));
        }
        p.tags.push(("laravel".into(), tag));
        p.sections.push(sec);
        p.sections.extend(own);
        let route_secs = route_sections(p, &root);
        p.sections.extend(route_secs);
        p.kinds.push("laravel".into());
        let env = pj(&root, ".env");
        p.watch.push(env.clone());
        if is_file(&env) {
            p.app_url = read_text(&env).and_then(|t| routes::app_url(&t));
            p.env_file = Some(env);
        }
    }
    if comp.map().is_some_and(|m| !m.is_empty()) || is_file(&path) {
        let mut sec = new_section(
            "composer",
            "Composer",
            "composer",
            Some("composer.json".into()),
        );
        let descs = comp.get_map("scripts-descriptions");
        for (name, body) in comp.get_map("scripts").and_then(V::map).unwrap_or(&[]) {
            if COMPOSER_EVENTS.contains(&name.as_str()) {
                continue;
            }
            let body = match body {
                V::List(l) => l.iter().map(V::text).collect::<Vec<_>>().join(" && "),
                other => other.text(),
            };
            let desc = descs
                .and_then(|d| d.get_str(name))
                .filter(|d| !d.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| body.clone());
            sec.scripts.push(script(
                "composer",
                name,
                format!("composer run-script {}", q(name)),
                Some(body),
                Some(desc),
                "play",
            ));
        }
        sec.scripts.push(script(
            "composer",
            "install",
            "composer install".into(),
            None,
            Some(tr!("desc.install_deps").into()),
            "download",
        ));
        let tag = match &php {
            Some(v) => format!("PHP {v}"),
            None => "Composer".into(),
        };
        if let Some(v) = php {
            p.info.push(("PHP".into(), v));
        }
        p.tags.push(("composer".into(), tag));
        p.sections.push(sec);
        p.kinds.push("composer".into());
    }
}
