//! Java: Maven (`pom.xml`, `./mvnw`) and Gradle (`build.gradle[.kts]`,
//! `./gradlew`), with Spring Boot, profiles and modules.

use super::*;
use crate::java;

const GRADLE_FILES: &[&str] = &["build.gradle.kts", "build.gradle"];
const GRADLE_SETTINGS: &[&str] = &["settings.gradle.kts", "settings.gradle"];

/// Module folders that exist, as links (like workspace packages).
fn module_links(root: &str, modules: &[String], marker: &[&str]) -> Vec<Link> {
    modules
        .iter()
        .take(60)
        .map(|m| pj(root, m))
        .filter(|d| marker.iter().any(|f| is_file(&pj(d, f))))
        .map(|d| Link {
            name: basename(&d).to_string(),
            detail: relpath(&d, root),
            path: d,
        })
        .collect()
}

fn detect_maven(p: &mut Project) {
    let root = p.root.clone();
    let path = pj(&root, "pom.xml");
    let wrapper = pj(&root, "mvnw");
    p.watch.push(path.clone());
    p.watch.push(wrapper.clone());
    let pom = match read_cached(&path, "pom", 4 * MB, java::parse_pom) {
        Ok(pom) => pom,
        Err(ReadErr::Missing) => return,
        Err(ReadErr::Bad(e)) => {
            p.problems.push(format!("pom.xml: {e}"));
            return;
        }
    };
    if let Some(a) = &pom.artifact {
        p.names.push(Some(a.clone()));
    }
    let mvn = if is_file(&wrapper) { "./mvnw" } else { "mvn" };
    let mut sec = new_section("maven", "Maven", "maven", Some("pom.xml".into()));
    let mut add = |name: &str, args: &str, desc: String, icon: &str| {
        sec.scripts.push(script(
            "maven",
            name,
            format!("{mvn} {args}"),
            None,
            Some(desc),
            icon,
        ));
    };
    if pom.spring_boot {
        add(
            "spring-boot:run",
            "spring-boot:run",
            tr!("desc.spring_run").into(),
            "play",
        );
    }
    add(
        "install",
        "clean install",
        tr!("desc.mvn_install").into(),
        "download",
    );
    add("test", "test", tr!("desc.tests").into(), "check");
    add(
        "package",
        "package",
        tr!("desc.mvn_package").into(),
        "package",
    );
    add("verify", "verify", tr!("desc.mvn_verify").into(), "check");
    add(
        "dependency:tree",
        "dependency:tree",
        tr!("desc.mvn_deps").into(),
        "list",
    );
    add("clean", "clean", tr!("desc.mvn_clean").into(), "trash");
    for prof in pom.profiles.iter().take(20) {
        add(
            &format!("package -P {prof}"),
            &format!("package -P {}", q(prof)),
            tr!("desc.mvn_profile", profile = prof),
            "package",
        );
    }
    sec.links = module_links(&root, &pom.modules, &["pom.xml"]);
    if let Some(j) = &pom.java {
        p.info.push(("Java".into(), j.clone()));
    }
    if let Some(v) = &pom.spring_boot_version {
        p.info.push(("Spring Boot".into(), v.clone()));
    }
    if let (Some(g), Some(a)) = (&pom.group, &pom.artifact) {
        let coord = match &pom.version {
            Some(v) => format!("{g}:{a}:{v}"),
            None => format!("{g}:{a}"),
        };
        p.info.push(("Maven".into(), coord));
    }
    let tag = match (&pom.spring_boot_version, pom.spring_boot) {
        (Some(v), _) => format!("Spring Boot {}", v.split('.').next().unwrap_or("")),
        (None, true) => "Spring Boot".into(),
        _ => match &pom.java {
            Some(j) => format!("Maven · Java {j}"),
            None => "Maven".into(),
        },
    };
    p.tags.push(("maven".into(), tag));
    p.sections.push(sec);
    p.kinds.push("maven".into());
}

fn detect_gradle(p: &mut Project) {
    let root = p.root.clone();
    for f in GRADLE_FILES.iter().chain(GRADLE_SETTINGS) {
        p.watch.push(pj(&root, f));
    }
    let wrapper = pj(&root, "gradlew");
    p.watch.push(wrapper.clone());
    let Some(path) = has_any(&root, GRADLE_FILES) else {
        return;
    };
    let build = read_cached(&path, "gradle", 4 * MB, |t| Ok(java::parse_gradle(t)))
        .map(|g| (*g).clone())
        .unwrap_or_default();
    let modules = has_any(&root, GRADLE_SETTINGS)
        .and_then(|s| {
            read_cached(&s, "gradle-settings", MB, |t| {
                Ok(java::parse_gradle_settings(t))
            })
            .ok()
        })
        .map(|m| (*m).clone())
        .unwrap_or_default();
    // Plugins of the subprojects count too (Android apps, Spring services).
    let mut plugins = build;
    for m in modules.iter().take(30) {
        if let Some(f) = has_any(&pj(&root, m), GRADLE_FILES) {
            if let Ok(g) = read_cached(&f, "gradle", 4 * MB, |t| Ok(java::parse_gradle(t))) {
                plugins.plugins.extend(g.plugins.iter().cloned());
            }
        }
    }
    let gradle = if is_file(&wrapper) {
        "./gradlew"
    } else {
        "gradle"
    };
    let mut sec = new_section(
        "gradle",
        "Gradle",
        "gradle",
        Some(basename(&path).to_string()),
    );
    let mut add = |name: &str, desc: String, icon: &str| {
        sec.scripts.push(script(
            "gradle",
            name,
            format!("{gradle} {name}"),
            None,
            Some(desc),
            icon,
        ));
    };
    if plugins.spring_boot() {
        add("bootRun", tr!("desc.spring_run").into(), "play");
    } else if plugins.application() {
        add("run", tr!("desc.gradle_run").into(), "play");
    }
    if plugins.android() {
        add(
            "assembleDebug",
            tr!("desc.android_assemble").into(),
            "package",
        );
        add(
            "installDebug",
            tr!("desc.android_install").into(),
            "download",
        );
    }
    add("build", tr!("desc.gradle_build").into(), "hammer");
    add("test", tr!("desc.tests").into(), "check");
    add("dependencies", tr!("desc.mvn_deps").into(), "list");
    add("tasks", tr!("desc.gradle_tasks").into(), "list");
    add("clean", tr!("desc.gradle_clean").into(), "trash");
    sec.links = module_links(&root, &modules, GRADLE_FILES);
    let tag = if plugins.spring_boot() {
        "Spring Boot"
    } else if plugins.android() {
        "Android"
    } else if plugins
        .plugins
        .iter()
        .any(|x| x.starts_with("org.jetbrains.kotlin"))
    {
        "Gradle · Kotlin"
    } else {
        "Gradle"
    };
    p.tags.push(("gradle".into(), tag.into()));
    p.sections.push(sec);
    p.kinds.push("gradle".into());
}

pub(super) fn detect_java(p: &mut Project, _chain: &[String]) {
    detect_maven(p);
    detect_gradle(p);
}
