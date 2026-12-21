//! Drag OUT on Windows: an internal drag that leaves the window goes on
//! as an OLE drag, the one Explorer starts itself, so files can be dropped
//! into Explorer, onto the desktop, into a mail window.
//!
//! - The shell makes the data object for the files (the same one Explorer
//!   drags: the file list and the shell's own formats) and runs the drag
//!   with its drag image (`SHDoDragDrop`).
//! - An OLE drag is a loop of its own that lasts until the button is
//!   released. It must not run inside a frame: a timer of the UI thread
//!   starts it from the window toolkit's message loop, between two frames.
//! - Copy and Move are offered, and the target chooses as for a drag from
//!   Explorer (Move on the same drive, Copy to another one, Ctrl and Shift
//!   change it). Manta never deletes anything because of a drop: when the
//!   target moved the files, their folder is read again.
//!
//! Only local files and folders are dragged; an item on a server would
//! have to be downloaded before anyone knows where it is dropped.

use std::os::windows::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, ILCreateFromPathW, ILFree, IShellItemArray, SHCreateShellItemArrayFromIDLists,
    SHDoDragDrop,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::{emit, set_active, DragEvent, DragItem, DropOp};

/// The files of the drag that the timer starts.
static PENDING: Mutex<Option<Vec<PathBuf>>> = Mutex::new(None);

/// The local paths of `items`; `None` when one of them isn't local.
fn local_paths(items: &[DragItem]) -> Option<Vec<PathBuf>> {
    items
        .iter()
        .map(|i| match i {
            DragItem::Local(p) => Some(p.clone()),
            DragItem::Remote(_) => None,
        })
        .collect()
}

/// Start the drag on the next turn of the message loop. Called on the UI
/// thread.
pub fn begin(items: Vec<DragItem>) -> bool {
    let Some(paths) = local_paths(&items).filter(|p| !p.is_empty()) else {
        log::info!("native drag: only local items can be dragged to other programs here");
        return false;
    };
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(paths);
    set_active(true);
    // SAFETY: a timer of this thread without a window; `run` stops it.
    if unsafe { SetTimer(None, 0, 0, Some(run)) } == 0 {
        PENDING.lock().unwrap_or_else(|e| e.into_inner()).take();
        set_active(false);
        return false;
    }
    true
}

/// The timer: called once from the message loop of the UI thread.
unsafe extern "system" fn run(_window: HWND, _message: u32, timer: usize, _time: u32) {
    // SAFETY: the timer that called us.
    let _ = unsafe { KillTimer(None, timer) };
    let Some(paths) = PENDING.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    let result = drag(&paths);
    set_active(false);
    match result {
        Ok(op) => emit(DragEvent::Ended { op, local: paths }),
        Err(e) => emit(DragEvent::Failed(e)),
    }
}

/// Run the drag until the button is released; what the target did.
fn drag(paths: &[PathBuf]) -> Result<DropOp, String> {
    // The button was released in the meantime: nothing is dragged (an OLE
    // drag without a held button would drop at once, wherever the pointer
    // is).
    // SAFETY: reads the mouse state.
    if unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } >= 0 {
        return Ok(DropOp::None);
    }
    let data = data_object(paths)?;
    emit(DragEvent::Started {
        items: paths.len(),
        promises: 0,
    });
    // SAFETY: the data object lives until the call returns; the shell
    // supplies the drop source and the drag image.
    let effect = unsafe { SHDoDragDrop(None, &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE) }
        .map_err(|e| e.message())?;
    Ok(drop_op(
        effect,
        paths.iter().any(|p| p.symlink_metadata().is_err()),
    ))
}

/// What the target reports. Explorer moves the files itself and then
/// reports "nothing" (an optimised move): files that are gone were moved.
fn drop_op(effect: DROPEFFECT, some_gone: bool) -> DropOp {
    if effect.contains(DROPEFFECT_MOVE) || some_gone {
        DropOp::Move
    } else if effect.contains(DROPEFFECT_COPY) {
        DropOp::Copy
    } else if effect != DROPEFFECT_NONE {
        DropOp::Link
    } else {
        DropOp::None
    }
}

/// The shell's data object for `paths`, as Explorer puts it into a drag.
pub fn data_object(paths: &[PathBuf]) -> Result<IDataObject, String> {
    // SAFETY: every id list made here is freed again; the array holds its
    // own copies.
    unsafe {
        let mut ids: Vec<*mut ITEMIDLIST> = Vec::new();
        let mut missing = None;
        for p in paths {
            let text = p.to_string_lossy().replace('/', "\\");
            let wide: Vec<u16> = std::ffi::OsStr::new(&text)
                .encode_wide()
                .chain(Some(0))
                .collect();
            let id = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
            if id.is_null() {
                missing = Some(text);
                break;
            }
            ids.push(id);
        }
        let array: Result<IShellItemArray, String> = match missing {
            Some(path) => Err(format!("the shell doesn't find {path}")),
            None => {
                let list: Vec<*const ITEMIDLIST> = ids.iter().map(|id| id.cast_const()).collect();
                SHCreateShellItemArrayFromIDLists(&list).map_err(|e| e.message())
            }
        };
        for id in ids {
            ILFree(Some(id));
        }
        array?
            .BindToHandler::<_, IDataObject>(None, &BHID_DataObject)
            .map_err(|e| e.message())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{
        CoInitializeEx, COINIT_APARTMENTTHREADED, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::ReleaseStgMedium;

    #[test]
    fn what_the_target_did() {
        assert_eq!(drop_op(DROPEFFECT_NONE, false), DropOp::None);
        assert_eq!(drop_op(DROPEFFECT_COPY, false), DropOp::Copy);
        assert_eq!(drop_op(DROPEFFECT_MOVE, false), DropOp::Move);
        assert_eq!(drop_op(DROPEFFECT_NONE, true), DropOp::Move, "Explorer");
        let remote = DragItem::Remote(super::super::RemoteItem {
            backend: "x".into(),
            name: "a".into(),
            size: None,
            is_dir: false,
            fetch: std::sync::Arc::new(|_| Ok(())),
        });
        assert!(local_paths(&[DragItem::Local("C:/a".into()), remote]).is_none());
    }

    /// The real shell: the data object carries the files as a file list,
    /// which is what Explorer and other programs read on a drop.
    #[test]
    fn the_shell_makes_the_data_object() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        let a = root.join("a b.txt");
        let dir = root.join("Ordner 'ü'");
        std::fs::write(&a, b"x").unwrap();
        std::fs::create_dir(&dir).unwrap();
        // SAFETY: COM on this thread; the medium is released after reading.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let data = data_object(&[a.clone(), dir.clone()]).expect("a data object");
            let format = FORMATETC {
                cfFormat: 15, // CF_HDROP
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let mut medium = data.GetData(&format).expect("a file list");
            let mem = medium.u.hGlobal;
            let bytes =
                std::slice::from_raw_parts(GlobalLock(mem).cast::<u8>(), GlobalSize(mem)).to_vec();
            let _ = GlobalUnlock(mem);
            ReleaseStgMedium(&mut medium);
            assert_eq!(
                crate::file_clipboard::windows::paths_from_drop(&bytes),
                vec![a, dir]
            );
        }
        assert!(data_object(&[root.join("missing.txt")]).is_err());
    }
}
