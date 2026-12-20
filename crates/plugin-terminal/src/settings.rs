//! User settings, persisted as JSON in the plugin's data directory.

use std::path::Path;

use egui::Color32;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::palette::{Theme, DARK_ANSI};

/// One colour, stored as `"#rrggbb"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub fn of(c: Color32) -> Rgb {
        Rgb([c.r(), c.g(), c.b()])
    }

    pub fn color(self) -> Color32 {
        Color32::from_rgb(self.0[0], self.0[1], self.0[2])
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }

    /// `#rgb`, `#rrggbb`, `#rrrrggggbbbb`, `rgb(r,g,b)` or `rgba(r,g,b,a)`:
    /// the forms terminal profiles are stored in.
    pub fn parse(text: &str) -> Option<Rgb> {
        let t = text.trim();
        if let Some(hex) = t.strip_prefix('#') {
            if !hex.is_ascii() || hex.is_empty() || hex.len() % 3 != 0 || hex.len() > 12 {
                return None;
            }
            let n = hex.len() / 3;
            let mut out = [0u8; 3];
            for (i, slot) in out.iter_mut().enumerate() {
                let part = &hex[i * n..(i + 1) * n];
                let v = u32::from_str_radix(part, 16).ok()?;
                *slot = match n {
                    1 => (v * 17) as u8,
                    2 => v as u8,
                    3 => (v >> 4) as u8,
                    _ => (v >> 8) as u8,
                };
            }
            return Some(Rgb(out));
        }
        let inner = t
            .strip_prefix("rgba(")
            .or_else(|| t.strip_prefix("rgb("))?
            .strip_suffix(')')?;
        let mut parts = inner.split(',').map(str::trim);
        let mut out = [0u8; 3];
        for slot in &mut out {
            *slot = parts.next()?.parse::<u8>().ok()?;
        }
        (parts.count() <= 1).then_some(Rgb(out))
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Rgb, D::Error> {
        let text = String::deserialize(d)?;
        Rgb::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("no colour: {text}")))
    }
}

/// The terminal's own colours. Unused until `custom` is on; until then the
/// terminal follows the app's light or dark appearance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub custom: bool,
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
    /// The eight normal colours, then the eight bright ones.
    pub palette: [Rgb; 16],
    /// Bold text in a normal colour is drawn in the bright one.
    pub bold_is_bright: bool,
    /// Colour of bold text that has no colour of its own.
    pub bold: Option<Rgb>,
}

impl Default for Colors {
    fn default() -> Self {
        let t = Theme::dark();
        Colors {
            custom: false,
            foreground: Rgb::of(t.fg),
            background: Rgb::of(t.bg),
            cursor: Rgb::of(t.cursor),
            palette: DARK_ANSI.map(Rgb::of),
            bold_is_bright: true,
            bold: None,
        }
    }
}

impl Colors {
    /// `base` (the app's appearance) with the user's colours on top.
    pub fn apply(&self, base: Theme) -> Theme {
        if !self.custom {
            return base;
        }
        let bg = self.background.color();
        let luma = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
        Theme {
            dark: luma < 128.0,
            fg: self.foreground.color(),
            bg,
            cursor: self.cursor.color(),
            selection: base.selection,
            ansi: self.palette.map(Rgb::color),
            bold_bright: self.bold_is_bright,
            bold: self.bold.map(Rgb::color),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Shell to run; empty means `$SHELL` (fallback `/bin/zsh`).
    pub shell: String,
    pub font_size: f32,
    /// Option sends ESC+key instead of typing the layout's character.
    pub option_as_meta: bool,
    /// When you `cd` in the terminal, the pane above follows.
    pub pane_follows_terminal: bool,
    pub scrollback_lines: usize,
    /// Show copy/move/delete/… done in the GUI as shell commands.
    pub show_file_actions: bool,
    pub colors: Colors,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shell: String::new(),
            font_size: 12.0,
            // Off by default: many layouts (e.g. German) need Option for
            // characters like @ ~ | { }.
            option_as_meta: false,
            pane_follows_terminal: true,
            scrollback_lines: 10_000,
            show_file_actions: true,
            colors: Colors::default(),
        }
    }
}

pub const MIN_SCROLLBACK: usize = 1_000;
pub const MAX_SCROLLBACK: usize = 200_000;

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(dir.join("settings.json"), json)
    }

    pub fn sanitized(mut self) -> Settings {
        self.font_size = if self.font_size.is_finite() {
            self.font_size.clamp(8.0, 32.0)
        } else {
            12.0
        };
        self.scrollback_lines = self.scrollback_lines.clamp(MIN_SCROLLBACK, MAX_SCROLLBACK);
        self.shell = self.shell.trim().to_owned();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        let s = Settings {
            shell: "/bin/bash".into(),
            font_size: 14.0,
            option_as_meta: true,
            pane_follows_terminal: false,
            scrollback_lines: 5000,
            show_file_actions: false,
            colors: Colors {
                custom: true,
                background: Rgb([0x28, 0x2a, 0x36]),
                bold_is_bright: false,
                bold: Some(Rgb([0x6e, 0x46, 0xa4])),
                ..Colors::default()
            },
        };
        s.save(dir.path()).unwrap();
        assert_eq!(Settings::load(dir.path()), s);
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"font_size": 100, "scrollback_lines": 3}"#,
        )
        .unwrap();
        let l = Settings::load(dir.path());
        assert_eq!(l.font_size, 32.0);
        assert_eq!(l.scrollback_lines, MIN_SCROLLBACK);
        assert!(l.pane_follows_terminal);
        assert!(
            l.show_file_actions,
            "on by default, also for older settings files"
        );
    }

    #[test]
    fn colours_in_the_forms_profiles_use() {
        assert_eq!(Rgb::parse("#282A36"), Some(Rgb([0x28, 0x2a, 0x36])));
        assert_eq!(Rgb::parse("#fa0"), Some(Rgb([0xff, 0xaa, 0x00])));
        assert_eq!(Rgb::parse("#28282a2a3636"), Some(Rgb([0x28, 0x2a, 0x36])));
        assert_eq!(Rgb::parse("rgb(7,54,66)"), Some(Rgb([7, 54, 66])));
        assert_eq!(Rgb::parse(" rgba(7, 54, 66, 0.5) "), Some(Rgb([7, 54, 66])));
        for bad in [
            "",
            "#",
            "#12",
            "#gggggg",
            "rgb(1,2)",
            "rgb(1,2,300)",
            "red",
            "#äöü",
            "#28_2a_36",
        ] {
            assert_eq!(Rgb::parse(bad), None, "{bad}");
        }
        assert_eq!(Rgb([0x28, 0x2a, 0x36]).hex(), "#282a36");
    }

    #[test]
    fn custom_colours_replace_the_theme_only_when_on() {
        let base = Theme::light();
        let mut c = Colors::default();
        assert_eq!(c.apply(base), base, "off: the app's appearance");
        c.custom = true;
        c.background = Rgb([0x28, 0x2a, 0x36]);
        c.palette[1] = Rgb([0xe3, 0x56, 0xa7]);
        c.bold_is_bright = false;
        c.bold = Some(Rgb([0x6e, 0x46, 0xa4]));
        let t = c.apply(base);
        assert!(t.dark);
        assert_eq!(t.bg, Color32::from_rgb(0x28, 0x2a, 0x36));
        assert_eq!(t.ansi[1], Color32::from_rgb(0xe3, 0x56, 0xa7));
        assert!(!t.bold_bright);
        assert_eq!(t.bold, Some(Color32::from_rgb(0x6e, 0x46, 0xa4)));
        assert_eq!(t.selection, base.selection);
    }

    #[test]
    fn colours_in_a_hand_edited_file() {
        // Hand-edited files: one bad colour makes the whole file invalid,
        // and the defaults apply (as for any other unreadable file).
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r##"{"colors": {"custom": true, "background": "#282a36"}}"##,
        )
        .unwrap();
        let l = Settings::load(dir.path());
        assert!(l.colors.custom);
        assert_eq!(l.colors.background, Rgb([0x28, 0x2a, 0x36]));
        assert_eq!(l.colors.palette, Colors::default().palette);
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"font_size": 15, "colors": {"background": "nope"}}"#,
        )
        .unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }
}
