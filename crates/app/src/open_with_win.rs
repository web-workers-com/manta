//! "Open With" on Windows: the programs the shell offers for a file (what
//! Explorer's own "Open with" menu lists), and starting one of them.
//!
//! A program is named by what the shell calls it: the path of its `.exe`
//! for a desktop program, an app id for an app from the Store. Such an
//! app has no program file that could be started with the file as its
//! argument; the shell's handler starts both kinds ([`open_with`]).

use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, IAssocHandler, SHAssocEnumHandlers, ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME,
    ASSOC_FILTER_RECOMMENDED,
};

use crate::info::App;

/// `.png` for `C:\a\b.png` (the shell looks programs up by extension).
fn extension(path: &Path) -> Option<Vec<u16>> {
    let ext = path.extension()?;
    let mut wide: Vec<u16> = vec![u16::from(b'.')];
    wide.extend(ext.encode_wide());
    wide.push(0);
    Some(wide)
}

/// A string the shell allocated, freed after copying.
fn take(text: windows::core::Result<PWSTR>) -> Option<String> {
    let text = text.ok()?;
    if text.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string from the shell, freed once.
    unsafe {
        let s = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        s
    }
}

/// The shell's handlers for files like `path`.
fn handlers(path: &Path) -> Vec<IAssocHandler> {
    let Some(ext) = extension(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // SAFETY: COM calls with valid arguments.
    unsafe {
        // Once per thread; a second call just says "already done".
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(list) = SHAssocEnumHandlers(PCWSTR(ext.as_ptr()), ASSOC_FILTER_RECOMMENDED) else {
            return out;
        };
        loop {
            let mut one: [Option<IAssocHandler>; 1] = [None];
            let mut got = 0u32;
            if list.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            if let Some(h) = one[0].take() {
                out.push(h);
            }
        }
    }
    out
}

fn app_of(handler: &IAssocHandler) -> Option<App> {
    // SAFETY: COM calls; the strings are freed in `take`.
    let (id, name) = unsafe { (take(handler.GetName())?, take(handler.GetUIName())) };
    let path = PathBuf::from(&id);
    Some(match name.filter(|n| !n.trim().is_empty()) {
        Some(name) => App { name, path },
        None => App::at(path),
    })
}

/// Every program the shell offers for `path`, by name.
pub fn apps(path: &Path) -> Vec<App> {
    let mut out: Vec<App> = handlers(path).iter().filter_map(app_of).collect();
    out.sort_by(|a, b| crate::util::natural_cmp(&a.name, &b.name));
    out.dedup_by(|a, b| a.path == b.path);
    out
}

/// The program that opens `path` on a double click.
pub fn default_app(path: &Path) -> Option<App> {
    let ext = extension(path)?;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    // SAFETY: the buffer is as long as said.
    let ok = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_FRIENDLYAPPNAME,
            PCWSTR(ext.as_ptr()),
            PCWSTR::null(),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    }
    .is_ok();
    if !ok {
        return None;
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    let name = String::from_utf16_lossy(&buf[..end]);
    // The one of the offered programs with that name (so that it can be
    // started the same way).
    apps(path).into_iter().find(|a| a.name == name)
}

/// Open `files` with the program the shell calls `app` (see the module
/// text). `false` when the shell doesn't offer it for these files.
pub fn open_with(app: &Path, files: &[PathBuf]) -> bool {
    let Some(first) = files.first() else {
        return false;
    };
    let handler = handlers(first).into_iter().find(|h| {
        // SAFETY: a COM call; the string is freed in `take`.
        unsafe { take(h.GetName()) }.is_some_and(|id| Path::new(&id) == app)
    });
    let Some(handler) = handler else {
        return false;
    };
    let Ok(data) = crate::native_drag::files_data_object(files) else {
        return false;
    };
    // SAFETY: handler and data object live until the call returns.
    unsafe { handler.Invoke(&data) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real shell: a text file has programs (Notepad comes with
    /// every Windows), named and without doubles, and a default among
    /// them. Nothing is started.
    #[test]
    fn the_shell_lists_programs_for_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("notes.txt");
        std::fs::write(&file, "x").unwrap();
        let list = apps(&file);
        assert!(!list.is_empty(), "programs for .txt");
        assert!(list.iter().all(|a| !a.name.is_empty()));
        let mut ids: Vec<&PathBuf> = list.iter().map(|a| &a.path).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), list.len(), "{list:?}");
        if let Some(default) = default_app(&file) {
            assert!(list.contains(&default), "{default:?} in {list:?}");
        }
        // No extension, no programs; an unknown program isn't started.
        assert!(apps(&tmp.path().join("README")).is_empty());
        assert!(!open_with(Path::new(r"C:\no\such\program.exe"), &[file]));
        assert!(!open_with(Path::new("x"), &[]));
    }
}
