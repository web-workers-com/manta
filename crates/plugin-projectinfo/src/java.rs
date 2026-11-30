//! Java projects: Maven (`pom.xml`) and Gradle (`build.gradle`,
//! `build.gradle.kts`), read from their files (never run).
//!
//! A small XML reader for the POM (elements and text, comments and
//! declarations skipped) and scanners for Gradle's `plugins { }` and
//! `include(...)`.

use std::sync::OnceLock;

use regex::Regex;

// ---------------------------------------------------------------- XML

/// An XML element: name (without namespace prefix), text, children.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct El {
    pub name: String,
    pub text: String,
    pub children: Vec<El>,
}

impl El {
    pub fn child(&self, name: &str) -> Option<&El> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// The trimmed text of a child, if not empty.
    pub fn get(&self, name: &str) -> Option<String> {
        self.child(name)
            .map(|c| c.text.trim().to_string())
            .filter(|t| !t.is_empty())
    }

    /// `a/b/c` below this element.
    pub fn path(&self, path: &str) -> Option<&El> {
        path.split('/').try_fold(self, |el, name| el.child(name))
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// `ns:name` → `name`.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The root element of an XML text; `Err` if it isn't well formed enough
/// to find one.
pub fn parse_xml(text: &str) -> Result<El, String> {
    let mut stack: Vec<El> = vec![El::default()];
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        if let Some(top) = stack.last_mut() {
            top.text.push_str(&unescape(&rest[..lt]));
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r
                .find("-->")
                .map(|e| &r[e + 3..])
                .ok_or("unclosed comment")?;
            continue;
        }
        if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let e = r.find("]]>").ok_or("unclosed CDATA")?;
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&r[..e]);
            }
            rest = &r[e + 3..];
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            let e = rest.find('>').ok_or("unclosed declaration")?;
            rest = &rest[e + 1..];
            continue;
        }
        let end = rest.find('>').ok_or("unclosed tag")?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            let name = local(name.trim());
            if stack.len() < 2 {
                return Err(format!("</{name}> without <{name}>"));
            }
            let el = stack.pop().ok_or("unbalanced")?;
            if el.name != name {
                return Err(format!("</{name}> closes <{}>", el.name));
            }
            stack.last_mut().ok_or("unbalanced")?.children.push(el);
            continue;
        }
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let el = El {
            name: local(tag.split_whitespace().next().unwrap_or("")).to_string(),
            ..El::default()
        };
        if self_closing {
            stack.last_mut().ok_or("unbalanced")?.children.push(el);
        } else {
            // A crafted file must not nest deep enough to overflow the
            // stack when the tree is dropped.
            if stack.len() > 256 {
                return Err("nested too deeply".into());
            }
            stack.push(el);
        }
    }
    if stack.len() != 1 {
        return Err(format!(
            "<{}> isn't closed",
            stack.last().map_or("", |e| e.name.as_str())
        ));
    }
    stack
        .pop()
        .and_then(|doc| doc.children.into_iter().next())
        .ok_or_else(|| "no root element".into())
}

// ---------------------------------------------------------------- Maven

/// What a `pom.xml` says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pom {
    pub group: Option<String>,
    pub artifact: Option<String>,
    pub version: Option<String>,
    pub packaging: Option<String>,
    pub modules: Vec<String>,
    pub profiles: Vec<String>,
    /// `java.version`, `maven.compiler.release` or `.source`.
    pub java: Option<String>,
    /// Spring Boot is used (parent, plugin or a `spring-boot-starter`).
    pub spring_boot: bool,
    /// The Spring Boot version, when the parent is Spring Boot's.
    pub spring_boot_version: Option<String>,
    /// Plugins of `build/plugins` (artifactIds).
    pub plugins: Vec<String>,
}

pub fn parse_pom(text: &str) -> Result<Pom, String> {
    let root = parse_xml(text)?;
    if root.name != "project" {
        return Err(format!("<{}> instead of <project>", root.name));
    }
    let parent = root.child("parent");
    let props = root.child("properties");
    let prop = |k: &str| props.and_then(|p| p.get(k));
    let plugins: Vec<String> = root
        .path("build/plugins")
        .map(|p| {
            p.children_named("plugin")
                .filter_map(|x| x.get("artifactId"))
                .collect()
        })
        .unwrap_or_default();
    let deps: Vec<String> = root
        .child("dependencies")
        .map(|d| {
            d.children_named("dependency")
                .filter_map(|x| x.get("artifactId"))
                .collect()
        })
        .unwrap_or_default();
    let boot_parent =
        parent.filter(|p| p.get("artifactId").as_deref() == Some("spring-boot-starter-parent"));
    let spring_boot = boot_parent.is_some()
        || plugins.iter().any(|p| p == "spring-boot-maven-plugin")
        || deps.iter().any(|d| d.starts_with("spring-boot-starter"));
    // A version like "${revision}" says nothing.
    let concrete = |v: Option<String>| v.filter(|v| !v.contains("${"));
    Ok(Pom {
        group: root
            .get("groupId")
            .or_else(|| parent.and_then(|p| p.get("groupId"))),
        artifact: root.get("artifactId"),
        version: concrete(
            root.get("version")
                .or_else(|| parent.and_then(|p| p.get("version"))),
        ),
        packaging: root.get("packaging"),
        modules: root
            .child("modules")
            .map(|m| {
                m.children_named("module")
                    .map(|x| x.text.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        profiles: root
            .child("profiles")
            .map(|p| {
                p.children_named("profile")
                    .filter_map(|x| x.get("id"))
                    .collect()
            })
            .unwrap_or_default(),
        java: concrete(
            prop("java.version")
                .or_else(|| prop("maven.compiler.release"))
                .or_else(|| prop("maven.compiler.source")),
        ),
        spring_boot,
        spring_boot_version: concrete(boot_parent.and_then(|p| p.get("version"))),
        plugins,
    })
}

// ---------------------------------------------------------------- Gradle

/// What a `build.gradle(.kts)` says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gradle {
    /// Plugin ids: `java`, `application`, `org.springframework.boot`,
    /// `com.android.application`, `org.jetbrains.kotlin.jvm` …
    pub plugins: Vec<String>,
}

impl Gradle {
    pub fn has(&self, id: &str) -> bool {
        self.plugins.iter().any(|p| p == id)
    }

    pub fn spring_boot(&self) -> bool {
        self.has("org.springframework.boot")
    }

    pub fn android(&self) -> bool {
        self.plugins.iter().any(|p| p.starts_with("com.android."))
    }

    pub fn application(&self) -> bool {
        self.has("application")
    }
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

/// Plugins of a build script: `id 'x'`, `id("x")`, `apply plugin: 'x'`,
/// `kotlin("jvm")`, and bare `java`/`application` in `plugins { }`.
pub fn parse_gradle(text: &str) -> Gradle {
    static ID: OnceLock<Regex> = OnceLock::new();
    static APPLY: OnceLock<Regex> = OnceLock::new();
    static KOTLIN: OnceLock<Regex> = OnceLock::new();
    static BARE: OnceLock<Regex> = OnceLock::new();
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    let mut plugins: Vec<String> = Vec::new();
    let mut add = |p: String| {
        if !plugins.contains(&p) {
            plugins.push(p);
        }
    };
    let text = strip_comments(text);
    for c in re(&ID, r#"\bid\s*\(?\s*["']([\w.\-]+)["']"#).captures_iter(&text) {
        add(c[1].to_string());
    }
    for c in re(&APPLY, r#"apply\s+plugin\s*:\s*["']([\w.\-]+)["']"#).captures_iter(&text) {
        add(c[1].to_string());
    }
    for c in re(&KOTLIN, r#"\bkotlin\s*\(\s*["']([\w.\-]+)["']\s*\)"#).captures_iter(&text) {
        add(format!("org.jetbrains.kotlin.{}", &c[1]));
    }
    if let Some(m) = re(&BLOCK, r"(?s)\bplugins\s*\{(.*?)\}").captures(&text) {
        for c in re(&BARE, r"(?m)^\s*`?([a-z][\w-]*)`?\s*$").captures_iter(&m[1]) {
            add(c[1].to_string());
        }
    }
    Gradle { plugins }
}

/// The subprojects of a `settings.gradle(.kts)`: `include(":app", ":lib")`,
/// `include 'app', 'lib'` → `app`, `lib` (as paths, `:a:b` → `a/b`).
pub fn parse_gradle_settings(text: &str) -> Vec<String> {
    static INCLUDE: OnceLock<Regex> = OnceLock::new();
    static NAME: OnceLock<Regex> = OnceLock::new();
    let text = strip_comments(text);
    let mut out = Vec::new();
    for c in re(&INCLUDE, r"(?m)^\s*include\s*\(?([^)\n]*)").captures_iter(&text) {
        for n in re(&NAME, r#"["']:?([\w.:\-]+)["']"#).captures_iter(&c[1]) {
            let p = n[1].trim_start_matches(':').replace(':', "/");
            if !p.is_empty() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// `//` and `/* */` comments out (strings with `//`, like URLs, are kept).
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let b = text.as_bytes();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) => {
                if c == b'\\' && i + 1 < b.len() {
                    let ch = text[i + 1..].chars().next().unwrap_or(' ');
                    out.push('\\');
                    out.push(ch);
                    i += 1 + ch.len_utf8();
                    continue;
                }
                if c == q {
                    quote = None;
                }
            }
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if text[i..].starts_with("//") => {
                i = text[i..].find('\n').map_or(b.len(), |n| i + n);
                continue;
            }
            None if text[i..].starts_with("/*") => {
                i = text[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2);
                continue;
            }
            None => {}
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const POM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- a comment with <tags> -->
<project xmlns="http://maven.apache.org/POM/4.0.0">
    <modelVersion>4.0.0</modelVersion>
    <parent>
        <groupId>org.springframework.boot</groupId>
        <artifactId>spring-boot-starter-parent</artifactId>
        <version>3.4.1</version>
        <relativePath/>
    </parent>
    <artifactId>shop-api</artifactId>
    <version>1.2.0-SNAPSHOT</version>
    <packaging>jar</packaging>
    <properties>
        <java.version>21</java.version>
    </properties>
    <repositories>
        <repository><id>gitlab-maven</id></repository>
    </repositories>
    <modules>
        <module>core</module>
        <module>web</module>
    </modules>
    <profiles>
        <profile><id>dev</id></profile>
        <profile><id>prod</id><activation/></profile>
    </profiles>
    <build>
        <plugins>
            <plugin><artifactId>spring-boot-maven-plugin</artifactId></plugin>
        </plugins>
    </build>
</project>
"#;

    #[test]
    fn pom() {
        let p = parse_pom(POM).unwrap();
        assert_eq!(p.group.as_deref(), Some("org.springframework.boot"));
        assert_eq!(p.artifact.as_deref(), Some("shop-api"));
        assert_eq!(p.version.as_deref(), Some("1.2.0-SNAPSHOT"));
        assert_eq!(p.packaging.as_deref(), Some("jar"));
        assert_eq!(p.modules, ["core", "web"]);
        assert_eq!(p.profiles, ["dev", "prod"], "not the repository id");
        assert_eq!(p.java.as_deref(), Some("21"));
        assert!(p.spring_boot);
        assert_eq!(p.spring_boot_version.as_deref(), Some("3.4.1"));
        assert_eq!(p.plugins, ["spring-boot-maven-plugin"]);
    }

    #[test]
    fn plain_and_broken_poms() {
        let p = parse_pom(
            "<project><groupId>de.x</groupId><artifactId>tool</artifactId><version>${revision}</version>\
             <properties><maven.compiler.release>17</maven.compiler.release></properties></project>",
        )
        .unwrap();
        assert_eq!(p.version, None);
        assert_eq!(p.java.as_deref(), Some("17"));
        assert!(!p.spring_boot);
        assert!(parse_pom("<project><artifactId>x</project>").is_err());
        assert!(parse_pom("<settings/>").is_err());
        assert!(parse_pom("").is_err());
        assert!(parse_pom("</project>").is_err());
        assert!(parse_pom(&format!("<project>{}", "<a>".repeat(100_000))).is_err());
    }

    #[test]
    fn gradle_groovy_and_kotlin() {
        let g = parse_gradle(
            "plugins {\n    id 'java'\n    id 'org.springframework.boot' version '3.4.1'\n    // id 'ignored'\n}\napply plugin: 'application'\n",
        );
        assert_eq!(
            g.plugins,
            ["java", "org.springframework.boot", "application"]
        );
        assert!(g.spring_boot() && g.application() && !g.android());
        let k = parse_gradle(
            "plugins {\n    `java-library`\n    application\n    kotlin(\"jvm\") version \"2.0.0\"\n    id(\"com.android.application\")\n}\nrepositories { maven(\"https://example.org//x\") }\n",
        );
        assert_eq!(
            k.plugins,
            [
                "com.android.application",
                "org.jetbrains.kotlin.jvm",
                "java-library",
                "application"
            ]
        );
        assert!(k.android());
    }

    #[test]
    fn gradle_settings() {
        assert_eq!(
            parse_gradle_settings(
                "rootProject.name = 'shop'\ninclude 'app', ':lib'\ninclude(\":services:billing\")\n// include 'old'\n"
            ),
            ["app", "lib", "services/billing"]
        );
    }
}
