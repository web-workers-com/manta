//! React on the web (Next.js, Vite, Remix/React Router, Astro, Gatsby,
//! Create React App: a tag and the dev server's address) and React
//! Native / Expo (Metro, simulators, CocoaPods, Xcode, Android Studio,
//! EAS builds), read from `package.json` and the project's folders.

use super::*;

/// A dependency's version as written (`^18.3.1` → `18.3.1`), from
/// `dependencies` or `devDependencies`.
fn dep(pkg: &V, name: &str) -> Option<String> {
    ["dependencies", "devDependencies"]
        .iter()
        .find_map(|k| pkg.get_map(k).and_then(|d| d.get_str(name)))
        .map(|v| {
            v.trim_start_matches(['^', '~', '>', '=', '<', ' ', 'v'])
                .to_string()
        })
}

fn has_dep(pkg: &V, name: &str) -> bool {
    dep(pkg, name).is_some()
}

/// `18.3.1` → `18`, `0.76.2` → `0.76` (what people call the version).
fn short_version(v: &str) -> String {
    let parts: Vec<&str> = v.split('.').collect();
    let take = if parts.first() == Some(&"0") { 2 } else { 1 };
    parts
        .iter()
        .take(take)
        .map(|p| p.trim_end_matches(|c: char| !c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(".")
}

/// The web framework and its default dev server port.
fn web_framework(pkg: &V) -> Option<(&'static str, u16)> {
    [
        ("next", "Next.js", 3000),
        ("@react-router/dev", "React Router", 5173),
        ("@remix-run/dev", "Remix", 5173),
        ("astro", "Astro", 4321),
        ("gatsby", "Gatsby", 8000),
        ("react-scripts", "Create React App", 3000),
        ("vite", "Vite", 5173),
    ]
    .into_iter()
    .find(|(d, _, _)| has_dep(pkg, d))
    .map(|(_, name, port)| (name, port))
}

const VITE_CONFIGS: &[&str] = &[
    "vite.config.ts",
    "vite.config.js",
    "vite.config.mjs",
    "vite.config.mts",
];

/// A port set in the dev script (`--port 4000`, `-p 4000`) or in
/// `vite.config.*` (`port: 4000`).
fn configured_port(root: &str, pkg: &V) -> Option<u16> {
    static FLAG: OnceLock<Regex> = OnceLock::new();
    static CONFIG: OnceLock<Regex> = OnceLock::new();
    let flag =
        FLAG.get_or_init(|| Regex::new(r"(?:--port|-p)[ =](\d{2,5})\b").expect("valid regex"));
    let scripts = pkg.get_map("scripts");
    for s in ["dev", "start"] {
        if let Some(c) = scripts
            .and_then(|m| m.get_str(s))
            .and_then(|t| flag.captures(t))
        {
            return c[1].parse().ok();
        }
    }
    let config =
        CONFIG.get_or_init(|| Regex::new(r"\bport\s*:\s*(\d{2,5})\b").expect("valid regex"));
    VITE_CONFIGS
        .iter()
        .filter_map(|f| read_text(&pj(root, f)))
        .find_map(|t| config.captures(&t).and_then(|c| c[1].parse().ok()))
}

fn detect_web(p: &mut Project, pkg: &V) {
    let Some(react) = dep(pkg, "react") else {
        return;
    };
    let mut tag = format!("React {}", short_version(&react));
    if let Some((name, port)) = web_framework(pkg) {
        tag = format!("{tag} · {name}");
        let root = p.root.clone();
        for f in VITE_CONFIGS {
            p.watch.push(pj(&root, f));
        }
        let port = configured_port(&root, pkg).unwrap_or(port);
        p.dev_url = Some(format!("http://localhost:{port}"));
    }
    p.info.push(("React".into(), react));
    p.tags.push(("react".into(), tag));
    p.kinds.push("react".into());
}

/// The `.xcworkspace` (or else `.xcodeproj`) in `ios/`.
fn xcode_project(ios: &str) -> Option<String> {
    let mut found: Vec<String> = std::fs::read_dir(super::local(ios))
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".xcworkspace") || n.ends_with(".xcodeproj"))
        .collect();
    // With CocoaPods, the workspace is what Xcode must open.
    found.sort_by_key(|n| (!n.ends_with(".xcworkspace"), n.clone()));
    found.into_iter().next()
}

fn detect_native(p: &mut Project, pkg: &V) {
    let Some(rn) = dep(pkg, "react-native") else {
        return;
    };
    let root = p.root.clone();
    let expo = dep(pkg, "expo");
    let title = if expo.is_some() {
        "Expo"
    } else {
        "React Native"
    };
    let mut sec = new_section(
        "react-native",
        title,
        "react-native",
        Some("package.json".into()),
    );
    let mut add = |name: &str, command: String, desc: String, icon: &str| {
        sec.scripts.push(script(
            "react-native",
            name,
            command,
            None,
            Some(desc),
            icon,
        ));
    };
    if expo.is_some() {
        add(
            "start",
            "npx expo start".into(),
            tr!("desc.expo_start").into(),
            "play",
        );
        add(
            "run:ios",
            "npx expo run:ios".into(),
            tr!("desc.rn_ios").into(),
            "play",
        );
        add(
            "run:android",
            "npx expo run:android".into(),
            tr!("desc.rn_android").into(),
            "play",
        );
        add(
            "prebuild",
            "npx expo prebuild".into(),
            tr!("desc.expo_prebuild").into(),
            "hammer",
        );
        add(
            "install --fix",
            "npx expo install --fix".into(),
            tr!("desc.expo_fix").into(),
            "wrench",
        );
        add(
            "doctor",
            "npx expo-doctor".into(),
            tr!("desc.rn_doctor").into(),
            "check",
        );
    } else {
        add(
            "start",
            "npx react-native start".into(),
            tr!("desc.rn_metro").into(),
            "play",
        );
        add(
            "run-ios",
            "npx react-native run-ios".into(),
            tr!("desc.rn_ios").into(),
            "play",
        );
        add(
            "run-android",
            "npx react-native run-android".into(),
            tr!("desc.rn_android").into(),
            "play",
        );
        add(
            "doctor",
            "npx react-native doctor".into(),
            tr!("desc.rn_doctor").into(),
            "check",
        );
    }
    let eas = pj(&root, "eas.json");
    p.watch.push(eas.clone());
    if is_file(&eas) {
        for platform in ["ios", "android"] {
            add(
                &format!("eas build {platform}"),
                format!("npx eas-cli build --platform {platform}"),
                tr!("desc.eas_build", platform = platform),
                "cloud",
            );
        }
    }
    let ios = pj(&root, "ios");
    let podfile = pj(&ios, "Podfile");
    p.watch.push(ios.clone());
    p.watch.push(podfile.clone());
    if is_file(&podfile) {
        add(
            "pod install",
            "cd ios && pod install".into(),
            tr!("desc.pod_install").into(),
            "download",
        );
    }
    if let Some(xc) = xcode_project(&ios) {
        add(
            "Xcode",
            format!("open {}", q(&format!("ios/{xc}"))),
            tr!("desc.open_xcode").into(),
            "open",
        );
    }
    let android = pj(&root, "android");
    p.watch.push(android.clone());
    let gradle = [
        "build.gradle",
        "build.gradle.kts",
        "settings.gradle",
        "settings.gradle.kts",
    ];
    if has_any(&android, &gradle).is_some() {
        add(
            "Android Studio",
            "open -a 'Android Studio' android".into(),
            tr!("desc.open_android_studio").into(),
            "open",
        );
    }
    p.info.push(("React Native".into(), rn.clone()));
    let tag = match &expo {
        Some(v) => format!("Expo SDK {}", short_version(v)),
        None => format!("React Native {}", short_version(&rn)),
    };
    p.tags.push(("react-native".into(), tag));
    p.sections.push(sec);
    p.kinds.push("react-native".into());
}

/// React and React Native, from a `package.json` already read.
pub(super) fn detect_react(p: &mut Project, pkg: &V) {
    if has_dep(pkg, "react-native") {
        detect_native(p, pkg);
    } else {
        detect_web(p, pkg);
    }
}
