//! Connections that log in again on their own.
//!
//! A server session dies while Manta sits idle (laptop asleep, Wi-Fi or
//! VPN gone, the server's idle timeout). Without help, the next action on
//! that connection fails once with a network error, whatever it is: a
//! preview, a rename, Get Info. [`Healing`] wraps a backend: when an
//! operation fails with a transient error ([`VfsError::is_transient`]), it
//! calls [`Vfs::reconnect`] and runs the operation once more.
//!
//! Changing operations may have reached the server before the connection
//! broke. On the second try their "already done" answers count as success:
//! removing something that is gone, creating a folder that exists,
//! renaming when the source is gone and the target is there. A listing
//! that already delivered parts is not repeated (the parts would show
//! twice); neither are server-side copies and resumable uploads (the
//! transfer engine retries those itself).

use std::io::{Read, Write};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use manta_core::{
    ConnectionNotice, Entry, Protocol, ResumableUpload, ResumeCaps, SharedVfs, Space,
    UploadCheckpoint, UploadSession, Vfs, VfsError, VfsPath, VfsResult,
};

/// A backend that reconnects once after a network error (see the module docs).
pub struct Healing {
    inner: SharedVfs,
}

/// Wrap `inner` so it logs in again on its own.
pub fn heal(inner: SharedVfs) -> SharedVfs {
    Arc::new(Healing { inner })
}

impl Healing {
    /// `op`; after a transient error: reconnect, then `op` again with the
    /// second error handed to `second` (which may call it success).
    fn retry<T>(
        &self,
        op: impl Fn(&dyn Vfs) -> VfsResult<T>,
        second: impl FnOnce(VfsError) -> VfsResult<T>,
    ) -> VfsResult<T> {
        match op(&*self.inner) {
            Err(e) if e.is_transient() => {
                log::info!("{}: {e}; logging in again", self.inner.label());
                self.inner.reconnect()?;
                op(&*self.inner).or_else(second)
            }
            r => r,
        }
    }

    fn again<T>(&self, op: impl Fn(&dyn Vfs) -> VfsResult<T>) -> VfsResult<T> {
        self.retry(op, Err)
    }
}

/// After a retry: the item is gone, as asked.
fn gone_is_ok(e: VfsError) -> VfsResult<()> {
    match e {
        VfsError::NotFound(_) => Ok(()),
        e => Err(e),
    }
}

impl Vfs for Healing {
    fn label(&self) -> String {
        self.inner.label()
    }

    fn protocol(&self) -> Protocol {
        self.inner.protocol()
    }

    fn home(&self) -> VfsResult<VfsPath> {
        self.again(|fs| fs.home())
    }

    fn list(&self, dir: &VfsPath) -> VfsResult<Vec<Entry>> {
        self.again(|fs| fs.list(dir))
    }

    fn list_parts(&self, dir: &VfsPath, part: &mut dyn FnMut(Vec<Entry>)) -> VfsResult<()> {
        let mut delivered = false;
        let first = self.inner.list_parts(dir, &mut |p| {
            delivered = true;
            part(p)
        });
        match first {
            Err(e) if e.is_transient() && !delivered => {
                log::info!("{}: {e}; logging in again", self.inner.label());
                self.inner.reconnect()?;
                self.inner.list_parts(dir, part)
            }
            r => r,
        }
    }

    fn stat(&self, path: &VfsPath) -> VfsResult<Entry> {
        self.again(|fs| fs.stat(path))
    }

    fn create_dir(&self, path: &VfsPath) -> VfsResult<()> {
        self.retry(
            |fs| fs.create_dir(path),
            |e| match e {
                VfsError::AlreadyExists(_) => Ok(()),
                e => Err(e),
            },
        )
    }

    fn remove_file(&self, path: &VfsPath) -> VfsResult<()> {
        self.retry(|fs| fs.remove_file(path), gone_is_ok)
    }

    fn remove_dir(&self, path: &VfsPath) -> VfsResult<()> {
        self.retry(|fs| fs.remove_dir(path), gone_is_ok)
    }

    fn remove_tree(&self, path: &VfsPath) -> VfsResult<()> {
        self.retry(|fs| fs.remove_tree(path), gone_is_ok)
    }

    fn rename(&self, from: &VfsPath, to: &VfsPath) -> VfsResult<()> {
        self.retry(
            |fs| fs.rename(from, to),
            |e| match e {
                VfsError::NotFound(_) if self.inner.stat(to).is_ok() => Ok(()),
                e => Err(e),
            },
        )
    }

    fn server_copy(&self, from: &VfsPath, to: &VfsPath) -> VfsResult<()> {
        // The copy may be half done on the server: the caller decides.
        self.inner.server_copy(from, to)
    }

    fn open_read(&self, path: &VfsPath) -> VfsResult<Box<dyn Read + Send>> {
        self.again(|fs| fs.open_read(path))
    }

    fn open_write(&self, path: &VfsPath) -> VfsResult<Box<dyn Write + Send>> {
        self.again(|fs| fs.open_write(path))
    }

    fn set_permissions(&self, path: &VfsPath, mode: u32) -> VfsResult<()> {
        self.again(|fs| fs.set_permissions(path, mode))
    }

    fn set_modified(&self, path: &VfsPath, mtime: DateTime<Utc>) -> VfsResult<()> {
        self.again(|fs| fs.set_modified(path, mtime))
    }

    fn local_path(&self, path: &VfsPath) -> Option<std::path::PathBuf> {
        self.inner.local_path(path)
    }

    fn is_read_only(&self) -> bool {
        self.inner.is_read_only()
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        // Downcasts see the backend itself.
        self.inner.as_any()
    }

    fn notice(&self) -> Option<ConnectionNotice> {
        self.inner.notice()
    }

    fn open_read_at(&self, path: &VfsPath, offset: u64) -> VfsResult<Box<dyn Read + Send>> {
        self.again(|fs| fs.open_read_at(path, offset))
    }

    fn open_append(&self, path: &VfsPath) -> VfsResult<Box<dyn Write + Send>> {
        self.again(|fs| fs.open_append(path))
    }

    fn supports_resume(&self) -> ResumeCaps {
        self.inner.supports_resume()
    }

    fn open_upload(
        &self,
        path: &VfsPath,
        size: u64,
        resume: Option<&UploadSession>,
        checkpoint: UploadCheckpoint,
    ) -> VfsResult<ResumableUpload> {
        self.inner.open_upload(path, size, resume, checkpoint)
    }

    fn abort_upload(&self, path: &VfsPath, session: &UploadSession) -> VfsResult<()> {
        self.inner.abort_upload(path, session)
    }

    fn content_tag(&self, path: &VfsPath) -> Option<String> {
        self.inner.content_tag(path)
    }

    fn reconnect(&self) -> VfsResult<()> {
        self.inner.reconnect()
    }

    fn space(&self, path: &VfsPath) -> VfsResult<Option<Space>> {
        self.again(|fs| fs.space(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    /// A server whose session dies: calls fail with a network error until
    /// `reconnect`. With `applied`, a failing call still takes effect (the
    /// server did it, the answer got lost).
    #[derive(Default)]
    struct Flaky {
        files: Mutex<BTreeMap<String, bool>>, // path → is_dir
        dead: Mutex<bool>,
        applied: Mutex<bool>,
        reconnects: AtomicUsize,
        calls: AtomicUsize,
        /// The server stays unreachable: reconnect fails.
        offline: Mutex<bool>,
    }

    impl Flaky {
        fn with(paths: &[(&str, bool)]) -> Arc<Flaky> {
            let f = Flaky::default();
            for (p, d) in paths {
                f.files.lock().unwrap().insert(p.to_string(), *d);
            }
            Arc::new(f)
        }

        fn die(&self, applied: bool) {
            *self.dead.lock().unwrap() = true;
            *self.applied.lock().unwrap() = applied;
        }

        fn call<T>(
            &self,
            change: impl FnOnce(&mut BTreeMap<String, bool>) -> VfsResult<T>,
        ) -> VfsResult<T> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if *self.dead.lock().unwrap() {
                if *self.applied.lock().unwrap() {
                    let _ = change(&mut self.files.lock().unwrap());
                }
                return Err(VfsError::Connection("broken pipe".into()));
            }
            change(&mut self.files.lock().unwrap())
        }

        fn entry(p: &str, dir: bool) -> Entry {
            let path = VfsPath::new(p);
            Entry {
                name: path.file_name().to_string(),
                path,
                kind: if dir {
                    manta_core::EntryKind::Directory
                } else {
                    manta_core::EntryKind::File
                },
                size: 0,
                modified: None,
                permissions: None,
                link_target: None,
                hidden: false,
            }
        }
    }

    impl Vfs for Flaky {
        fn label(&self) -> String {
            "flaky (SFTP)".into()
        }
        fn protocol(&self) -> Protocol {
            Protocol::Sftp
        }
        fn home(&self) -> VfsResult<VfsPath> {
            self.call(|_| Ok(VfsPath::root()))
        }
        fn list(&self, dir: &VfsPath) -> VfsResult<Vec<Entry>> {
            let pre = format!("{}/", dir.as_str().trim_end_matches('/'));
            self.call(|f| {
                Ok(f.iter()
                    .filter(|(p, _)| p.starts_with(&pre) && !p[pre.len()..].contains('/'))
                    .map(|(p, d)| Flaky::entry(p, *d))
                    .collect())
            })
        }
        fn stat(&self, path: &VfsPath) -> VfsResult<Entry> {
            self.call(|f| {
                f.get(path.as_str())
                    .map(|d| Flaky::entry(path.as_str(), *d))
                    .ok_or_else(|| VfsError::NotFound(path.to_string()))
            })
        }
        fn create_dir(&self, path: &VfsPath) -> VfsResult<()> {
            self.call(|f| match f.insert(path.to_string(), true) {
                Some(_) => Err(VfsError::AlreadyExists(path.to_string())),
                None => Ok(()),
            })
        }
        fn remove_file(&self, path: &VfsPath) -> VfsResult<()> {
            self.call(|f| {
                f.remove(path.as_str())
                    .map(|_| ())
                    .ok_or_else(|| VfsError::NotFound(path.to_string()))
            })
        }
        fn remove_dir(&self, path: &VfsPath) -> VfsResult<()> {
            self.remove_file(path)
        }
        fn rename(&self, from: &VfsPath, to: &VfsPath) -> VfsResult<()> {
            self.call(|f| {
                let d = f
                    .remove(from.as_str())
                    .ok_or_else(|| VfsError::NotFound(from.to_string()))?;
                f.insert(to.to_string(), d);
                Ok(())
            })
        }
        fn open_read(&self, path: &VfsPath) -> VfsResult<Box<dyn Read + Send>> {
            self.stat(path)?;
            Ok(Box::new(std::io::empty()))
        }
        fn open_write(&self, path: &VfsPath) -> VfsResult<Box<dyn Write + Send>> {
            self.call(|f| {
                f.insert(path.to_string(), false);
                Ok(Box::new(std::io::sink()) as Box<dyn Write + Send>)
            })
        }
        fn as_any(&self) -> Option<&dyn std::any::Any> {
            Some(self)
        }
        fn reconnect(&self) -> VfsResult<()> {
            self.reconnects.fetch_add(1, Ordering::SeqCst);
            if *self.offline.lock().unwrap() {
                return Err(VfsError::Connection("host is unreachable".into()));
            }
            *self.dead.lock().unwrap() = false;
            Ok(())
        }
    }

    fn p(s: &str) -> VfsPath {
        VfsPath::new(s)
    }

    #[test]
    fn a_dead_session_logs_in_again_for_any_operation() {
        let flaky = Flaky::with(&[("/a.txt", false), ("/docs", true)]);
        let fs = heal(flaky.clone());
        flaky.die(false);
        assert_eq!(fs.list(&p("/")).unwrap().len(), 2);
        flaky.die(false);
        assert!(fs.stat(&p("/a.txt")).is_ok());
        flaky.die(false);
        assert!(fs.open_read(&p("/a.txt")).is_ok());
        flaky.die(false);
        fs.rename(&p("/a.txt"), &p("/b.txt")).unwrap();
        assert_eq!(flaky.reconnects.load(Ordering::SeqCst), 4);
        // A live session is not touched.
        assert!(fs.stat(&p("/b.txt")).is_ok());
        assert_eq!(flaky.reconnects.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn changes_the_server_already_made_count_as_done() {
        let flaky = Flaky::with(&[("/a.txt", false), ("/old.txt", false)]);
        let fs = heal(flaky.clone());
        flaky.die(true);
        fs.remove_file(&p("/a.txt")).unwrap();
        flaky.die(true);
        fs.create_dir(&p("/new")).unwrap();
        flaky.die(true);
        fs.rename(&p("/old.txt"), &p("/renamed.txt")).unwrap();
        let files: Vec<String> = flaky.files.lock().unwrap().keys().cloned().collect();
        assert_eq!(files, ["/new", "/renamed.txt"]);
    }

    #[test]
    fn real_errors_are_not_retried_or_hidden() {
        let flaky = Flaky::with(&[("/a.txt", false)]);
        let fs = heal(flaky.clone());
        assert!(matches!(fs.stat(&p("/nope")), Err(VfsError::NotFound(_))));
        assert!(matches!(
            fs.rename(&p("/nope"), &p("/x")),
            Err(VfsError::NotFound(_))
        ));
        assert!(matches!(
            fs.create_dir(&p("/a.txt")),
            Err(VfsError::AlreadyExists(_))
        ));
        assert_eq!(flaky.reconnects.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn an_unreachable_server_reports_the_network_error_once() {
        let flaky = Flaky::with(&[("/a.txt", false)]);
        let fs = heal(flaky.clone());
        flaky.die(false);
        *flaky.offline.lock().unwrap() = true;
        let err = fs.list(&p("/")).unwrap_err();
        assert!(err.is_transient(), "{err:?}");
        assert_eq!(flaky.reconnects.load(Ordering::SeqCst), 1);
        assert_eq!(flaky.calls.load(Ordering::SeqCst), 1, "not tried again");
    }

    #[test]
    fn a_listing_that_already_showed_parts_is_not_repeated() {
        struct Parts(AtomicUsize);
        impl Vfs for Parts {
            fn label(&self) -> String {
                "parts".into()
            }
            fn protocol(&self) -> Protocol {
                Protocol::Ftp
            }
            fn home(&self) -> VfsResult<VfsPath> {
                Ok(VfsPath::root())
            }
            fn list(&self, _: &VfsPath) -> VfsResult<Vec<Entry>> {
                unreachable!()
            }
            fn list_parts(&self, _: &VfsPath, part: &mut dyn FnMut(Vec<Entry>)) -> VfsResult<()> {
                part(vec![Flaky::entry("/a", false)]);
                Err(VfsError::Connection("reset".into()))
            }
            fn stat(&self, p: &VfsPath) -> VfsResult<Entry> {
                Err(VfsError::NotFound(p.to_string()))
            }
            fn create_dir(&self, _: &VfsPath) -> VfsResult<()> {
                Ok(())
            }
            fn remove_file(&self, _: &VfsPath) -> VfsResult<()> {
                Ok(())
            }
            fn remove_dir(&self, _: &VfsPath) -> VfsResult<()> {
                Ok(())
            }
            fn rename(&self, _: &VfsPath, _: &VfsPath) -> VfsResult<()> {
                Ok(())
            }
            fn open_read(&self, _: &VfsPath) -> VfsResult<Box<dyn Read + Send>> {
                Ok(Box::new(std::io::empty()))
            }
            fn open_write(&self, _: &VfsPath) -> VfsResult<Box<dyn Write + Send>> {
                Ok(Box::new(std::io::sink()))
            }
            fn reconnect(&self) -> VfsResult<()> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }
        let inner = Arc::new(Parts(AtomicUsize::new(0)));
        let fs = heal(inner.clone());
        let mut seen = 0;
        assert!(fs.list_parts(&p("/"), &mut |v| seen += v.len()).is_err());
        assert_eq!(seen, 1, "no part twice");
        assert_eq!(inner.0.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn downcasts_reach_the_backend() {
        let flaky = Flaky::with(&[]);
        let fs = heal(flaky.clone());
        assert!(fs
            .as_any()
            .and_then(|a| a.downcast_ref::<Flaky>())
            .is_some());
        assert_eq!(fs.label(), "flaky (SFTP)");
    }
}
