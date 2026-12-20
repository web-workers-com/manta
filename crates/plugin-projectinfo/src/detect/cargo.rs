//! Rust: Cargo packages, workspaces and binaries.

use super::*;

fn cargo_bins(folder: &str, manifest: &V) -> Vec<String> {
    let Some(pkg) = manifest.get_map("package") else {
        return Vec::new();
    };
    let pname = pkg.get_str("name");
    let mut bins: Vec<String> = Vec::new();
    // Explicit targets replace the auto-discovered ones.
    let mut paths: HashSet<String> = HashSet::new();
    for b in manifest.get("bin").and_then(V::list).unwrap_or(&[]) {
        if let Some(name) = b.get_str("name") {
            bins.push(name.to_string());
            let default = if Some(name) == pname {
                "src/main.rs".to_string()
            } else {
                format!("src/bin/{name}.rs")
            };
            let path = match b.get("path") {
                Some(V::Str(s)) if !s.is_empty() => s.clone(),
                Some(v @ (V::Int(_) | V::Float(_) | V::Bool(true))) => v.text(),
                _ => default,
            };
            paths.insert(normpath(&path));
        }
    }
    if pkg.get("autobins") != Some(&V::Bool(false)) {
        if let Some(pname) = pname {
            if is_file(&pj(folder, "src/main.rs"))
                && !paths.contains("src/main.rs")
                && !bins.iter().any(|b| b == pname)
            {
                bins.insert(0, pname.to_string());
            }
        }
        let bindir = pj(folder, "src/bin");
        if let Ok(rd) = std::fs::read_dir(super::local(&bindir)) {
            let mut names: Vec<String> = rd
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            for n in names {
                let (name, rel) = if let Some(stem) = n.strip_suffix(".rs") {
                    (stem.to_string(), format!("src/bin/{n}"))
                } else if is_file(&pj(&pj(&bindir, &n), "main.rs")) {
                    (n.clone(), format!("src/bin/{n}/main.rs"))
                } else {
                    continue;
                };
                if !bins.contains(&name) && !paths.contains(&rel) {
                    bins.push(name);
                }
            }
        }
    }
    bins
}

pub(super) fn detect_cargo(p: &mut Project, _chain: &[String]) {
    let root = p.root.clone();
    let path = pj(&root, "Cargo.toml");
    p.watch.push(path.clone());
    if !is_file(&path) {
        return;
    }
    let man = match read_toml(&path) {
        Ok(m) => m,
        Err(e) => {
            p.problems.push(format!("Cargo.toml: {}", e.problem()));
            return;
        }
    };
    let pkg = man.get_map("package");
    if let Some(n) = pkg.and_then(|p| p.get_str("name")) {
        p.names.push(Some(n.to_string()));
    }
    let mut sec = new_section("cargo", "Cargo", "cargo", Some("Cargo.toml".into()));
    let mut bins: Vec<(String, Option<String>)> = cargo_bins(&root, &man)
        .into_iter()
        .map(|b| (b, None))
        .collect();
    let ws = man.get_map("workspace");
    if let Some(ws) = ws {
        let members: Vec<V> = ws
            .get("members")
            .and_then(V::list)
            .unwrap_or(&[])
            .iter()
            .filter(|m| m.str().is_some())
            .cloned()
            .collect();
        let excluded: HashSet<String> = ws
            .get("exclude")
            .and_then(V::list)
            .unwrap_or(&[])
            .iter()
            .filter_map(V::str)
            .map(|e| normpath(&pj(&root, e)))
            .collect();
        for m in expand_globs(&root, &members, "Cargo.toml") {
            if excluded.contains(&m) {
                continue;
            }
            let mpath = pj(&m, "Cargo.toml");
            p.watch.push(mpath.clone());
            let mm = read_toml(&mpath)
                .ok()
                .unwrap_or_else(|| Arc::new(V::Map(Vec::new())));
            let name = mm
                .get_map("package")
                .and_then(|p| p.get_str("name"))
                .map(str::to_string)
                .unwrap_or_else(|| basename(&m).to_string());
            for b in cargo_bins(&m, &mm) {
                bins.push((b, Some(name.clone())));
            }
            let detail = relpath(&m, &root);
            sec.links.push(Link {
                name,
                path: m,
                detail,
            });
        }
    }
    sec.scripts.push(script(
        "cargo",
        "build",
        "cargo build".into(),
        None,
        Some(tr!("desc.compile").into()),
        "hammer",
    ));
    sec.scripts.push(script(
        "cargo",
        "test",
        "cargo test".into(),
        None,
        Some(tr!("desc.tests").into()),
        "check",
    ));
    if bins.len() == 1 {
        sec.scripts.push(script(
            "cargo",
            "run",
            "cargo run".into(),
            None,
            Some(tr!("desc.run_bin", name = bins[0].0)),
            "play",
        ));
    }
    sec.scripts.push(script(
        "cargo",
        "clippy",
        "cargo clippy".into(),
        None,
        Some(tr!("desc.lint").into()),
        "search",
    ));
    if bins.len() > 1 {
        for (b, _member) in &bins {
            sec.scripts.push(script(
                "cargo",
                &format!("run --bin {b}"),
                format!("cargo run --bin {}", q(b)),
                None,
                Some(tr!("desc.run_bin", name = b)),
                "play",
            ));
        }
    }
    if ws.is_some() {
        p.info.push((
            "Workspace".into(),
            tr!("info.members", count = sec.links.len()),
        ));
    }
    let pkg_empty = pkg.and_then(V::map).is_none_or(<[_]>::is_empty);
    let tag = if ws.is_some() && pkg_empty {
        tr!("tag.cargo_workspace").to_string()
    } else {
        match pkg.and_then(|p| p.get_str("edition")) {
            Some(e) => format!("Rust {e}"),
            None => "Rust".into(),
        }
    };
    p.tags.push(("cargo".into(), tag));
    p.sections.push(sec);
    p.kinds.push("cargo".into());
}
