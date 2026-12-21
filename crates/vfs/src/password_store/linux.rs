//! The desktop's password store on Linux: the freedesktop.org Secret
//! Service (GNOME Keyring, KWallet, KeePassXC …), spoken to over D-Bus.
//! What the Keychain is on macOS: server passwords and cloud sign-ins live
//! there, encrypted with the login password, never in Manta's own files.
//!
//! One item per secret, found again by two attributes, `service` and
//! `account` (so `secret-tool lookup service … account …` shows the same
//! item). Items go into the default collection (the login keyring).
//!
//! The session uses the `plain` algorithm: the secret crosses the user's
//! own session bus unencrypted, as with `secret-tool`; the bus is local and
//! private to the user.
//!
//! Without a running service ([`Error::Unavailable`]) nothing is stored
//! anywhere else: Manta then asks for the password each time.

use std::collections::HashMap;
use std::time::Duration;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const BUS: &str = "org.freedesktop.secrets";
const PATH: &str = "/org/freedesktop/secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";

/// How long the user may take to answer the keyring's own dialog
/// (unlocking, creating the first keyring).
const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);

/// A secret on the wire: (session, parameters, value, content type).
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No session bus or no Secret Service on it.
    Unavailable(String),
    /// The service refused or the user dismissed its dialog.
    Failed(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unavailable(why) => write!(
                f,
                "no password store is running (Secret Service, e.g. GNOME Keyring or KWallet): {why}"
            ),
            Error::Failed(why) => write!(f, "password store: {why}"),
        }
    }
}

fn failed(e: zbus::Error) -> Error {
    Error::Failed(e.to_string())
}

/// A connection with an open session.
struct Store {
    conn: Connection,
    session: OwnedObjectPath,
}

impl Store {
    fn open() -> Result<Store, Error> {
        let unavailable = |e: zbus::Error| Error::Unavailable(e.to_string());
        let conn = Connection::session().map_err(unavailable)?;
        let service = Proxy::new(&conn, BUS, PATH, SERVICE).map_err(unavailable)?;
        // The first call starts the service if it is installed but idle.
        let (_, session): (OwnedValue, OwnedObjectPath) = service
            .call("OpenSession", &("plain", Value::from("")))
            .map_err(unavailable)?;
        Ok(Store { conn, session })
    }

    fn proxy<'a>(&'a self, path: &'a str, interface: &'a str) -> Result<Proxy<'a>, Error> {
        Proxy::new(&self.conn, BUS, path, interface).map_err(failed)
    }

    fn service(&self) -> Result<Proxy<'_>, Error> {
        self.proxy(PATH, SERVICE)
    }

    /// Let the service show its dialog (`/` means there is none) and wait
    /// for the answer. `Err` if it was dismissed.
    fn prompt(&self, prompt: &OwnedObjectPath) -> Result<(), Error> {
        if prompt.as_str() == "/" {
            return Ok(());
        }
        let proxy = self.proxy(prompt.as_str(), PROMPT)?;
        let mut done = proxy.receive_signal("Completed").map_err(failed)?;
        proxy.call::<_, _, ()>("Prompt", &("",)).map_err(failed)?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let dismissed = done
                .next()
                .and_then(|msg| msg.body().deserialize::<(bool, OwnedValue)>().ok())
                .map(|(dismissed, _)| dismissed);
            let _ = tx.send(dismissed);
        });
        match rx.recv_timeout(PROMPT_TIMEOUT) {
            Ok(Some(false)) => Ok(()),
            Ok(_) => Err(Error::Failed("the keyring's dialog was dismissed".into())),
            Err(_) => Err(Error::Failed(
                "the keyring's dialog was not answered".into(),
            )),
        }
    }

    /// The items with these attributes, unlocked.
    fn find(&self, service: &str, account: &str) -> Result<Vec<OwnedObjectPath>, Error> {
        let attrs: HashMap<&str, &str> = [("service", service), ("account", account)].into();
        let (mut unlocked, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = self
            .service()?
            .call("SearchItems", &(attrs,))
            .map_err(failed)?;
        if !locked.is_empty() {
            let (now, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
                self.service()?.call("Unlock", &(locked,)).map_err(failed)?;
            unlocked.extend(now);
            if prompt.as_str() != "/" {
                self.prompt(&prompt)?;
                // Ask again: the dialog's result names what it unlocked,
                // a second search is simpler than decoding it.
                let attrs: HashMap<&str, &str> =
                    [("service", service), ("account", account)].into();
                let (again, _): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = self
                    .service()?
                    .call("SearchItems", &(attrs,))
                    .map_err(failed)?;
                unlocked = again;
            }
        }
        Ok(unlocked)
    }

    /// The default collection (the login keyring), unlocked. A service
    /// that has none yet makes one (it asks the user for its password).
    fn default_collection(&self) -> Result<OwnedObjectPath, Error> {
        let read_alias = || -> Result<Option<OwnedObjectPath>, Error> {
            let alias: OwnedObjectPath = self
                .service()?
                .call("ReadAlias", &("default",))
                .map_err(failed)?;
            Ok((alias.as_str() != "/").then_some(alias))
        };
        // Right after its start the service answers before it has opened
        // the login keyring: give it a moment.
        let mut alias = read_alias()?;
        for _ in 0..20 {
            if alias.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            alias = read_alias()?;
        }
        let collection = match alias {
            Some(collection) => collection,
            None => {
                let mut properties: HashMap<&str, Value<'_>> = HashMap::new();
                properties.insert(
                    "org.freedesktop.Secret.Collection.Label",
                    Value::from("Login"),
                );
                let (made, prompt): (OwnedObjectPath, OwnedObjectPath) = self
                    .service()?
                    .call("CreateCollection", &(properties, "default"))
                    .map_err(failed)?;
                self.prompt(&prompt)?;
                match read_alias()? {
                    Some(collection) => collection,
                    None if made.as_str() != "/" => made,
                    None => return Err(Error::Failed("no keyring to store the secret in".into())),
                }
            }
        };
        let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = self
            .service()?
            .call("Unlock", &(vec![collection.clone()],))
            .map_err(failed)?;
        self.prompt(&prompt)?;
        Ok(collection)
    }
}

/// The secret stored for `service` / `account`; `Ok(None)` if there is none.
pub fn get(service: &str, account: &str) -> Result<Option<String>, Error> {
    let store = Store::open()?;
    let Some(item) = store.find(service, account)?.into_iter().next() else {
        return Ok(None);
    };
    let secret: Secret = store
        .proxy(item.as_str(), ITEM)?
        .call("GetSecret", &(store.session.clone(),))
        .map_err(failed)?;
    String::from_utf8(secret.2)
        .map(Some)
        .map_err(|_| Error::Failed("the stored secret is not UTF-8".into()))
}

/// Create or replace the secret for `service` / `account`; `label` is the
/// name the keyring's own app shows.
pub fn set(service: &str, account: &str, label: &str, secret: &str) -> Result<(), Error> {
    let store = Store::open()?;
    let collection = store.default_collection()?;
    let attrs: HashMap<&str, &str> = [("service", service), ("account", account)].into();
    let mut properties: HashMap<&str, Value<'_>> = HashMap::new();
    properties.insert("org.freedesktop.Secret.Item.Label", Value::from(label));
    properties.insert("org.freedesktop.Secret.Item.Attributes", Value::from(attrs));
    let session: ObjectPath<'_> = store.session.as_ref();
    let value = (
        session,
        Vec::<u8>::new(),
        secret.as_bytes().to_vec(),
        "text/plain",
    );
    // `replace`: an item with the same attributes is overwritten.
    let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = store
        .proxy(collection.as_str(), COLLECTION)?
        .call("CreateItem", &(properties, value, true))
        .map_err(failed)?;
    store.prompt(&prompt)
}

/// Remove the secret for `service` / `account` (no error if there is none).
pub fn delete(service: &str, account: &str) -> Result<(), Error> {
    let store = Store::open()?;
    for item in store.find(service, account)? {
        let prompt: OwnedObjectPath = store
            .proxy(item.as_str(), ITEM)?
            .call("Delete", &())
            .map_err(failed)?;
        store.prompt(&prompt)?;
    }
    Ok(())
}

/// Whether a Secret Service answers (for the wording in the UI).
pub fn available() -> bool {
    Store::open().is_ok()
}

// ---------------------------------------------------------------- for the parent module

pub const NAME: &str = "password store";

/// Without a running service there is nothing stored: `None`.
pub(super) fn load(service: &str, account: &str) -> Result<Option<String>, String> {
    match get(service, account) {
        Ok(secret) => Ok(secret),
        Err(Error::Unavailable(_)) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Without a running service this reports why nothing was stored.
pub(super) fn save(service: &str, account: &str, label: &str, secret: &str) -> Result<(), String> {
    set(service, account, label, secret).map_err(|e| e.to_string())
}

pub(super) fn remove(service: &str, account: &str) -> Result<(), String> {
    match delete(service, account) {
        Ok(()) | Err(Error::Unavailable(_)) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
