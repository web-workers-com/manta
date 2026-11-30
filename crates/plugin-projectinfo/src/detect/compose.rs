//! Docker Compose: commands, services, and the containers commands run in.

use super::*;

pub(super) fn detect_compose(p: &mut Project, _chain: &[String]) {
    let root = p.root.clone();
    for f in COMPOSE_FILES {
        p.watch.push(pj(&root, f));
    }
    let Some(path) = has_any(&root, COMPOSE_FILES) else {
        return;
    };
    let services: Vec<String> = match read_yaml(&path) {
        Ok(doc) => {
            let sail = pj(&root, "vendor/bin/sail");
            p.watch.push(sail.clone());
            let c = container::read_compose(&doc, basename(&path), is_file(&sail));
            if !c.services.is_empty() || c.sail {
                p.containers = Some(c);
            }
            parsers::yaml_children(&doc, "services")
                .into_iter()
                .map(|(n, _)| n)
                .collect()
        }
        Err(ReadErr::Bad(e)) => {
            p.problems.push(format!("{}: {e}", basename(&path)));
            Vec::new()
        }
        Err(ReadErr::Missing) => Vec::new(),
    };
    let mut sec = new_section(
        "compose",
        "Docker Compose",
        "compose",
        Some(basename(&path).to_string()),
    );
    for (name, args, desc, icon) in [
        ("up -d", "up -d", tr!("desc.compose_up"), "play"),
        ("down", "down", tr!("desc.compose_down"), "stop"),
        ("ps", "ps", tr!("desc.compose_ps"), "list"),
        ("logs -f", "logs -f", tr!("desc.compose_logs"), "text"),
        ("down -v", "down -v", tr!("desc.compose_down_v"), "trash"),
    ] {
        sec.scripts.push(script(
            "compose",
            name,
            format!("docker compose {args}"),
            None,
            Some(desc.into()),
            icon,
        ));
    }
    for s in &services {
        sec.scripts.push(script(
            "compose",
            &format!("logs -f {s}"),
            format!("docker compose logs -f {}", q(s)),
            None,
            Some(tr!("desc.compose_logs_one", service = s)),
            "text",
        ));
    }
    let tag = if services.is_empty() {
        "Compose".to_string()
    } else {
        tr!("tag.compose_services", count = services.len())
    };
    if !services.is_empty() {
        p.info.push(("Services".into(), services.join(", ")));
    }
    p.tags.push(("compose".into(), tag));
    p.sections.push(sec);
    p.kinds.push("compose".into());
}
