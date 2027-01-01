//! "Open as Administrator": a folder the user may not open or change is
//! shown again through `manta_vfs::admin`, a helper the system starts with
//! administrator rights after asking in its own dialog (User Account
//! Control on Windows, the password dialog on macOS, polkit on Linux).
//!
//! The helper is a connection like a server: it stands under "Servers" in
//! the sidebar, the pane's chip says "Administrator", and it ends with
//! Disconnect or with Manta. One session serves every pane.

use std::sync::Arc;

use manta_core::{ConnectionConfig, Protocol, SharedVfs, VfsResult};
use manta_vfs::AdminFs;

use super::{Location, MantaApp, Side};

/// Starts the administrator session: gets the sentence for the system's
/// dialog and blocks until the user has answered it.
pub(crate) type Launcher = Arc<dyn Fn(&str) -> VfsResult<SharedVfs> + Send + Sync>;

/// The system's own question. In unit tests nothing is ever asked: the
/// launcher there fails unless a test brings its own.
pub(crate) fn default_launcher() -> Launcher {
    #[cfg(test)]
    {
        Arc::new(|_| {
            Err(manta_core::VfsError::Unsupported(
                "no administrator rights in tests".into(),
            ))
        })
    }
    #[cfg(not(test))]
    {
        Arc::new(|prompt| Ok(Arc::new(AdminFs::connect(prompt)?) as SharedVfs))
    }
}

/// `fs` as the administrator session it is.
pub(crate) fn session(fs: &SharedVfs) -> Option<&AdminFs> {
    fs.as_any().and_then(|a| a.downcast_ref::<AdminFs>())
}

/// What the page of a folder that couldn't be opened says about
/// administrator rights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offer {
    /// A folder on this computer the user may not open: offer to open it
    /// as administrator.
    Open,
    /// The session of a folder opened as administrator has ended: offer
    /// to open it again.
    Reopen,
    /// Not even an administrator may open it: say so, offer nothing.
    NotEnough,
}

/// What to offer for `loc`, whose listing failed with `err`.
pub(crate) fn offer(loc: &Location, err: &str) -> Option<Offer> {
    if loc.archive.is_some() {
        return None;
    }
    let denied = err.to_lowercase().contains("permission denied");
    // macOS closed the folder itself (privacy protection): an
    // administrator gets no further there, so nothing asks for one.
    let by_system = manta_vfs::local::is_blocked_by_system(err);
    match loc.fs.protocol() {
        Protocol::Admin if manta_vfs::admin::is_session_ended(err) => Some(Offer::Reopen),
        Protocol::Admin if denied => Some(Offer::NotEnough),
        Protocol::Local if denied && !by_system && loc.conn.is_none() => Some(Offer::Open),
        _ => None,
    }
}

impl MantaApp {
    /// "Open as Administrator" applies to the folder shown in `side`: a
    /// folder on this computer that isn't open that way yet (or whose
    /// session has ended). Not an archive, a server or search results.
    pub(crate) fn can_open_as_admin(&self, side: Side) -> bool {
        let tab = self.pane(side).tab();
        let loc = &tab.loc;
        if loc.archive.is_some() || tab.in_search() {
            return false;
        }
        match loc.fs.protocol() {
            Protocol::Local => loc.conn.is_none() && loc.fs.local_path(&loc.path).is_some(),
            Protocol::Admin => session(&loc.fs).is_some_and(|s| !s.is_alive()),
            _ => false,
        }
    }

    /// Show the folder of `side` with administrator rights: through the
    /// open session, else the system asks and a new one starts.
    pub(crate) fn open_as_admin(&mut self, side: Side) {
        if !self.can_open_as_admin(side) {
            return;
        }
        let path = self.pane(side).tab().loc.path.clone();
        let open = self
            .live_connections()
            .find(|c| c.config.protocol == Protocol::Admin)
            .map(|c| (c.id, c.fs.clone()));
        if let Some((id, fs)) = open {
            self.activate(side);
            let loc = Location {
                fs,
                conn: Some(id),
                path,
                archive: None,
            };
            self.navigate(side, loc, false);
            return;
        }
        self.start_connect(
            ConnectionConfig::admin(Some(path.as_str())),
            None,
            side,
            false,
        );
    }

    /// What starts a session, and the sentence for the system's dialog
    /// (the macOS one shows it).
    pub(super) fn admin_launch(&self) -> (Launcher, String) {
        (self.admin_launcher.clone(), t!("admin.prompt").to_string())
    }

    /// A session started outside "Open as Administrator" (for a waiting
    /// transfer): it stands in the sidebar like any other, and the tabs of
    /// a session that has ended go on through it. Does nothing if `fs` is
    /// no administrator session.
    pub(super) fn admin_session_started(&mut self, fs: &SharedVfs) {
        if session(fs).is_none() {
            return;
        }
        let id = self.next_id();
        self.connections.push(super::Connection {
            id,
            label: t!("place.admin").to_string(),
            config: ConnectionConfig::admin(None),
            fs: fs.clone(),
            notice_shown: false,
        });
        self.adopt_ended_admin_tabs(fs, id, self.active);
        self.set_success(t!("status.admin.opened"));
    }

    /// The sessions whose helper still answers. One that has ended is no
    /// longer in the sidebar; its tabs keep their place and say so.
    pub(super) fn live_connections(&self) -> impl Iterator<Item = &super::Connection> {
        self.connections
            .iter()
            .filter(|c| session(&c.fs).is_none_or(AdminFs::is_alive))
    }

    /// A new session `fs` (connection `id`) has started: every tab and
    /// history entry of a session that has ended goes on through it, and
    /// such tabs load again. `true` if the tab of `side` was one of them
    /// (it needs no navigation then).
    pub(super) fn adopt_ended_admin_tabs(&mut self, fs: &SharedVfs, id: u64, side: Side) -> bool {
        let ended = |fs: &SharedVfs| session(fs).is_some_and(|s| !s.is_alive());
        self.connections.retain(|c| c.id == id || !ended(&c.fs));
        let asked = self.pos(side);
        let mut adopted_asked = false;
        let worker = &self.worker;
        for (pi, pane) in self.panes.iter_mut().enumerate() {
            let shown = pane.active;
            for (ti, tab) in pane.tabs.iter_mut().enumerate() {
                for loc in tab.back.iter_mut().chain(tab.forward.iter_mut()) {
                    if loc.archive.is_none() && ended(&loc.fs) {
                        loc.fs = fs.clone();
                        loc.conn = Some(id);
                    }
                }
                if tab.loc.archive.is_some() || !ended(&tab.loc.fs) {
                    continue;
                }
                tab.loc.fs = fs.clone();
                tab.loc.conn = Some(id);
                adopted_asked |= pi == asked && ti == shown;
                let path = tab.loc.path.clone();
                super::start_listing(worker, tab, Some(path));
            }
        }
        adopted_asked
    }

    /// The administrator session couldn't be started: say why, unless the
    /// user said no in the system's dialog.
    pub(super) fn admin_refused(&mut self, error: &str) {
        if error == "cancelled" {
            self.set_info(t!("status.admin.cancelled"));
        } else if error.contains("pkexec") && error.contains("not installed") {
            self.set_error_detail(t!("error.admin.failed"), t!("error.admin.no_polkit"));
        } else {
            self.set_error_detail(t!("error.admin.failed"), error);
        }
    }
}
