//! npm, pnpm, yarn and bun: `package.json` scripts and workspaces.

use super::*;

fn node_package_manager(pkg: &V, chain: &[String]) -> String {
    if let Some(pm) = pkg.get_str("packageManager").filter(|s| !s.is_empty()) {
        let name = pm.split('@').next().unwrap_or("");
        if ["npm", "pnpm", "yarn", "bun"].contains(&name) {
            return name.to_string();
        }
    }
    for d in chain {
        for (f, name) in NODE_LOCKS {
            if is_file(&pj(d, f)) {
                return name.to_string();
            }
        }
    }
    "npm".into()
}

fn node_version(pkg: &V, chain: &[String]) -> Option<String> {
    for d in chain {
        for f in [".nvmrc", ".node-version"] {
            if let Some(v) = read_text(&pj(d, f)) {
                if !v.trim().is_empty() {
                    return v.trim().lines().next().map(|l| l.trim().to_string());
                }
            }
        }
    }
    pkg.get_map("engines")
        .and_then(|e| e.get_str("node"))
        .map(str::to_string)
}

/// Folders below `root` matching workspace globs (one `*` level per
/// segment, no `**` descent) that contain `marker`. Never enters
/// node_modules/vendor.
pub fn expand_globs(root: &str, patterns: &[V], marker: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for pat in patterns {
        let Some(pat) = pat.str() else { continue };
        if pat.starts_with('!') {
            continue;
        }
        let pat = pat.trim_matches('/').replace("/**", "/*");
        let segs: Vec<&str> = pat
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .collect();
        let mut cur = vec![root.to_string()];
        for seg in segs {
            let mut next = Vec::new();
            for d in &cur {
                if seg.contains(['*', '?', '[']) {
                    let Ok(rd) = std::fs::read_dir(super::local(d)) else {
                        continue;
                    };
                    let mut names: Vec<String> = rd
                        .flatten()
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect();
                    names.sort();
                    for n in names {
                        if SKIP_DIRS.contains(&n.as_str()) || n.starts_with('.') {
                            continue;
                        }
                        let p = pj(d, &n);
                        if fnmatch(&n, seg) && is_dir(&p) {
                            next.push(p);
                        }
                    }
                } else {
                    let p = pj(d, seg);
                    if is_dir(&p) {
                        next.push(p);
                    }
                }
            }
            next.truncate(500);
            cur = next;
        }
        for d in cur {
            if !out.contains(&d) && is_file(&pj(&d, marker)) {
                out.push(d);
            }
        }
    }
    out.truncate(200);
    out
}

pub(super) fn detect_node(p: &mut Project, chain: &[String]) {
    let path = pj(&p.root, "package.json");
    let pkg = match read_json(&path) {
        Ok(v) => v,
        Err(e) => {
            if is_file(&path) {
                p.problems.push(format!("package.json: {}", e.problem()));
            }
            return;
        }
    };
    p.watch.push(path);
    let pm = node_package_manager(&pkg, chain);
    for d in chain {
        for (f, _) in NODE_LOCKS {
            p.watch.push(pj(d, f));
        }
    }
    p.names.push(pkg.get_str("name").map(str::to_string));
    p.pm = Some(pm.clone());
    let mut sec = new_section("node", &pm, "node", Some("package.json".into()));
    for (name, body) in pkg.get_map("scripts").and_then(V::map).unwrap_or(&[]) {
        let Some(body) = body.str() else { continue };
        sec.scripts.push(script(
            "node",
            name,
            format!("{pm} run {}", q(name)),
            Some(body.to_string()),
            Some(format!("{pm} run {name}\n{body}")),
            "play",
        ));
    }
    sec.scripts.push(script(
        "node",
        "install",
        format!("{pm} install"),
        None,
        Some(tr!("desc.install_deps").into()),
        "download",
    ));
    let mut tag = pm.clone();
    if let Some(ver) = node_version(&pkg, chain) {
        tag = format!("{pm} · Node {}", ver.trim_start_matches('v'));
        p.info.push(("Node".into(), ver));
    }
    p.tags.push(("node".into(), tag));
    for d in chain {
        for f in [".nvmrc", ".node-version"] {
            p.watch.push(pj(d, f));
        }
    }
    // Workspaces: package.json "workspaces" or pnpm-workspace.yaml.
    let ws = match pkg.get("workspaces") {
        Some(m @ V::Map(_)) => m.get("packages"),
        other => other,
    };
    let mut patterns: Vec<V> = ws.and_then(V::list).map(<[V]>::to_vec).unwrap_or_default();
    let pnpm_ws = pj(&p.root, "pnpm-workspace.yaml");
    p.watch.push(pnpm_ws.clone());
    if let Ok(doc) = read_yaml(&pnpm_ws) {
        patterns.extend(parsers::yaml_list(&doc, "packages").into_iter().map(V::Str));
    }
    if !patterns.is_empty() {
        for m in expand_globs(&p.root, &patterns, "package.json") {
            let name = read_json(&pj(&m, "package.json"))
                .ok()
                .and_then(|mp| mp.get_str("name").map(str::to_string))
                .unwrap_or_else(|| basename(&m).to_string());
            let detail = relpath(&m, &p.root);
            sec.links.push(Link {
                name,
                path: m,
                detail,
            });
        }
    }
    p.sections.push(sec);
    p.kinds.push("node".into());
    super::react::detect_react(p, &pkg);
}
