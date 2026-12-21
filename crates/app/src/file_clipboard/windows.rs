//! Files on the Windows clipboard, in Explorer's formats: the list of
//! files (`CF_HDROP`), whether they were cut ("Preferred DropEffect"), and
//! the paths as text. What Manta copies or cuts can be pasted in Explorer
//! and the other way round.

// Tests use an in-memory clipboard, never the user's: the parts that
// touch the real one are unused there.
#![cfg_attr(test, allow(dead_code))]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_INSERT, VK_MENU, VK_SHIFT,
};

const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
/// The size of the `DROPFILES` header in front of the names.
const HEADER: usize = 20;
const DROPEFFECT_COPY: u32 = 1;
const DROPEFFECT_MOVE: u32 = 2;

/// A `CF_HDROP` block: the header, then every path as UTF-16 with a NUL
/// behind it, and one more NUL at the end.
pub fn drop_files_bytes(paths: &[PathBuf]) -> Vec<u8> {
    let mut out = vec![0u8; HEADER];
    out[0..4].copy_from_slice(&(HEADER as u32).to_le_bytes());
    out[16..20].copy_from_slice(&1u32.to_le_bytes()); // wide characters
    for p in paths {
        let text = p.to_string_lossy().replace('/', "\\");
        for unit in text.encode_utf16().chain(Some(0)) {
            out.extend_from_slice(&unit.to_le_bytes());
        }
    }
    out.extend_from_slice(&[0, 0]);
    out
}

/// The absolute paths in a `CF_HDROP` block (wide or ANSI names).
pub fn paths_from_drop(bytes: &[u8]) -> Vec<PathBuf> {
    let u32_at = |i: usize| {
        bytes
            .get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (Some(start), Some(wide)) = (u32_at(0), u32_at(16)) else {
        return Vec::new();
    };
    let Some(names) = bytes.get(start as usize..) else {
        return Vec::new();
    };
    let texts: Vec<String> = if wide != 0 {
        let units: Vec<u16> = names
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        units
            .split(|u| *u == 0)
            .take_while(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    } else {
        names
            .split(|b| *b == 0)
            .take_while(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect()
    };
    texts
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect()
}

/// The clipboard, open; closed again when dropped. Another program may
/// have it open for a moment: a few tries.
struct Open;

impl Open {
    fn new() -> Option<Open> {
        for _ in 0..10 {
            // SAFETY: no window owns the clipboard while we have it open.
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Some(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    }

    /// Hand `bytes` to the clipboard as `format`.
    fn set(&self, format: u32, bytes: &[u8]) -> bool {
        // SAFETY: the block is as large as `bytes`; the clipboard owns it
        // once it took it, otherwise it is freed here.
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if mem.is_null() {
                return false;
            }
            let to = GlobalLock(mem);
            if to.is_null() {
                GlobalFree(mem);
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast::<u8>(), bytes.len());
            GlobalUnlock(mem);
            if SetClipboardData(format, mem as HANDLE).is_null() {
                GlobalFree(mem);
                return false;
            }
            true
        }
    }

    /// A copy of the clipboard's data in `format`.
    fn get(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: the block belongs to the clipboard, which stays open
        // while it is read; at most its size is read.
        unsafe {
            let mem = GetClipboardData(format);
            if mem.is_null() {
                return None;
            }
            let from = GlobalLock(mem);
            if from.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(from.cast::<u8>(), GlobalSize(mem)).to_vec();
            GlobalUnlock(mem);
            Some(bytes)
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened in `new`.
        unsafe {
            CloseClipboard();
        }
    }
}

/// The format Explorer uses to say "copied" or "cut".
fn drop_effect_format() -> u32 {
    let name: Vec<u16> = "Preferred DropEffect"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: a NUL-terminated name.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

/// Put `paths` on the clipboard (replacing what was there), as copied or
/// as cut; the clipboard's change count afterwards.
pub fn write(paths: &[PathBuf], cut: bool) -> isize {
    if let Some(board) = Open::new() {
        // SAFETY: the clipboard is open.
        unsafe {
            EmptyClipboard();
        }
        board.set(CF_HDROP, &drop_files_bytes(paths));
        let effect = if cut {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        };
        board.set(drop_effect_format(), &effect.to_le_bytes());
        // The paths as text too: text fields can paste them.
        let text: Vec<String> = paths
            .iter()
            .map(|p| p.to_string_lossy().replace('/', "\\"))
            .collect();
        let text: Vec<u8> = text
            .join("\r\n")
            .encode_utf16()
            .chain(Some(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        board.set(CF_UNICODETEXT, &text);
    } else {
        log::warn!("the clipboard is in use by another program");
    }
    change_count()
}

/// The files on the clipboard (copied in Explorer or Manta).
pub fn read() -> Vec<PathBuf> {
    if !has(CF_HDROP) {
        return Vec::new();
    }
    Open::new()
        .and_then(|board| board.get(CF_HDROP))
        .map(|bytes| paths_from_drop(&bytes))
        .unwrap_or_default()
}

/// The files on the clipboard were cut (in Explorer): pasting moves them.
pub fn is_cut() -> bool {
    let format = drop_effect_format();
    if !has(CF_HDROP) || !has(format) {
        return false;
    }
    Open::new()
        .and_then(|board| board.get(format))
        .and_then(|b| {
            Some(u32::from_le_bytes([
                *b.first()?,
                *b.get(1)?,
                *b.get(2)?,
                *b.get(3)?,
            ]))
        })
        .is_some_and(|effect| effect & DROPEFFECT_MOVE != 0)
}

/// Changes with every copy, in any program.
pub fn change_count() -> isize {
    // SAFETY: no arguments.
    unsafe { GetClipboardSequenceNumber() as isize }
}

fn has(format: u32) -> bool {
    // SAFETY: no pointers.
    unsafe { IsClipboardFormatAvailable(format) != 0 }
}

/// Ctrl+V (or Shift+Insert) was just pressed while the clipboard holds
/// files without text. Explorer copies files that way, and the window
/// toolkit only reports a paste when there is text: this is how such a
/// paste reaches Manta. Asked once per frame while Manta has the focus.
pub fn paste_pressed_without_text() -> bool {
    static WAS_DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: reads the keyboard state.
    let down = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    let (ctrl, shift, alt) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
    let now = (ctrl && !shift && !alt && down(u16::from(b'V')))
        || (shift && !ctrl && !alt && down(VK_INSERT));
    let pressed = now && !WAS_DOWN.swap(now, Ordering::Relaxed);
    pressed && has(CF_HDROP) && !has(CF_UNICODETEXT)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The real clipboard is the user's: these check the format only.
    #[test]
    fn a_file_list_as_explorer_writes_it() {
        let paths = vec![
            PathBuf::from(r"C:\Users\me\a b.txt"),
            PathBuf::from("D:/Fotos/Übung 'x'.jpg"),
        ];
        let bytes = drop_files_bytes(&paths);
        assert_eq!(&bytes[..4], &[20, 0, 0, 0], "the names follow the header");
        assert_eq!(&bytes[16..20], &[1, 0, 0, 0], "wide characters");
        assert_eq!(&bytes[bytes.len() - 4..], &[0, 0, 0, 0], "two NULs end it");
        assert_eq!(
            paths_from_drop(&bytes),
            vec![
                PathBuf::from(r"C:\Users\me\a b.txt"),
                PathBuf::from(r"D:\Fotos\Übung 'x'.jpg")
            ]
        );
    }

    #[test]
    fn other_blocks() {
        // ANSI names, as old programs write them; a relative name is left out.
        let mut ansi = vec![0u8; 20];
        ansi[0] = 20;
        ansi.extend_from_slice(b"C:\\a.txt\0b.txt\0\0");
        assert_eq!(paths_from_drop(&ansi), vec![PathBuf::from(r"C:\a.txt")]);
        assert!(paths_from_drop(&[]).is_empty());
        assert!(paths_from_drop(&[200, 0, 0, 0]).is_empty());
        assert!(paths_from_drop(&drop_files_bytes(&[])).is_empty());
    }
}
