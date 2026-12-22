//! Symbol style: how keyboard shortcuts and platform terms are shown.
//!
//! All texts are written the Mac way: `⇧⌘P`, "Finder", "this Mac",
//! "Keychain". [`SymbolStyle::Apple`] shows them like that.
//! [`SymbolStyle::Standard`] rewrites them when they are looked up: key
//! names instead of the symbols (`Ctrl+Shift+P`, in German
//! `Strg+Umschalt+P`) and neutral terms ("file manager", "this computer",
//! "password store").
//!
//! The style only changes what is shown. Which keys a shortcut uses is
//! decided where the input is read, not here.
//!
//! Standard is the default everywhere but on macOS. Tests run with Apple
//! unless they ask for Standard ([`with_style`]): their expected texts are
//! the catalog's own (`MANTA_SYMBOL_STYLE` in `.cargo/config.toml`).

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// How shortcuts and platform terms are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolStyle {
    /// Key names and neutral terms.
    Standard,
    /// The Mac's symbols and terms.
    Apple,
}

impl Default for SymbolStyle {
    /// The platform's own style.
    fn default() -> Self {
        if cfg!(target_os = "macos") {
            SymbolStyle::Apple
        } else {
            SymbolStyle::Standard
        }
    }
}

impl SymbolStyle {
    pub const ALL: [SymbolStyle; 2] = [SymbolStyle::Standard, SymbolStyle::Apple];

    /// Catalog key of the style's name.
    pub fn key(self) -> &'static str {
        match self {
            SymbolStyle::Standard => "symbol_style.standard",
            SymbolStyle::Apple => "symbol_style.apple",
        }
    }
}

const UNSET: u8 = u8::MAX;
static STYLE: AtomicU8 = AtomicU8::new(UNSET);

thread_local! {
    static OVERRIDE: Cell<Option<SymbolStyle>> = const { Cell::new(None) };
}

/// The style for runs that never set one, from `MANTA_SYMBOL_STYLE`
/// (`apple` or `standard`). `.cargo/config.toml` sets it to `apple` for
/// `cargo test`: the tests expect the catalog's own texts.
fn env_style() -> Option<SymbolStyle> {
    static ENV: std::sync::OnceLock<Option<SymbolStyle>> = std::sync::OnceLock::new();
    *ENV.get_or_init(
        || match std::env::var("MANTA_SYMBOL_STYLE").ok()?.as_str() {
            "apple" => Some(SymbolStyle::Apple),
            "standard" => Some(SymbolStyle::Standard),
            _ => None,
        },
    )
}

/// The active style: this thread's override, else the app's, else
/// `MANTA_SYMBOL_STYLE`, else the platform's.
pub fn current() -> SymbolStyle {
    if let Some(s) = OVERRIDE.with(Cell::get) {
        return s;
    }
    match STYLE.load(Ordering::Relaxed) {
        0 => SymbolStyle::Standard,
        1 => SymbolStyle::Apple,
        _ => env_style().unwrap_or_default(),
    }
}

/// Set the app's style (from the settings).
pub fn set(style: SymbolStyle) {
    STYLE.store(style as u8, Ordering::Relaxed);
}

/// Run `f` with `style` on this thread (tests, renders).
pub fn with_style<R>(style: SymbolStyle, f: impl FnOnce() -> R) -> R {
    let prev = OVERRIDE.with(|o| o.replace(Some(style)));
    struct Reset(Option<SymbolStyle>);
    impl Drop for Reset {
        fn drop(&mut self) {
            OVERRIDE.with(|o| o.set(self.0));
        }
    }
    let _reset = Reset(prev);
    f()
}

/// Force this thread's style until called again with `None`.
pub fn set_thread_style(style: Option<SymbolStyle>) {
    OVERRIDE.with(|o| o.set(style));
}

// ---------------------------------------------------------------- keys

/// Modifier slots in the order they are written: Ctrl, Cmd, Alt, Shift.
const CTRL: usize = 0;
const CMD: usize = 1;
const ALT: usize = 2;
const SHIFT: usize = 3;

fn modifier(c: char) -> Option<usize> {
    match c {
        '⌃' => Some(CTRL),
        // Everywhere but on a Mac the Command shortcuts are on Ctrl.
        '⌘' if cfg!(target_os = "macos") => Some(CMD),
        '⌘' => Some(CTRL),
        '⌥' => Some(ALT),
        '⇧' => Some(SHIFT),
        _ => None,
    }
}

fn modifier_name(slot: usize, l: Lang) -> &'static str {
    match slot {
        CTRL => match l {
            Lang::De => "Strg",
            _ => "Ctrl",
        },
        CMD => "Cmd",
        ALT if cfg!(target_os = "macos") => "Option",
        ALT => "Alt",
        _ => match l {
            Lang::De => "Umschalt",
            Lang::Es => "Mayús",
            Lang::Fr => "Maj",
            Lang::It => "Maiusc",
            Lang::En | Lang::Zh | Lang::Ru => "Shift",
        },
    }
}

/// The name of a key that the Mac shows as a symbol.
fn key_name(c: char, l: Lang) -> Option<&'static str> {
    Some(match c {
        '⌫' => match l {
            Lang::De => "Rücktaste",
            Lang::Es => "Retroceso",
            Lang::Fr => "Retour arrière",
            _ => "Backspace",
        },
        '⌦' => match l {
            Lang::De => "Entf",
            Lang::Es | Lang::Fr => "Supr",
            Lang::It => "Canc",
            _ => "Del",
        },
        '↩' | '⏎' => match l {
            Lang::De => "Eingabe",
            Lang::Es => "Intro",
            Lang::Fr => "Entrée",
            Lang::It => "Invio",
            _ => "Enter",
        },
        '⇥' => "Tab",
        '⎋' => match l {
            Lang::Fr => "Échap",
            _ => "Esc",
        },
        '␣' => match l {
            Lang::De => "Leertaste",
            Lang::Es => "Espacio",
            Lang::Fr => "Espace",
            Lang::It => "Spazio",
            Lang::Ru => "Пробел",
            Lang::Zh => "空格",
            Lang::En => "Space",
        },
        _ => return None,
    })
}

fn has_key_symbols(s: &str, l: Lang) -> bool {
    s.chars()
        .any(|c| modifier(c).is_some() || key_name(c, l).is_some())
}

/// `s` with the Mac's key symbols written as key names: `⇧⌘P` becomes
/// `Ctrl+Shift+P`, `⌘⌫` becomes `Ctrl+Backspace`. Modifiers that stand
/// alone in a sentence ("hold ⌥ while dragging") get their name without
/// a plus.
fn keys_in(s: &str, l: Lang) -> Cow<'_, str> {
    if !has_key_symbols(s, l) {
        return Cow::Borrowed(s);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if modifier(c).is_none() {
            match key_name(c, l) {
                Some(name) => out.push_str(name),
                None => out.push(c),
            }
            i += 1;
            continue;
        }
        let mut held = [false; 4];
        while let Some(slot) = chars.get(i).copied().and_then(modifier) {
            held[slot] = true;
            i += 1;
        }
        let count = held.iter().filter(|h| **h).count();
        let names: Vec<&str> = (0..4)
            .filter(|slot| held[*slot])
            .map(|slot| modifier_name(slot, l))
            .collect();
        out.push_str(&names.join("+"));
        // Is a key next, or does the sentence go on?
        let next = chars.get(i).copied();
        let after = chars.get(i + 1).copied();
        let ends = |c: Option<char>| c.is_none_or(|c| c.is_whitespace());
        let key_follows = match next {
            None => false,
            Some(n) if n.is_whitespace() => false,
            Some('/' | ')' | '”' | '“' | '»' | '«' | '"' | '、' | '，' | '。') => false,
            // "press ⌥." ends a sentence; "⇧⌘." and "⌘," are shortcuts.
            Some('.' | ',' | ';' | ':' | '!') => {
                !(count == 1 && !held[CTRL] && !held[CMD] && ends(after))
            }
            Some(_) => true,
        };
        if key_follows {
            out.push('+');
        }
    }
    Cow::Owned(out)
}

// ---------------------------------------------------------------- terms

/// Mac terms and their neutral wording, per language. Longer phrases come
/// first: each carries the article or preposition its replacement needs.
fn terms(l: Lang) -> &'static [(&'static str, &'static str)] {
    match l {
        Lang::En => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "For ⌘T, “New Tab” in the Dock menu and a start without a saved session.",
                "For ⌘T and a start without a saved session.",
            ),
            ("in System Settings", "in the system settings"),
            ("Only available on macOS.", "Only available on macOS."),
            ("The Desktop, the Finder icon", "The Desktop, the file manager icon"),
            ("the Finder icon", "the file manager icon"),
            ("inside Finder windows", "inside file manager windows"),
            ("Use Option as", "Use Alt as"),
            ("Option+key", "Alt+key"),
            ("Docker Desktop", "Docker"),
            ("Activity Monitor", "the system monitor"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "File System"),
            ("Quick Look (macOS)", "Quick View"),
            ("Quick Look", "Quick View"),
            ("your macOS Keychain", "your password store"),
            ("the macOS Keychain", "the password store"),
            ("the Keychain", "the password store"),
            ("your Keychain", "your password store"),
            ("in Keychain", "in the password store"),
            ("Keychain", "password store"),
            ("a macOS sandbox", "a sandbox"),
            ("The macOS sandbox", "The sandbox"),
            ("the macOS sandbox", "the sandbox"),
            ("macOS version", "system version"),
            ("This Mac", "This Computer"),
            ("this Mac", "this computer"),
            ("Your Mac's", "Your computer's"),
            ("your Mac's", "your computer's"),
            ("your Mac", "your computer"),
            ("in Finder", "in the file manager"),
            ("with Finder", "with the file manager"),
            ("Finder", "the file manager"),
            ("macOS", "the system"),
        ],
        Lang::De => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "Für ⌘T, „Neuer Tab“ im Dock-Menü und einen Start ohne gespeicherte Sitzung.",
                "Für ⌘T und einen Start ohne gespeicherte Sitzung.",
            ),
            ("In Terminal.app öffnen", "Im Terminal öffnen"),
            ("Nur unter macOS verfügbar.", "Nur unter macOS verfügbar."),
            ("zu macOS", "zum System"),
            ("von macOS", "vom System"),
            ("deines Mac ", "deines Computers "),
            ("dieses Macs", "dieses Computers"),
            ("Wahltaste+Taste", "Alt+Taste"),
            ("Wahltaste", "Alt-Taste"),
            ("Docker Desktop", "Docker"),
            ("Aktivitätsanzeige", "Systemüberwachung"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "Dateisystem"),
            ("Schnellansicht (macOS)", "Schnellansicht"),
            ("macOS-Schlüsselbund", "Passwortspeicher"),
            ("Schlüsselbund", "Passwortspeicher"),
            ("macOS-Sandbox", "Sandbox"),
            ("macOS-Version", "Systemversion"),
            ("Dieser Mac", "Dieser Computer"),
            ("Diesen Mac", "Diesen Computer"),
            ("diesen Mac", "diesen Computer"),
            ("diesem Mac", "diesem Computer"),
            ("deinem Mac", "deinem Computer"),
            ("deines Macs", "deines Computers"),
            ("Finders", "Dateimanagers"),
            ("Finder", "Dateimanager"),
            ("in macOS", "im System"),
            ("macOS", "das System"),
        ],
        Lang::Zh => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "用于 ⌘T、程序坞菜单中的“新建标签页”以及没有已存储会话时的启动。",
                "用于 ⌘T 以及没有已存储会话时的启动。",
            ),
            ("仅在 macOS 上可用。", "仅在 macOS 上可用。"),
            ("在 Terminal.app 中", "在终端中"),
            ("返回 Mac 的", "返回电脑的"),
            (" macOS 沙盒", "沙盒"),
            ("macOS 沙盒", "沙盒"),
            ("此 Mac ", "此电脑"),
            ("这台 Mac ", "这台电脑"),
            ("你的 Mac ", "你的电脑"),
            (" macOS ", "系统"),
            (" macOS", "系统"),
            ("macOS ", "系统"),
            ("Option 键", "Alt 键"),
            ("Option+", "Alt+"),
            ("像 Finder 一样", "像文件管理器一样"),
            ("Docker Desktop", "Docker"),
            ("活动监视器", "系统监视器"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "文件系统"),
            ("快速查看（macOS）", "快速查看"),
            ("macOS 钥匙串", "密码存储"),
            ("钥匙串", "密码存储"),
            ("访达", "文件管理器"),
            ("此 Mac", "此电脑"),
            ("这台 Mac", "这台电脑"),
            ("你的 Mac", "你的电脑"),
            ("macOS", "系统"),
        ],
        Lang::Es => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "Para ⌘T, «Nueva pestaña» en el menú del Dock y un inicio sin sesión guardada.",
                "Para ⌘T y un inicio sin sesión guardada.",
            ),
            ("en Ajustes del Sistema", "en los ajustes del sistema"),
            ("Solo disponible en macOS.", "Solo disponible en macOS."),
            ("en Terminal.app", "en el terminal"),
            ("Opción+tecla", "Alt+tecla"),
            ("Usar Opción", "Usar Alt"),
            ("Docker Desktop", "Docker"),
            ("Monitor de Actividad", "el monitor del sistema"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "Sistema de archivos"),
            ("Vista Rápida (macOS)", "Vista Rápida"),
            ("Llavero de macOS", "almacén de contraseñas"),
            ("el Llavero", "el almacén de contraseñas"),
            ("Llavero", "almacén de contraseñas"),
            ("aislado de macOS", "aislado"),
            ("versión de macOS", "versión del sistema"),
            ("Este Mac", "Este ordenador"),
            ("este Mac", "este ordenador"),
            ("tu Mac", "tu ordenador"),
            ("los Mac", "los ordenadores"),
            ("en Finder", "en el gestor de archivos"),
            ("de Finder", "del gestor de archivos"),
            ("El Finder", "El gestor de archivos"),
            ("el Finder", "el gestor de archivos"),
            ("Finder", "el gestor de archivos"),
            ("de macOS", "del sistema"),
            ("macOS", "el sistema"),
        ],
        Lang::Fr => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "Pour ⌘T, «\u{a0}Nouvel onglet\u{a0}» dans le menu du Dock et un démarrage sans session enregistrée.",
                "Pour ⌘T et un démarrage sans session enregistrée.",
            ),
            ("dans Réglages Système", "dans les réglages du système"),
            ("Disponible uniquement sur macOS.", "Disponible uniquement sur macOS."),
            ("dans Terminal.app", "dans le terminal"),
            ("Utiliser Option", "Utiliser Alt"),
            ("Option+touche", "Alt+touche"),
            ("Docker Desktop", "Docker"),
            ("Moniteur d’activité", "le moniteur système"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "Système de fichiers"),
            ("Coup d’œil (macOS)", "Coup d’œil"),
            (
                "votre trousseau macOS",
                "votre gestionnaire de mots de passe",
            ),
            ("trousseau macOS", "gestionnaire de mots de passe"),
            ("trousseau", "gestionnaire de mots de passe"),
            ("bac à sable macOS", "bac à sable"),
            ("version de macOS", "version du système"),
            ("Ce Mac", "Cet ordinateur"),
            ("ce Mac", "cet ordinateur"),
            ("votre Mac", "votre ordinateur"),
            ("les Mac", "les ordinateurs"),
            ("dans le Finder", "dans le gestionnaire de fichiers"),
            ("du Finder", "du gestionnaire de fichiers"),
            ("Le Finder", "Le gestionnaire de fichiers"),
            ("le Finder", "le gestionnaire de fichiers"),
            ("Finder", "gestionnaire de fichiers"),
            ("de macOS", "du système"),
            ("dans macOS", "dans le système"),
            ("macOS", "le système"),
        ],
        Lang::It => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "Per ⌘T, «Nuova scheda» nel menu del Dock e un avvio senza sessione salvata.",
                "Per ⌘T e un avvio senza sessione salvata.",
            ),
            ("in Impostazioni di Sistema", "nelle impostazioni di sistema"),
            ("Disponibile solo su macOS.", "Disponibile solo su macOS."),
            ("in Terminal.app", "nel terminale"),
            ("in macOS", "nel sistema"),
            ("orologio del Mac", "orologio del computer"),
            ("Opzione+tasto", "Alt+tasto"),
            ("Usa Opzione", "Usa Alt"),
            ("Docker Desktop", "Docker"),
            ("Monitoraggio Attività", "il monitor di sistema"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "File system"),
            ("Visualizzazione rapida (macOS)", "Visualizzazione rapida"),
            ("nel Portachiavi di macOS", "nell’archivio password"),
            ("nel Portachiavi", "nell’archivio password"),
            ("dal Portachiavi", "dall’archivio password"),
            ("il Portachiavi", "l’archivio password"),
            ("Portachiavi", "archivio password"),
            ("sandbox di macOS", "sandbox"),
            ("versione di macOS", "versione del sistema"),
            ("Questo Mac", "Questo computer"),
            ("questo Mac", "questo computer"),
            ("tuo Mac", "tuo computer"),
            ("sui Mac", "sui computer"),
            ("nel Finder", "nel gestore file"),
            ("del Finder", "del gestore file"),
            ("al Finder", "al gestore file"),
            ("Il Finder", "Il gestore file"),
            ("il Finder", "il gestore file"),
            ("Finder", "gestore file"),
            ("di macOS", "del sistema"),
            ("macOS", "il sistema"),
        ],
        Lang::Ru => &[
            // Whole sentences that describe how macOS does something:
            // the wording for other systems.
            (
                "Для ⌘T, «Новая вкладка» в меню Dock и запуска без сохранённого сеанса.",
                "Для ⌘T и запуска без сохранённого сеанса.",
            ),
            ("Доступно только в macOS.", "Доступно только в macOS."),
            ("в Terminal.app", "в терминале"),
            ("язык macOS", "язык системы"),
            ("файлов macOS", "файлов системы"),
            ("метку macOS", "метку системы"),
            ("песочницей macOS", "песочницей"),
            ("вашем Mac", "вашем компьютере"),
            ("ваш Mac", "ваш компьютер"),
            ("этот Mac", "этот компьютер"),
            ("этого Mac", "этого компьютера"),
            ("вне Finder", "вне файлового менеджера"),
            ("окнах Finder", "окнах файлового менеджера"),
            ("за Finder", "за файловым менеджером"),
            ("значок Finder", "значок файлового менеджера"),
            ("Использовать Option", "Использовать Alt"),
            ("Option+клавиша", "Alt+клавиша"),
            ("Docker Desktop", "Docker"),
            ("Terminal.app", "Terminal"),
            ("Macintosh HD", "Файловая система"),
            ("Быстрый просмотр (macOS)", "Быстрый просмотр"),
            ("Связке ключей macOS", "хранилище паролей"),
            ("Связке ключей", "хранилище паролей"),
            ("Связки ключей", "хранилища паролей"),
            ("Связку ключей", "хранилище паролей"),
            ("Связка ключей", "хранилище паролей"),
            ("песочнице macOS", "песочнице"),
            ("Песочница macOS", "Песочница"),
            ("версия macOS", "версия системы"),
            ("версию macOS", "версию системы"),
            ("Этот Mac", "Этот компьютер"),
            ("этом Mac", "этом компьютере"),
            ("в Finder", "в файловом менеджере"),
            ("Finder", "файловый менеджер"),
            ("в macOS", "в систему"),
            ("macOS", "система"),
        ],
    }
}

/// `s` with the Mac terms of language `l` replaced. A replacement that
/// starts the text or a sentence starts with a capital letter.
fn terms_in(s: &str, l: Lang) -> Cow<'_, str> {
    // A button with nothing but the name: no article.
    if s == "Finder" {
        match l {
            Lang::En => return Cow::Owned("File Manager".into()),
            Lang::Es => return Cow::Owned("Gestor de archivos".into()),
            _ => {}
        }
    }
    let table = terms(l);
    if !table.iter().any(|(from, _)| s.contains(from)) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 16);
    let mut rest = s;
    'text: while !rest.is_empty() {
        for (from, to) in table {
            if let Some(tail) = rest.strip_prefix(from) {
                let sentence_start = out.is_empty()
                    || out.ends_with(". ")
                    || out.ends_with(": ")
                    || out.ends_with('\n');
                let from_upper = from.chars().next().is_some_and(char::is_uppercase)
                    // A name with a small letter, at the start of a sentence
                    // too. After a colon only German goes on with a capital.
                    || (*from == "macOS" && (l == Lang::De || !out.ends_with(": ")));
                let mut to_chars = to.chars();
                match to_chars.next() {
                    Some(first) if sentence_start && from_upper => {
                        out.extend(first.to_uppercase());
                        out.push_str(to_chars.as_str());
                    }
                    _ => out.push_str(to),
                }
                rest = tail;
                continue 'text;
            }
        }
        let mut it = rest.chars();
        if let Some(c) = it.next() {
            out.push(c);
        }
        rest = it.as_str();
    }
    Cow::Owned(out)
}

// ---------------------------------------------------------------- lookup

/// `s` as the active style shows it, in language `l`.
pub fn text_in(s: &str, l: Lang) -> Cow<'_, str> {
    if current() == SymbolStyle::Apple {
        return Cow::Borrowed(s);
    }
    match terms_in(s, l) {
        Cow::Borrowed(s) => keys_in(s, l),
        Cow::Owned(t) => Cow::Owned(keys_in(&t, l).into_owned()),
    }
}

/// Only the key symbols of `s` as key names, whatever the active style; the
/// Mac's terms stay (the manual, which has its own chapters per system).
pub fn keys_as_names(s: &str, l: Lang) -> Cow<'_, str> {
    keys_in(s, l)
}

/// [`text_in`] for the active language.
pub fn text(s: &str) -> Cow<'_, str> {
    text_in(s, crate::i18n::lang())
}

/// [`text`] for an owned string (formatted texts).
pub fn text_owned(s: String) -> String {
    match text(&s) {
        Cow::Borrowed(_) => s,
        Cow::Owned(t) => t,
    }
}

/// [`text_in`] for catalog strings, which live forever: a rewritten text
/// is kept (and leaked) once per string and language. The catalogs are
/// finite, so is this.
pub fn static_text_in(s: &'static str, l: Lang) -> &'static str {
    if current() == SymbolStyle::Apple {
        return s;
    }
    type Key = (usize, usize, u8);
    static CACHE: Mutex<Option<HashMap<Key, &'static str>>> = Mutex::new(None);
    let key = (s.as_ptr() as usize, s.len(), l as u8);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some(t) = cache.get(&key) {
        return t;
    }
    let t: &'static str = match text_in(s, l) {
        Cow::Borrowed(_) => s,
        Cow::Owned(t) => Box::leak(t.into_boxed_str()),
    };
    cache.insert(key, t);
    t
}

/// [`static_text_in`] for the active language.
pub fn static_text(s: &'static str) -> &'static str {
    static_text_in(s, crate::i18n::lang())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn std(s: &str, l: Lang) -> String {
        with_style(SymbolStyle::Standard, || text_in(s, l).into_owned())
    }

    #[test]
    fn apple_leaves_everything() {
        with_style(SymbolStyle::Apple, || {
            assert_eq!(text_in("⇧⌘P in Finder", Lang::En), "⇧⌘P in Finder");
            assert_eq!(static_text_in("⌘C", Lang::De), "⌘C");
        });
    }

    #[test]
    fn default_follows_the_platform() {
        let expected = if cfg!(target_os = "macos") {
            SymbolStyle::Apple
        } else {
            SymbolStyle::Standard
        };
        assert_eq!(SymbolStyle::default(), expected);
        // `cargo test` sets MANTA_SYMBOL_STYLE=apple (.cargo/config.toml).
        assert_eq!(current(), SymbolStyle::Apple);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn shortcuts_become_key_names() {
        assert_eq!(std("⌘C", Lang::En), "Ctrl+C");
        assert_eq!(std("⇧⌘P", Lang::En), "Ctrl+Shift+P");
        assert_eq!(std("⇧⌘P", Lang::De), "Strg+Umschalt+P");
        assert_eq!(std("⌥⌘N", Lang::De), "Strg+Alt+N");
        assert_eq!(std("⌘⌫", Lang::De), "Strg+Rücktaste");
        assert_eq!(std("⌥⌘⌫", Lang::En), "Ctrl+Alt+Backspace");
        assert_eq!(std("⌥↩", Lang::De), "Alt+Eingabe");
        assert_eq!(std("⌘↑", Lang::En), "Ctrl+↑");
        assert_eq!(std("⌘,", Lang::En), "Ctrl+,");
        assert_eq!(std("⇧⌘.", Lang::Fr), "Ctrl+Maj+.");
        assert_eq!(std("⌘?", Lang::En), "Ctrl+?");
        assert_eq!(std("⌃`", Lang::En), "Ctrl+`");
        // ⌃ and ⌘ are the same key here.
        assert_eq!(std("⌃⌘T", Lang::En), "Ctrl+T");
        assert_eq!(std("F5", Lang::En), "F5");
        assert_eq!(std("⇥", Lang::En), "Tab");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn shortcuts_inside_sentences() {
        assert_eq!(
            std("3 hidden items — press ⇧⌘. to show.", Lang::En),
            "3 hidden items — press Ctrl+Shift+. to show."
        );
        assert_eq!(
            std("Extract Here (⌥⌘E).", Lang::En),
            "Extract Here (Ctrl+Alt+E)."
        );
        assert_eq!(
            std("Hold ⌥ while dragging to copy.", Lang::En),
            "Hold Alt while dragging to copy."
        );
        assert_eq!(std("Copy with ⌥.", Lang::En), "Copy with Alt.");
        assert_eq!(std("⌘/⌃ shortcuts", Lang::En), "Ctrl/Ctrl shortcuts");
        assert_eq!(std("⌥↩ opens them", Lang::De), "Alt+Eingabe opens them");
    }

    #[test]
    fn terms_become_neutral() {
        assert_eq!(
            std("Show Log File in Finder", Lang::En),
            "Show Log File in the file manager"
        );
        assert_eq!(
            std("Finder emptied the Trash", Lang::En),
            "The file manager emptied the Trash"
        );
        assert_eq!(
            std("Protokolldatei im Finder zeigen", Lang::De),
            "Protokolldatei im Dateimanager zeigen"
        );
        assert_eq!(std("auf diesem Mac", Lang::De), "auf diesem Computer");
        assert_eq!(
            std("im Schlüsselbund gesichert", Lang::De),
            "im Passwortspeicher gesichert"
        );
        assert_eq!(std("Macintosh HD", Lang::De), "Dateisystem");
        assert_eq!(std("在访达中打开", Lang::Zh), "在文件管理器中打开");
        assert_eq!(std("en este Mac", Lang::Es), "en este ordenador");
        assert_eq!(
            std("Afficher dans le Finder", Lang::Fr),
            "Afficher dans le gestionnaire de fichiers"
        );
        assert_eq!(
            std("Mostra nel Finder", Lang::It),
            "Mostra nel gestore file"
        );
        assert_eq!(
            std("Показать в Finder", Lang::Ru),
            "Показать в файловом менеджере"
        );
        assert_eq!(std("на этом Mac", Lang::Ru), "на этом компьютере");
        // Sentences about how macOS does it have their own wording.
        assert_eq!(
            std(
                "macOS mounts the share in /Volumes, as Finder does. Manta ejects it again when you disconnect.",
                Lang::En
            ),
            "The system mounts the share in /Volumes, as the file manager does. Manta ejects it again when you disconnect."
        );
        assert_eq!(
            std("Start Docker Desktop, then try again.", Lang::En),
            "Start Docker, then try again."
        );
        assert_eq!(
            std("In Terminal.app öffnen", Lang::De),
            "Im Terminal öffnen"
        );
    }

    #[test]
    fn plain_text_is_not_copied() {
        with_style(SymbolStyle::Standard, || {
            assert!(matches!(text_in("New Folder", Lang::En), Cow::Borrowed(_)));
            let s: &'static str = "New Folder";
            assert!(std::ptr::eq(static_text_in(s, Lang::En), s));
        });
    }

    #[test]
    fn static_texts_are_kept_per_language() {
        with_style(SymbolStyle::Standard, || {
            let s: &'static str = "Finder";
            let en = static_text_in(s, Lang::En);
            assert_eq!(en, "File Manager");
            assert!(std::ptr::eq(en, static_text_in(s, Lang::En)));
            assert_eq!(static_text_in(s, Lang::De), "Dateimanager");
        });
    }

    /// The replacements fit the sentence: capitals, articles, cases.
    #[test]
    fn the_new_words_fit_the_sentence() {
        for (l, mac, neutral) in [
            (
                Lang::En,
                "Opens it once. macOS has no other way.",
                "Opens it once. The system has no other way.",
            ),
            (
                Lang::En,
                "Downloaded: macOS keeps it.",
                "Downloaded: the system keeps it.",
            ),
            (Lang::En, "Finder", "File Manager"),
            (Lang::En, "the Finder icon", "the file manager icon"),
            (Lang::En, "Use Option as Meta key", "Use Alt as Meta key"),
            (
                Lang::En,
                "Only available on macOS.",
                "Only available on macOS.",
            ),
            (
                Lang::De,
                "Geladen: macOS hält es.",
                "Geladen: Das System hält es.",
            ),
            (
                Lang::De,
                "Dateisymbole von macOS",
                "Dateisymbole vom System",
            ),
            (Lang::De, "Das gehört zu macOS", "Das gehört zum System"),
            (
                Lang::De,
                "Die Uhr deines Mac geht falsch",
                "Die Uhr deines Computers geht falsch",
            ),
            (Lang::It, "incluso in macOS", "incluso nel sistema"),
            (Lang::Ru, "Значки файлов macOS", "Значки файлов системы"),
            (Lang::Zh, "使用 macOS 文件图标", "使用系统文件图标"),
            (Lang::Zh, "在这台 Mac 上运行", "在这台电脑上运行"),
        ] {
            with_style(SymbolStyle::Standard, || {
                assert_eq!(text_in(mac, l), neutral);
            });
        }
    }
}
