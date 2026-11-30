//! Python: pyproject (Poetry, PDM, uv, Hatch), requirements and venvs.

use super::*;

fn find_venv(root: &str) -> (Option<&'static str>, Option<String>) {
    static R: OnceLock<Regex> = OnceLock::new();
    let rx = R.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:version|version_info)\s*=\s*([\d.]+)").expect("valid regex")
    });
    for d in VENV_DIRS {
        let cfg = pj(&pj(root, d), "pyvenv.cfg");
        if is_file(&cfg) {
            let text = read_text(&cfg).map(|t| (*t).clone()).unwrap_or_default();
            let ver = rx.captures(&text).map(|c| c[1].to_string());
            return (Some(d), ver);
        }
    }
    (None, None)
}

pub(super) fn detect_python(p: &mut Project, _chain: &[String]) {
    let root = p.root.clone();
    let path = pj(&root, "pyproject.toml");
    let req = pj(&root, "requirements.txt");
    p.watch.push(path.clone());
    p.watch.push(req.clone());
    let has_py = is_file(&path);
    let has_req = is_file(&req);
    if !(has_py || has_req) {
        return;
    }
    let empty = Arc::new(V::Map(Vec::new()));
    let data = if has_py {
        match read_toml(&path) {
            Ok(d) => d,
            Err(e) => {
                p.problems.push(format!("pyproject.toml: {}", e.problem()));
                empty.clone()
            }
        }
    } else {
        empty.clone()
    };
    let none = V::Map(Vec::new());
    let project = data.get_map("project").unwrap_or(&none);
    let tool = data.get_map("tool").unwrap_or(&none);
    let poetry = tool.get_map("poetry");
    if let Some(n) = project.get_str("name") {
        p.names.push(Some(n.to_string()));
    } else if let Some(n) = poetry.and_then(|po| po.get_str("name")) {
        p.names.push(Some(n.to_string()));
    }
    let (venv, venv_ver) = find_venv(&root);
    for d in VENV_DIRS {
        p.watch.push(pj(&pj(&root, d), "pyvenv.cfg"));
    }
    let (runner, label) = if is_file(&pj(&root, "uv.lock")) {
        (Some("uv run"), "uv")
    } else if poetry.is_some() || is_file(&pj(&root, "poetry.lock")) {
        (Some("poetry run"), "Poetry")
    } else if is_file(&pj(&root, "pdm.lock")) || tool.get("pdm").is_some() {
        (Some("pdm run"), "PDM")
    } else if tool.get("hatch").is_some() {
        (Some("hatch run"), "Hatch")
    } else {
        (None, "Python")
    };
    let detail = if label != "Python" {
        label
    } else if has_py {
        "pyproject.toml"
    } else {
        "requirements.txt"
    };
    let mut sec = new_section("python", "Python", "python", Some(detail.into()));
    let entry = project.get_map("scripts").and_then(V::map).unwrap_or(&[]);
    for (name, target) in entry {
        let cmd = match (runner, venv) {
            (Some(r), _) => format!("{r} {}", q(name)),
            (None, Some(v)) => format!("{v}/bin/{}", q(name)),
            (None, None) => q(name),
        };
        sec.scripts.push(script(
            "python",
            name,
            cmd,
            None,
            Some(format!("{name} ({})", target.text())),
            "play",
        ));
    }
    if let Some(ps) = poetry.and_then(|po| po.get_map("scripts")).and_then(V::map) {
        for (name, target) in ps {
            if entry.iter().any(|(n, _)| n == name) {
                continue;
            }
            let t = target.str().unwrap_or("script");
            sec.scripts.push(script(
                "python",
                name,
                format!("poetry run {}", q(name)),
                None,
                Some(format!("{name} ({t})")),
                "play",
            ));
        }
    }
    let envs = tool
        .get_map("hatch")
        .and_then(|h| h.get_map("envs"))
        .and_then(V::map)
        .unwrap_or(&[]);
    for (env, conf) in envs {
        let Some(scripts) = conf.get_map("scripts").and_then(V::map) else {
            continue;
        };
        for (name, body) in scripts {
            let label_name = if env == "default" {
                name.clone()
            } else {
                format!("{env}:{name}")
            };
            let body = match body {
                V::List(l) => l.iter().map(V::text).collect::<Vec<_>>().join(" && "),
                other => other.text(),
            };
            sec.scripts.push(script(
                "python",
                &label_name,
                format!("hatch run {}", q(&label_name)),
                Some(body.clone()),
                Some(body),
                "play",
            ));
        }
    }
    if let Some(pdm) = tool
        .get_map("pdm")
        .and_then(|t| t.get_map("scripts"))
        .and_then(V::map)
    {
        for (name, body) in pdm {
            if name.starts_with('_') {
                continue;
            }
            let body = match body {
                V::Map(_) => ["cmd", "shell", "call"]
                    .iter()
                    .filter_map(|k| body.get(k))
                    .find(|v| {
                        !matches!(v, V::Str(s) if s.is_empty())
                            && !matches!(v, V::List(l) if l.is_empty())
                    })
                    .cloned()
                    .unwrap_or(V::Str(String::new())),
                other => other.clone(),
            };
            let body = match body {
                V::List(l) => l.iter().map(V::text).collect::<Vec<_>>().join(" "),
                other => other.text(),
            };
            sec.scripts.push(script(
                "python",
                name,
                format!("pdm run {}", q(name)),
                Some(body.clone()),
                Some(body),
                "play",
            ));
        }
    }
    if has_req {
        let pip = venv
            .map(|v| format!("{v}/bin/pip"))
            .unwrap_or_else(|| "python3 -m pip".into());
        let desc = match venv {
            Some(v) => tr!("desc.pip_install_into", venv = v),
            None => tr!("desc.pip_install").to_string(),
        };
        sec.scripts.push(script(
            "python",
            "pip install -r requirements.txt",
            format!("{pip} install -r requirements.txt"),
            None,
            Some(desc),
            "download",
        ));
    }
    if let Some(v) = venv {
        sec.scripts.push(script(
            "python",
            &format!("activate {v}"),
            format!("source {v}/bin/activate"),
            None,
            Some(tr!("desc.activate").into()),
            "terminal",
        ));
        let val = match &venv_ver {
            Some(ver) => format!("{v} (Python {ver})"),
            None => v.to_string(),
        };
        p.info.push(("venv".into(), val));
    }
    let rp = project.get_str("requires-python");
    if let Some(rp) = rp {
        p.info.push(("Python".into(), rp.to_string()));
    }
    let tag = match rp {
        Some(rp) => format!("Python {rp}"),
        None => "Python".into(),
    };
    p.tags.push((
        "python".into(),
        if label == "Python" {
            tag
        } else {
            format!("{label} · {tag}")
        },
    ));
    p.sections.push(sec);
    p.kinds.push("python".into());
}
