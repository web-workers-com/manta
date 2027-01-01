# Linux and Windows: state of the work

Status: **first release with Linux and Windows: 0.5.1**. 0.5.0 (2026-12-20) was never
published: its macOS build failed. Both are first versions; what is missing and what was not
tested before the release is listed below.

Manta is released for macOS. Linux and Windows are to be supported officially, each with its own
release, its own update feed and the same features as the Mac edition. Where a system has no
counterpart for something (iCloud, for example), Manta says so instead of leaving it out
silently.

The Linux version builds on the port offered in
[issue 13](https://github.com/web-workers-com/manta/issues/13) (19 commits on 0.4.16). Its own
log of decisions and tests is [linux-port.md](linux-port.md) (German, to be translated).

## Rules for platform code

- macOS code is behind `cfg(target_os = "macos")`, Linux code behind
  `cfg(target_os = "linux")` (or `not(any(macos, windows))` where any other Unix may take it),
  Windows code behind `cfg(windows)`. Windows is never sent into a Linux path by a plain
  `not(target_os = "macos")`.
- Paths in panes are `VfsPath`: always `/`-separated, `/C:/Users/me` for `C:\Users\me`
  (`VfsPath::from_local`, `to_local`). Plugins get and give pane-style paths and convert for
  disk access. Tests use pane-style paths too.
- Programs started in the background go through `manta_core::process::NoWindow`, so that no
  console window flashes on Windows.
- Where one piece of work differs on every system, each system gets a module with the same
  functions and the shared code calls them without a `cfg` of its own. The model is
  `crates/updater/src/platform.rs` with `platform/macos.rs`, `linux.rs`, `windows.rs` and
  `other.rs`: `updater.rs` knows no system.
  In the app a feature is a module and its systems are files below it, always with these
  names: `trash.rs` with `trash/macos.rs`, `trash/linux.rs`, `trash/windows.rs`; the same for
  `thumbs`, `open_with`, `file_clipboard` and `crash` (there `crash/unix.rs` holds what macOS
  and Linux share). The file-system crate does the same for `volumes`, `smb` and `password_store`. No `_win` or `_xdg` in a file name, and no module that compiles on a system
  it isn't for.

## What each system uses

| Area | macOS | Linux | Windows |
|---|---|---|---|
| Saved passwords, tokens | Keychain | Secret Service | Credential Manager (`crates/vfs/src/password_store/windows.rs`) |
| Trash, Put Back, Empty | Finder's trash | freedesktop trash | Recycle Bin (`crates/core/src/recycle_bin.rs`) |
| Thumbnails, file icons | Quick Look, NSWorkspace | the desktop's thumbnailers | the shell (`crates/app/src/thumbs/windows.rs`) |
| Open With, default program | NSWorkspace | desktop entries (`gio`) | the shell's handlers (`open_with/windows.rs`) |
| File clipboard | pasteboard | text (`text/uri-list`) only | `CF_HDROP`, shared with Explorer (`file_clipboard/windows.rs`) |
| Drag to other programs | AppKit | X11 | OLE drag (`native_drag/win.rs`) |
| Search on this computer | Spotlight | `locate`, else a walk of the home folder | Windows Search index, else the walk |
| Tags | extended attribute | the same attribute in `user.` | the same value in an NTFS stream |
| Volumes, eject | the system's volumes | the mounted file systems | drive letters (`crates/vfs/src/volumes/windows.rs`) |
| Cloud folders | iCloud and the clients' folders | sync folders of the clients | sync folders of the clients (`crates/vfs/src/cloud_local.rs`) |
| Plugin sandbox | `sandbox-exec` | bubblewrap | low integrity + job object (`crates/plugin/src/sandbox/win.rs`) |
| Open as Administrator (`crates/vfs/src/admin/`) | `osascript` "with administrator privileges", a Unix socket only root may answer on | polkit (`pkexec`), standard input and output | User Account Control (`ShellExecuteExW` with `runas`), a named pipe for this user and administrators |
| System Load plugin | Mach | `/proc` | `NtQuerySystemInformation` (`plugin-sysstats/src/windows.rs`) |
| Terminal | login shell | login shell | PowerShell |
| Crash reports | signals, `LC_UUID`, `atos` | signals, build ID, `addr2line` | unhandled exceptions, offsets for the PDB |
| Report Issue, Suggest Idea | yes | yes | yes |
| Updates | DMG, own feed | AppImage, feed `updates/linux` | installer, feed `updates/windows` |
| Package | DMG | AppImage; deb and rpm from own repositories ([packages.md](packages.md)) | Inno Setup installer for the current user |

On Windows the C runtime is linked into the program (`crt-static` in `.cargo/config.toml`):
`VCRUNTIME140.dll` is not part of Windows, and up to 0.5.6 Manta didn't start without it. The
machines that build and test have it, so `scripts/windows-installer.ps1` looks into the finished
program and stops if it asks for the runtime.

## Texts

The symbol style only changes names (Finder → file manager, ⌘ → Ctrl). What really happens
differently on a system is not a question of style: such a sentence has a key of its own per system
(`connect.smb.note`, `.linux`, `.windows`; `….plain` for the version without a Mac tool) and the
code picks it with `cfg!`.

## Still missing

Windows:

- Quick Look: Manta's own preview only (no paging in PDFs, no video).
- SMB shares by UNC path.
- Folder Sizes: allocated size and hard links.
- Eject for external fixed disks.
- Terminal: echo and parking with PowerShell.
- The plugin sandbox can't restrict reading or the network. Windows PowerShell doesn't start at
  low integrity or with a limit of one process: such a plugin needs `write_files` and
  `run_programs`. Open: whether plugins without these permissions should not start at all.
- Code signing of the installer.

Linux:

- A real file clipboard both ways (today file paths travel as text).
- Quick Look: PDFs and video.
- A crash report after a fault in a thread other than the main one has no backtrace (the
  signal stack there is too small to walk the stack on).

Both:

- Drag of server files out of the window.
- Image Tools is built around `sips` and `mdls`: it needs another engine.
- GPU load in the System Load plugin.
- The search for a tag on this computer walks the home folder (no index knows the tags).
- `scripts/third-party-licenses.py` for the Linux and Windows dependencies.
- `linux-port.md` in English.

## Tested, and not

Tests run on Linux (WSL, no GPU: the 15 tests in `app::ux_tests` that render need one and fail
there) and on Windows 11. The real Recycle Bin, Credential Manager, shell, Windows Search index
and a crashing child process are part of the Windows tests.

The update through the Windows installer was done by hand: from 0.5.2 to 0.5.4, started from the
notice in the app (2026-12-22).

"Open as Administrator" (0.5.8): the helper runs as a process of its own in the tests of Linux
and Windows, over each system's channel but with the rights of the test. The real question of
User Account Control was answered by hand on Windows (2026-12-31, a debug build). On Linux only
the refusal of `pkexec` without a polkit agent was seen (WSL). On macOS nothing ran: the code
compiles and passes clippy there, the password dialog and the socket were never tried.

Not tested yet: the clipboard and drag and drop together with Explorer by hand, a release build
for flashing console windows, the website in a browser. One UI test failed once in a full
Windows run and passed alone (`live_refresh_ux_tests::no_reload_while_a_name_is_typed`): timing
under load, cause not looked into.
