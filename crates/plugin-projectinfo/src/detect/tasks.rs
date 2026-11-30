//! Task runners: Make targets, just recipes and Taskfile tasks.

use super::*;

pub(super) fn detect_make(p: &mut Project, _chain: &[String]) {
    for f in MAKEFILES {
        p.watch.push(pj(&p.root, f));
    }
    let Some(path) = has_any(&p.root, MAKEFILES) else {
        return;
    };
    let targets = read_cached(&path, "make", 4 * MB, |t| Ok(parsers::parse_makefile(t))).ok();
    let mut sec = new_section("make", "Make", "make", Some(basename(&path).to_string()));
    for (t, desc) in targets.as_deref().map(Vec::as_slice).unwrap_or(&[]) {
        let detail = desc.clone().unwrap_or_else(|| format!("make {t}"));
        sec.scripts.push(script(
            "make",
            t,
            format!("make {}", q(t)),
            Some(detail),
            desc.clone(),
            "hammer",
        ));
    }
    p.tags.push(("make".into(), "Make".into()));
    p.sections.push(sec);
    p.kinds.push("make".into());
}

pub(super) fn detect_just(p: &mut Project, _chain: &[String]) {
    for f in JUSTFILES {
        p.watch.push(pj(&p.root, f));
    }
    let Some(path) = has_any(&p.root, JUSTFILES) else {
        return;
    };
    let recipes = read_cached(&path, "just", 4 * MB, |t| Ok(parsers::parse_justfile(t))).ok();
    let mut sec = new_section("just", "just", "just", Some(basename(&path).to_string()));
    for (name, desc, needs) in recipes.as_deref().map(Vec::as_slice).unwrap_or(&[]) {
        let detail = desc.clone().unwrap_or_else(|| format!("just {name}"));
        let detail = if *needs {
            tr!("detail.needs_args", detail = detail)
        } else {
            detail
        };
        sec.scripts.push(script_args(
            "just",
            name,
            format!("just {}", q(name)),
            Some(detail),
            desc.clone(),
            "hammer",
            *needs,
        ));
    }
    p.tags.push(("just".into(), "just".into()));
    p.sections.push(sec);
    p.kinds.push("just".into());
}

pub(super) fn detect_task(p: &mut Project, _chain: &[String]) {
    for f in TASKFILES {
        p.watch.push(pj(&p.root, f));
    }
    let Some(path) = has_any(&p.root, TASKFILES) else {
        return;
    };
    let tasks = match read_yaml(&path) {
        Ok(doc) => parsers::yaml_children(&doc, "tasks"),
        Err(ReadErr::Bad(e)) => {
            p.problems.push(format!("{}: {e}", basename(&path)));
            Vec::new()
        }
        Err(ReadErr::Missing) => Vec::new(),
    };
    let mut sec = new_section("task", "Task", "task", Some(basename(&path).to_string()));
    for (name, fields) in tasks {
        let field = |k: &str| {
            fields
                .iter()
                .find(|(f, _)| f == k)
                .map(|(_, v)| v.clone())
                .filter(|v| !v.is_empty())
        };
        if field("internal").as_deref() == Some("true") {
            continue;
        }
        let desc = field("desc").or_else(|| field("summary"));
        let detail = desc.clone().unwrap_or_else(|| format!("task {name}"));
        sec.scripts.push(script(
            "task",
            &name,
            format!("task {}", q(&name)),
            Some(detail),
            desc,
            "hammer",
        ));
    }
    p.tags.push(("task".into(), "Task".into()));
    p.sections.push(sec);
    p.kinds.push("task".into());
}
