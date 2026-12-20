//! Takes the colours of GNOME Terminal's default profile, so a prompt looks
//! in Manta as it does there. Reads only; nothing in the profile changes.

use std::process::{Command, Stdio};

use crate::settings::{Colors, Rgb};

/// What [`import`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The profile's visible name (may be empty).
    pub name: String,
    pub colors: Colors,
}

const PROFILES: &str = "/org/gnome/terminal/legacy/profiles:/";

/// One key of the profile list (`profile` is `None`) or of a profile, as
/// GVariant text (`'text'`, `true`, `['a', 'b']`). `None` if unset.
pub type Read<'a> = &'a dyn Fn(Option<&str>, &str) -> Option<String>;

/// Asks `gsettings` (knows the defaults of unset keys), then `dconf`
/// (works without the installed schema).
pub fn read_desktop(profile: Option<&str>, key: &str) -> Option<String> {
    let run = |program: &str, args: &[&str]| -> Option<String> {
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    let (schema, path) = match profile {
        None => (
            "org.gnome.Terminal.ProfilesList".to_owned(),
            PROFILES.to_owned(),
        ),
        Some(id) => (
            "org.gnome.Terminal.Legacy.Profile".to_owned(),
            format!("{PROFILES}:{id}/"),
        ),
    };
    run("gsettings", &["get", &format!("{schema}:{path}"), key])
        .or_else(|| run("dconf", &["read", &format!("{path}{key}")]))
}

/// The text between the quotes of a GVariant string.
fn unquote(v: &str) -> Option<&str> {
    let v = v.trim();
    let inner = v
        .strip_prefix('\'')
        .and_then(|r| r.strip_suffix('\''))
        .or_else(|| v.strip_prefix('"').and_then(|r| r.strip_suffix('"')))?;
    Some(inner)
}

/// The strings of a GVariant string list (`['a', 'b']`, `@as []`).
fn strings(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = v;
    while let Some(start) = rest.find(['\'', '"']) {
        let quote = rest[start..].chars().next().unwrap_or('\'');
        let after = &rest[start + 1..];
        let Some(end) = after.find(quote) else { break };
        out.push(&after[..end]);
        rest = &after[end + 1..];
    }
    out
}

/// The default profile's colours on top of `current` (what a profile leaves
/// to the desktop theme stays as it is). `None` without a profile or
/// without any colour in it.
pub fn import(read: Read<'_>, current: &Colors) -> Option<Imported> {
    let id = read(None, "default")
        .as_deref()
        .and_then(unquote)
        .map(str::to_owned)
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))?;
    let get = |key: &str| read(Some(&id), key);
    let flag = |key: &str| get(key).map(|v| v.trim() == "true");
    let color = |key: &str| get(key).as_deref().and_then(unquote).and_then(Rgb::parse);

    let mut colors = current.clone();
    let mut found = false;
    if let Some(list) = get("palette") {
        let parsed: Vec<Rgb> = strings(&list).into_iter().filter_map(Rgb::parse).collect();
        if let Ok(palette) = <[Rgb; 16]>::try_from(parsed) {
            colors.palette = palette;
            found = true;
        }
    }
    // Unset means "as the desktop theme", which Manta cannot ask for.
    if flag("use-theme-colors") == Some(false) {
        if let Some(c) = color("foreground-color") {
            colors.foreground = c;
            colors.cursor = c;
            found = true;
        }
        if let Some(c) = color("background-color") {
            colors.background = c;
            found = true;
        }
        colors.bold = match flag("bold-color-same-as-fg") {
            Some(false) => color("bold-color"),
            _ => None,
        };
        if flag("cursor-colors-set") == Some(true) {
            if let Some(c) = color("cursor-background-color") {
                colors.cursor = c;
            }
        }
    }
    if !found {
        return None;
    }
    colors.bold_is_bright = flag("bold-is-bright").unwrap_or(false);
    colors.custom = true;
    let name = get("visible-name")
        .as_deref()
        .and_then(unquote)
        .unwrap_or_default()
        .to_owned();
    Some(Imported { name, colors })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "d9d2db79-c07f-463b-9ed1-92fd24e3fd42";

    fn profile(
        keys: &'static [(&'static str, &'static str)],
    ) -> impl Fn(Option<&str>, &str) -> Option<String> {
        move |profile, key| match profile {
            None => (key == "default").then(|| format!("'{ID}'")),
            Some(id) => {
                assert_eq!(id, ID);
                keys.iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| (*v).to_owned())
            }
        }
    }

    const DRACULA: &[(&str, &str)] = &[
        ("background-color", "'#282A36'"),
        ("bold-color", "'#6E46A4'"),
        ("bold-color-same-as-fg", "false"),
        ("bold-is-bright", "false"),
        ("cursor-colors-set", "false"),
        ("foreground-color", "'#F8F8F2'"),
        ("palette", "['#262626', '#E356A7', '#42E66C', '#E4F34A', '#9B6BDF', '#E64747', '#75D7EC', '#EFA554', '#7A7A7A', '#FF79C6', '#50FA7B', '#F1FA8C', '#BD93F9', '#FF5555', '#8BE9FD', '#FFB86C']"),
        ("use-theme-colors", "false"),
        ("visible-name", "'Dracula'"),
    ];

    #[test]
    fn a_profile_with_its_own_colours() {
        let got = import(&profile(DRACULA), &Colors::default()).unwrap();
        assert_eq!(got.name, "Dracula");
        let c = got.colors;
        assert!(c.custom);
        assert_eq!(c.background, Rgb([0x28, 0x2a, 0x36]));
        assert_eq!(c.foreground, Rgb([0xf8, 0xf8, 0xf2]));
        assert_eq!(c.cursor, c.foreground, "no cursor colour: as the text");
        assert_eq!(c.palette[0], Rgb([0x26, 0x26, 0x26]));
        assert_eq!(c.palette[4], Rgb([0x9b, 0x6b, 0xdf]));
        assert_eq!(c.palette[15], Rgb([0xff, 0xb8, 0x6c]));
        assert!(!c.bold_is_bright);
        assert_eq!(c.bold, Some(Rgb([0x6e, 0x46, 0xa4])));
    }

    #[test]
    fn rgb_notation_and_a_cursor_colour() {
        let got = import(
            &profile(&[
                ("background-color", "'rgb(67,31,31)'"),
                ("foreground-color", "'rgb(160,187,196)'"),
                ("cursor-colors-set", "true"),
                ("cursor-background-color", "'rgb(217,191,191)'"),
                ("bold-color-same-as-fg", "true"),
                ("bold-color", "'#6E46A4'"),
                ("bold-is-bright", "true"),
                ("use-theme-colors", "false"),
            ]),
            &Colors::default(),
        )
        .unwrap();
        assert_eq!(got.name, "");
        assert_eq!(got.colors.background, Rgb([67, 31, 31]));
        assert_eq!(got.colors.cursor, Rgb([217, 191, 191]));
        assert_eq!(got.colors.bold, None, "bold as the text");
        assert!(got.colors.bold_is_bright);
        assert_eq!(
            got.colors.palette,
            Colors::default().palette,
            "no palette: kept"
        );
    }

    #[test]
    fn theme_colours_keep_text_and_background() {
        let before = Colors {
            background: Rgb([1, 2, 3]),
            ..Colors::default()
        };
        let got = import(
            &profile(&[
                ("use-theme-colors", "true"),
                ("background-color", "'#ffffff'"),
                ("palette", "['#000', '#111', '#222', '#333', '#444', '#555', '#666', '#777', '#888', '#999', '#aaa', '#bbb', '#ccc', '#ddd', '#eee', '#fff']"),
            ]),
            &before,
        )
        .unwrap();
        assert_eq!(got.colors.background, Rgb([1, 2, 3]));
        assert_eq!(got.colors.palette[15], Rgb([255, 255, 255]));
        assert!(got.colors.custom);
    }

    #[test]
    fn nothing_to_take() {
        let none = |_: Option<&str>, _: &str| None;
        assert_eq!(import(&none, &Colors::default()), None, "no terminal");
        assert_eq!(
            import(&profile(&[]), &Colors::default()),
            None,
            "empty profile"
        );
        let short = profile(&[("palette", "['#000', '#111']")]);
        assert_eq!(
            import(&short, &Colors::default()),
            None,
            "palette too short"
        );
        let odd = |p: Option<&str>, _: &str| p.is_none().then(|| "'; rm -rf /'".to_owned());
        assert_eq!(import(&odd, &Colors::default()), None, "not a profile id");
    }

    #[test]
    fn variant_text() {
        assert_eq!(unquote("'Dracula'"), Some("Dracula"));
        assert_eq!(unquote("\"It's\""), Some("It's"));
        assert_eq!(unquote("true"), None);
        assert_eq!(strings("@as []"), Vec::<&str>::new());
        assert_eq!(
            strings("['rgb(7,54,66)', '#fff']"),
            vec!["rgb(7,54,66)", "#fff"]
        );
    }
}
