//! Drag OUT on X11: an internal drag that leaves the window goes on as an
//! XDND drag (the protocol GTK and Qt programs speak, version 5), so files
//! can be dropped into the file manager, the desktop, a mail window.
//!
//! winit has no drag source, so this is the source side of XDND on a
//! connection of its own, on a thread of its own:
//!
//! - An invisible window of ours owns the `XdndSelection` and is the
//!   source the targets talk to.
//! - The mouse button is still held from the drag inside Manta, so the X
//!   server keeps sending the pointer to Manta's window. We don't need
//!   those events: every few milliseconds `QueryPointer` says where the
//!   pointer is, which window is under it and whether the button is still
//!   down.
//! - The first window under the pointer that has the `XdndAware` property
//!   is the target: it gets `XdndEnter`, then `XdndPosition` as the
//!   pointer moves, and `XdndLeave` when the pointer goes elsewhere. It
//!   answers with `XdndStatus` (will it take the drop?).
//! - When the button is released over a target that accepted, it gets
//!   `XdndDrop`, asks for the data (`SelectionRequest`: the files as
//!   `text/uri-list`) and reports `XdndFinished`.
//!
//! Only local files and folders are dragged: XDND has no file promises
//! like AppKit, an item on a server would have to be downloaded before
//! anyone knows where it is dropped. Copy is offered, Move while Shift is
//! held (the file managers' convention); Manta never deletes anything
//! because of a drop, a Move only means its folder is read again.
//!
//! Wayland sessions have no XDND for native windows: there the drag stays
//! inside Manta.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, KeyButMask,
    PropMode, SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::{emit, set_active, DragEvent, DragItem, DropOp};

/// The XDND version we speak.
const VERSION: u32 = 5;
/// How often the pointer is looked at.
const TICK: Duration = Duration::from_millis(12);
/// A target has this long to fetch the data and say it is finished.
const FINISH_TIMEOUT: Duration = Duration::from_secs(8);
/// A drag that lasts longer than this is given up (a stuck button).
const MAX_DRAG: Duration = Duration::from_secs(600);

/// The paths as `text/uri-list`: one `file://` URL per line, CR LF.
pub fn uri_list(paths: &[PathBuf]) -> String {
    use std::os::unix::ffi::OsStrExt as _;
    let mut out = String::new();
    for p in paths {
        out.push_str("file://");
        for &b in p.as_os_str().as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out.push_str("\r\n");
    }
    out
}

/// The paths one per line (for targets that only take plain text).
pub fn plain_list(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The local paths of a drag, or `None` when an item isn't local (see the
/// module docs).
pub fn local_paths(items: &[DragItem]) -> Option<Vec<PathBuf>> {
    items
        .iter()
        .map(|i| match i {
            DragItem::Local(p) => Some(p.clone()),
            DragItem::Remote(_) => None,
        })
        .collect()
}

/// Start an XDND drag of `items` on a thread of its own. `false`: not an
/// X11 session, not only local items, or the X server can't be reached.
pub fn begin(items: Vec<DragItem>) -> bool {
    let Some(paths) = local_paths(&items).filter(|p| !p.is_empty()) else {
        log::info!("native drag: only local items can be dragged to other programs here");
        return false;
    };
    if std::env::var_os("DISPLAY").is_none() || winit_is_on_wayland() {
        return false;
    }
    let Ok((conn, screen)) = x11rb::connect(None) else {
        return false;
    };
    set_active(true);
    let spawned = std::thread::Builder::new()
        .name("manta-xdnd".into())
        .spawn(move || {
            let result = Session::new(conn, screen, &paths).and_then(|mut s| s.run());
            set_active(false);
            match result {
                Ok(op) => emit(DragEvent::Ended { op, local: paths }),
                Err(e) => emit(DragEvent::Failed(e)),
            }
        });
    if spawned.is_err() {
        set_active(false);
        return false;
    }
    true
}

/// Manta's own window is a Wayland one (winit prefers Wayland when the
/// session offers it); XDND would talk past it.
fn winit_is_on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        && std::env::var("WINIT_UNIX_BACKEND").map_or(true, |b| b != "x11")
}

fn err(e: impl std::fmt::Display) -> String {
    format!("X11: {e}")
}

struct Atoms {
    aware: Atom,
    selection: Atom,
    enter: Atom,
    position: Atom,
    status: Atom,
    leave: Atom,
    drop: Atom,
    finished: Atom,
    action_copy: Atom,
    action_move: Atom,
    type_list: Atom,
    uri_list: Atom,
    text_plain: Atom,
    utf8: Atom,
    targets: Atom,
    stamp: Atom,
}

impl Atoms {
    fn intern(conn: &RustConnection) -> Result<Atoms, String> {
        let get = |name: &str| -> Result<Atom, String> {
            Ok(conn
                .intern_atom(false, name.as_bytes())
                .map_err(err)?
                .reply()
                .map_err(err)?
                .atom)
        };
        Ok(Atoms {
            aware: get("XdndAware")?,
            selection: get("XdndSelection")?,
            enter: get("XdndEnter")?,
            position: get("XdndPosition")?,
            status: get("XdndStatus")?,
            leave: get("XdndLeave")?,
            drop: get("XdndDrop")?,
            finished: get("XdndFinished")?,
            action_copy: get("XdndActionCopy")?,
            action_move: get("XdndActionMove")?,
            type_list: get("XdndTypeList")?,
            uri_list: get("text/uri-list")?,
            text_plain: get("text/plain")?,
            utf8: get("UTF8_STRING")?,
            targets: get("TARGETS")?,
            stamp: get("MANTA_XDND_STAMP")?,
        })
    }
}

/// The target under the pointer and what it said so far.
struct Target {
    window: Window,
    version: u32,
    /// Its last `XdndStatus` accepts the drop.
    accepts: bool,
}

/// The pointer: root position, buttons and keys held, and the window under
/// it that takes drops (with its XDND version).
type Pointer = (i16, i16, KeyButMask, Option<(Window, u32)>);

struct Session {
    conn: RustConnection,
    root: Window,
    source: Window,
    atoms: Atoms,
    uris: String,
    plain: String,
    target: Option<Target>,
    /// The action of the target's last status (what it will do).
    action: Atom,
}

impl Session {
    fn new(conn: RustConnection, screen: usize, paths: &[PathBuf]) -> Result<Session, String> {
        let root = conn.setup().roots.get(screen).ok_or("X11: no screen")?.root;
        let atoms = Atoms::intern(&conn)?;
        let source = conn.generate_id().map_err(err)?;
        conn.create_window(
            0,
            source,
            root,
            -10,
            -10,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .map_err(err)?;
        // What we offer, for targets that read the list instead of the
        // three types in XdndEnter.
        let types = [atoms.uri_list, atoms.text_plain, atoms.utf8];
        conn.change_property32(
            PropMode::REPLACE,
            source,
            atoms.type_list,
            AtomEnum::ATOM,
            &types,
        )
        .map_err(err)?;
        Ok(Session {
            conn,
            root,
            source,
            action: atoms.action_copy,
            atoms,
            uris: uri_list(paths),
            plain: plain_list(paths),
            target: None,
        })
    }

    /// A server timestamp: the time of a property change on our window.
    fn timestamp(&self) -> Result<u32, String> {
        self.conn
            .change_property8(
                PropMode::APPEND,
                self.source,
                self.atoms.stamp,
                AtomEnum::STRING,
                &[],
            )
            .map_err(err)?;
        self.conn.flush().map_err(err)?;
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(2) {
            match self.conn.poll_for_event().map_err(err)? {
                Some(Event::PropertyNotify(e)) if e.atom == self.atoms.stamp => return Ok(e.time),
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        Ok(x11rb::CURRENT_TIME)
    }

    /// The XDND version of `window` (`None`: it doesn't take drops).
    fn aware(&self, window: Window) -> Option<u32> {
        let reply = self
            .conn
            .get_property(false, window, self.atoms.aware, AtomEnum::ANY, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let version = reply.value32()?.next()?;
        Some(version.min(VERSION))
    }

    /// Where the pointer is: root position, the buttons and keys held, and
    /// the first window under it (from the top) that takes drops.
    fn pointer(&self) -> Result<Pointer, String> {
        let top = self
            .conn
            .query_pointer(self.root)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let (x, y, mask) = (top.root_x, top.root_y, top.mask);
        let mut window = top.child;
        let mut found = None;
        // Down the stack of windows under the pointer; a few levels at most
        // (frame, client, its own child windows).
        for _ in 0..16 {
            if window == x11rb::NONE || window == self.source {
                break;
            }
            if let Some(version) = self.aware(window) {
                found = Some((window, version));
                break;
            }
            let Ok(Ok(below)) = self.conn.query_pointer(window).map(|c| c.reply()) else {
                break;
            };
            window = below.child;
        }
        Ok((x, y, mask, found))
    }

    fn send(&self, to: Window, kind: Atom, data: [u32; 5]) -> Result<(), String> {
        let event = ClientMessageEvent::new(32, to, kind, data);
        self.conn
            .send_event(false, to, EventMask::NO_EVENT, event)
            .map_err(err)?;
        Ok(())
    }

    /// Answer a target that asks for the dragged data.
    fn answer(&self, req: SelectionRequestEvent) -> Result<(), String> {
        let a = &self.atoms;
        let property = if req.property == x11rb::NONE {
            req.target
        } else {
            req.property
        };
        let known = if req.target == a.targets {
            let list = [a.targets, a.uri_list, a.text_plain, a.utf8];
            self.conn
                .change_property32(
                    PropMode::REPLACE,
                    req.requestor,
                    property,
                    AtomEnum::ATOM,
                    &list,
                )
                .map_err(err)?;
            true
        } else if req.target == a.uri_list {
            self.conn
                .change_property8(
                    PropMode::REPLACE,
                    req.requestor,
                    property,
                    a.uri_list,
                    self.uris.as_bytes(),
                )
                .map_err(err)?;
            true
        } else if req.target == a.text_plain || req.target == a.utf8 {
            self.conn
                .change_property8(
                    PropMode::REPLACE,
                    req.requestor,
                    property,
                    req.target,
                    self.plain.as_bytes(),
                )
                .map_err(err)?;
            true
        } else {
            false
        };
        let notify = SelectionNotifyEvent {
            response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: req.time,
            requestor: req.requestor,
            selection: req.selection,
            target: req.target,
            property: if known { property } else { x11rb::NONE },
        };
        self.conn
            .send_event(false, req.requestor, EventMask::NO_EVENT, notify)
            .map_err(err)?;
        self.conn.flush().map_err(err)
    }

    /// Take what arrived: the target's status, its requests for the data,
    /// its "finished". Returns `Some(success)` on `XdndFinished`.
    fn pump(&mut self) -> Result<Option<bool>, String> {
        let mut finished = None;
        while let Some(event) = self.conn.poll_for_event().map_err(err)? {
            match event {
                Event::SelectionRequest(req) if req.selection == self.atoms.selection => {
                    self.answer(req)?;
                }
                Event::ClientMessage(m) if m.type_ == self.atoms.status => {
                    let data = m.data.as_data32();
                    if let Some(t) = self.target.as_mut().filter(|t| t.window == data[0]) {
                        t.accepts = data[1] & 1 == 1;
                        if t.accepts && data[4] != x11rb::NONE {
                            self.action = data[4];
                        }
                    }
                }
                Event::ClientMessage(m) if m.type_ == self.atoms.finished => {
                    let data = m.data.as_data32();
                    // Version 5 says whether it took the drop and how.
                    let ok = self
                        .target
                        .as_ref()
                        .is_none_or(|t| t.version < 5 || data[1] & 1 == 1);
                    if ok && data[2] != x11rb::NONE {
                        self.action = data[2];
                    }
                    finished = Some(ok);
                }
                _ => {}
            }
        }
        Ok(finished)
    }

    fn run(&mut self) -> Result<DropOp, String> {
        let time = self.timestamp()?;
        self.conn
            .set_selection_owner(self.source, self.atoms.selection, time)
            .map_err(err)?;
        self.conn.flush().map_err(err)?;
        emit(DragEvent::Started {
            items: self.uris.lines().count(),
            promises: 0,
        });
        let begun = Instant::now();
        let mut last_position = None;
        let dropped = loop {
            if begun.elapsed() > MAX_DRAG {
                break false;
            }
            let (x, y, mask, under) = self.pointer()?;
            let wanted = if mask.contains(KeyButMask::SHIFT) {
                self.atoms.action_move
            } else {
                self.atoms.action_copy
            };
            if self.target.as_ref().map(|t| t.window) != under.map(|(w, _)| w) {
                if let Some(old) = self.target.take() {
                    self.send(old.window, self.atoms.leave, [self.source, 0, 0, 0, 0])?;
                }
                if let Some((window, version)) = under {
                    self.send(
                        window,
                        self.atoms.enter,
                        [
                            self.source,
                            version << 24,
                            self.atoms.uri_list,
                            self.atoms.text_plain,
                            self.atoms.utf8,
                        ],
                    )?;
                    self.target = Some(Target {
                        window,
                        version,
                        accepts: false,
                    });
                    last_position = None;
                }
            }
            if let Some(t) = &self.target {
                if last_position != Some((x, y, wanted)) {
                    let at = ((x as u16 as u32) << 16) | (y as u16 as u32);
                    self.send(
                        t.window,
                        self.atoms.position,
                        [self.source, 0, at, time, wanted],
                    )?;
                    last_position = Some((x, y, wanted));
                }
            }
            self.conn.flush().map_err(err)?;
            self.pump()?;
            if !mask.contains(KeyButMask::BUTTON1) {
                break true;
            }
            std::thread::sleep(TICK);
        };

        let accepted = self.target.as_ref().is_some_and(|t| t.accepts);
        let result = match &self.target {
            Some(t) if dropped && accepted => {
                self.send(t.window, self.atoms.drop, [self.source, 0, time, 0, 0])?;
                self.conn.flush().map_err(err)?;
                // The target fetches the data and says when it is done.
                let wait = Instant::now();
                let mut done = None;
                while done.is_none() && wait.elapsed() < FINISH_TIMEOUT {
                    done = self.pump()?;
                    if done.is_none() {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                match done {
                    Some(true) if self.action == self.atoms.action_move => DropOp::Move,
                    Some(true) => DropOp::Copy,
                    // No answer in time: it may have taken the files.
                    None => DropOp::Other,
                    Some(false) => DropOp::None,
                }
            }
            Some(t) => {
                self.send(t.window, self.atoms.leave, [self.source, 0, 0, 0, 0])?;
                DropOp::None
            }
            None => DropOp::None,
        };
        let _ = self.conn.destroy_window(self.source);
        let _ = self.conn.flush();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_for_the_target() {
        let paths = vec![
            PathBuf::from("/home/anna/Fotos 2026/Bild ä.jpg"),
            PathBuf::from("/tmp/a&b#c.txt"),
        ];
        assert_eq!(
            uri_list(&paths),
            "file:///home/anna/Fotos%202026/Bild%20%C3%A4.jpg\r\nfile:///tmp/a%26b%23c.txt\r\n"
        );
        assert_eq!(
            plain_list(&paths),
            "/home/anna/Fotos 2026/Bild ä.jpg\n/tmp/a&b#c.txt"
        );
    }

    #[test]
    fn only_local_items_go_out() {
        let local = vec![
            DragItem::Local(PathBuf::from("/a")),
            DragItem::Local(PathBuf::from("/b")),
        ];
        assert_eq!(
            local_paths(&local),
            Some(vec![PathBuf::from("/a"), PathBuf::from("/b")])
        );
        assert_eq!(local_paths(&[]), Some(Vec::new()));
    }
}
