//! Thumbnails of PDFs, videos and documents where there is no Quick Look
//! (Linux): made by the thumbnailers the desktop has installed, the same
//! programs its file manager runs.
//!
//! - The file's type comes from the shared MIME database's name patterns
//!   (`/usr/share/mime/globs2`: `*.pdf` → `application/pdf`).
//! - A thumbnailer is a `*.thumbnailer` entry in a `thumbnailers` folder of
//!   the XDG data folders: the types it handles and an `Exec` line with
//!   `%i` (file), `%u` (its URL), `%o` (PNG to write) and `%s` (size).
//! - Without an entry for the type two well-known tools stand in:
//!   `pdftoppm` for PDFs and `ffmpegthumbnailer` for videos.
//!
//! The picture is written to a temporary file, read and removed; Manta's
//! own thumbnail cache (the parent module) keeps the result. Runs on the
//! thumbnail worker threads, never on the UI thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A thumbnailer may take this long for one file.
const TIMEOUT: Duration = Duration::from_secs(20);

/// The XDG data folders, the user's first.
fn data_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = dirs::data_dir().into_iter().collect();
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(system.split(':').map(PathBuf::from));
    dirs
}

/// `globs2` lines (`50:application/pdf:*.pdf`) as extension → type; of
/// several types for one extension the one with the highest weight wins.
/// Only plain `*.ext` patterns count.
pub fn parse_globs2(text: &str) -> HashMap<String, String> {
    let mut best: HashMap<String, (u32, String)> = HashMap::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(4, ':');
        let (Some(weight), Some(mime), Some(pattern)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(ext) = pattern.strip_prefix("*.") else {
            continue;
        };
        if ext.is_empty() || ext.contains(['*', '?', '[']) {
            continue;
        }
        let weight: u32 = weight.parse().unwrap_or(50);
        let ext = ext.to_lowercase();
        if best.get(&ext).is_none_or(|(w, _)| weight > *w) {
            best.insert(ext, (weight, mime.to_string()));
        }
    }
    best.into_iter()
        .map(|(ext, (_, mime))| (ext, mime))
        .collect()
}

fn mime_table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        // Later folders first, so the user's entries win.
        for dir in data_dirs().into_iter().rev() {
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/globs2")) {
                table.extend(parse_globs2(&text));
            }
        }
        table
    })
}

/// The type of a file by its name (`None`: unknown extension).
pub fn mime_of(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let table = mime_table();
    // "archive.tar.gz" before "gz".
    let mut rest = name.as_str();
    while let Some((_, ext)) = rest.split_once('.') {
        if let Some(mime) = table.get(ext) {
            return Some(mime.clone());
        }
        rest = ext;
    }
    None
}

/// A thumbnailer entry: its command line and the types it handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnailer {
    pub exec: String,
    pub try_exec: Option<String>,
    pub mime_types: Vec<String>,
}

/// The `[Thumbnailer Entry]` of a `.thumbnailer` file.
pub fn parse_thumbnailer(text: &str) -> Option<Thumbnailer> {
    let mut in_entry = false;
    let (mut exec, mut try_exec, mut mime_types) = (None, None, Vec::new());
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Thumbnailer Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "Exec" => exec = Some(value.trim().to_string()),
            "TryExec" => try_exec = Some(value.trim().to_string()),
            "MimeType" => {
                mime_types = value
                    .split(';')
                    .map(str::trim)
                    .filter(|m| !m.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            _ => {}
        }
    }
    Some(Thumbnailer {
        exec: exec?,
        try_exec,
        mime_types,
    })
}

fn on_path(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).exists();
    }
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path)
            .chain(["/usr/bin".into(), "/usr/local/bin".into(), "/bin".into()])
            .any(|dir| dir.join(program).is_file())
    })
}

/// Type → thumbnailer command line, from the installed entries.
fn thumbnailers() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        for dir in data_dirs().into_iter().rev() {
            let Ok(rd) = std::fs::read_dir(dir.join("thumbnailers")) else {
                continue;
            };
            for e in rd.filter_map(Result::ok) {
                let path = e.path();
                if path.extension().is_none_or(|x| x != "thumbnailer") {
                    continue;
                }
                let Some(t) = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|text| parse_thumbnailer(&text))
                else {
                    continue;
                };
                let program = t
                    .try_exec
                    .clone()
                    .or_else(|| t.exec.split_whitespace().next().map(str::to_string));
                if !program.as_deref().is_some_and(on_path) {
                    continue;
                }
                for mime in t.mime_types {
                    table.insert(mime, t.exec.clone());
                }
            }
        }
        table
    })
}

/// The arguments of an `Exec` line for one file: split at spaces (quotes
/// keep a part together), with `%i`, `%u`, `%o`, `%s` and `%%` filled in.
pub fn exec_args(exec: &str, input: &Path, output: &Path, px: u32) -> Vec<String> {
    let url = format!("file://{}", encode_path(input));
    let mut args: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('"' | '\'', None) => {
                quote = Some(c);
                started = true;
            }
            (c, Some(q)) if c == q => quote = None,
            (c, None) if c.is_whitespace() => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            ('%', _) => {
                let filled = match chars.next() {
                    Some('i') => input.to_string_lossy().into_owned(),
                    Some('u') => url.clone(),
                    Some('o') => output.to_string_lossy().into_owned(),
                    Some('s') => px.to_string(),
                    Some('%') => "%".to_string(),
                    // Unknown codes are dropped, like desktop entries do.
                    Some(_) | None => continue,
                };
                started = true;
                current.push_str(&filled);
            }
            (c, _) => {
                started = true;
                current.push(c);
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

fn encode_path(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt as _;
    let mut out = String::new();
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The command for a file of type `mime`: the desktop's thumbnailer, else
/// a stand-in for PDFs and videos if its tool is installed.
fn command_for(mime: &str) -> Option<String> {
    if let Some(exec) = thumbnailers().get(mime) {
        return Some(exec.clone());
    }
    if mime == "application/pdf" && on_path("pdftoppm") {
        // Writes "<prefix>.png"; the caller passes the output without ".png".
        return Some("pdftoppm -png -singlefile -f 1 -l 1 -scale-to %s %i %o".into());
    }
    if mime.starts_with("video/") && on_path("ffmpegthumbnailer") {
        return Some("ffmpegthumbnailer -i %i -o %o -s %s".into());
    }
    None
}

/// Whether [`thumbnail`] has a way to make a picture of `path` (cheap: the
/// tables are read once).
pub fn can_thumbnail(path: &Path) -> bool {
    mime_of(path).is_some_and(|mime| command_for(&mime).is_some())
}

/// A picture of `path`, at most `px` wide and high, made by the desktop's
/// thumbnailer for its type. Blocking.
pub fn thumbnail(path: &Path, px: u32) -> Result<image::RgbaImage, String> {
    let mime = mime_of(path).ok_or("unknown file type")?;
    let exec = command_for(&mime).ok_or_else(|| format!("no thumbnailer for {mime}"))?;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let out = dir.path().join("thumb.png");
    // pdftoppm adds ".png" itself.
    let stand_in = exec.starts_with("pdftoppm ");
    let target = if stand_in {
        dir.path().join("thumb")
    } else {
        out.clone()
    };
    let args = exec_args(&exec, path, &target, px);
    let (program, rest) = args.split_first().ok_or("empty thumbnailer command")?;
    let mut child = Command::new(program)
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let begun = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if begun.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program}: took too long"));
            }
            None => std::thread::sleep(Duration::from_millis(15)),
        }
    };
    if !out.exists() {
        return Err(format!("{program}: no thumbnail ({status})"));
    }
    let mut img = image::open(&out).map_err(|e| e.to_string())?;
    if img.width() > px || img.height() > px {
        img = img.thumbnail(px, px);
    }
    Ok(img.to_rgba8())
}

/// Whether a thumbnailer for this file's type is installed.
pub(super) fn can_quicklook(name: &str) -> bool {
    can_thumbnail(Path::new(name))
}

/// The desktop's thumbnailers. Icons of apps and file types are a Quick
/// Look service without a counterpart; Manta's own symbols stay.
pub(super) fn quicklook(path: &Path, px: u32, icon: bool) -> Result<image::RgbaImage, String> {
    if icon {
        return Err("system icons are macOS only".into());
    }
    thumbnail(path, px)
}

/// Apps are not looked up by a bundle ID here.
pub(super) fn app_for_bundle_id(_id: &str) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_patterns_give_types() {
        let table = parse_globs2(
            "# comment\n50:application/pdf:*.pdf\n50:video/mp4:*.mp4\n\
             50:text/x-readme:README*\n40:application/x-old:*.doc\n60:application/msword:*.doc\n\
             50:application/x-compressed-tar:*.tar.gz\n50:image/x-weird:*.[ab]c\n",
        );
        assert_eq!(
            table.get("pdf").map(String::as_str),
            Some("application/pdf")
        );
        assert_eq!(
            table.get("doc").map(String::as_str),
            Some("application/msword")
        );
        assert_eq!(
            table.get("tar.gz").map(String::as_str),
            Some("application/x-compressed-tar")
        );
        assert_eq!(table.len(), 4);
    }

    #[test]
    fn thumbnailer_entries() {
        let t = parse_thumbnailer(
            "[Thumbnailer Entry]\nTryExec=ffmpegthumbnailer\n\
             Exec=ffmpegthumbnailer -i %i -o %o -s %s -f\nMimeType=video/mp4;video/x-matroska;\n",
        )
        .unwrap();
        assert_eq!(t.try_exec.as_deref(), Some("ffmpegthumbnailer"));
        assert_eq!(t.mime_types, ["video/mp4", "video/x-matroska"]);
        assert_eq!(parse_thumbnailer("[Other]\nExec=x\n"), None);
    }

    #[test]
    fn exec_lines_are_filled_in() {
        let (input, output) = (Path::new("/home/a b/Film ä.mp4"), Path::new("/tmp/t.png"));
        assert_eq!(
            exec_args("ffmpegthumbnailer -i %i -o %o -s %s -f", input, output, 256),
            [
                "ffmpegthumbnailer",
                "-i",
                "/home/a b/Film ä.mp4",
                "-o",
                "/tmp/t.png",
                "-s",
                "256",
                "-f"
            ]
        );
        assert_eq!(
            exec_args("evince-thumbnailer -s %s %u %o", input, output, 128),
            [
                "evince-thumbnailer",
                "-s",
                "128",
                "file:///home/a%20b/Film%20%C3%A4.mp4",
                "/tmp/t.png"
            ]
        );
        assert_eq!(
            exec_args(
                "sh -c 'make thumb' --size=%sx%s 100%% %x",
                input,
                output,
                64
            ),
            ["sh", "-c", "make thumb", "--size=64x64", "100%"]
        );
    }

    /// A minimal one-page PDF (a grey box on a 200 × 100 page).
    fn tiny_pdf() -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_string(),
            "<< /Length 28 >>\nstream\n0.5 g 20 20 160 60 re f\nendstream".to_string(),
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (n, body) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.push_str(&format!("{} 0 obj\n{body}\nendobj\n", n + 1));
        }
        let xref = pdf.len();
        pdf.push_str(&format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        ));
        for o in offsets {
            pdf.push_str(&format!("{o:010} 00000 n \n"));
        }
        pdf.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        ));
        pdf.into_bytes()
    }

    /// The real tools, where they are installed (the Linux build
    /// container has them): a PDF page and a video frame become pictures
    /// of the size asked for. Skips without the tools.
    #[test]
    fn real_thumbnailers_draw_pdfs_and_videos() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("Seite ä.pdf");
        std::fs::write(&pdf, tiny_pdf()).unwrap();
        if can_thumbnail(&pdf) {
            let img = thumbnail(&pdf, 256).expect("PDF thumbnail");
            assert!(
                img.width() == 256 && img.height() == 128,
                "{}x{}",
                img.width(),
                img.height()
            );
            // The page is white with a grey box in the middle.
            assert_eq!(img.get_pixel(5, 5).0[..3], [255, 255, 255]);
            let mid = img.get_pixel(128, 64).0;
            assert!(mid[0] < 200 && mid[0] > 60, "{mid:?}");
        } else {
            eprintln!("skipping: no PDF thumbnailer (pdftoppm) installed");
        }

        let video = dir.path().join("film.mp4");
        let made = on_path("ffmpeg")
            && Command::new("ffmpeg")
                .args(["-loglevel", "quiet", "-f", "lavfi", "-i"])
                .arg("testsrc=duration=2:size=320x240:rate=5")
                .arg(&video)
                .stdin(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
        if made && can_thumbnail(&video) {
            let img = thumbnail(&video, 128).expect("video thumbnail");
            assert!(img.width() <= 128 && img.height() <= 128 && img.width() >= 100);
            // A frame of the test pattern, not one flat colour.
            let (a, b) = (img.get_pixel(10, 48).0, img.get_pixel(110, 48).0);
            assert_ne!(a, b);
        } else {
            eprintln!("skipping: no ffmpeg or no video thumbnailer installed");
        }

        // No thumbnailer for this, and none is tried.
        let other = dir.path().join("daten.xyz123");
        std::fs::write(&other, b"x").unwrap();
        assert!(!can_thumbnail(&other));
        assert!(thumbnail(&other, 64).is_err());
    }
}
