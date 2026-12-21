//! The system's password store: server passwords and cloud sign-ins live
//! there, never in Manta's own files.
//!
//! Each system has its own: the login Keychain on macOS, the desktop's
//! Secret Service on Linux, the Credential Manager on Windows. A secret is
//! found again by two names, `service` and `account`, the same on every
//! system. The three functions here are all the rest of Manta uses.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(windows)]
use windows as sys;

/// What this system calls its store, for messages: "Keychain", "password
/// store", "Credential Manager".
pub use sys::NAME;

/// The secret of `account`, `None` if there is none. Where no store is
/// running (a Linux session without one) there is none either: Manta then
/// asks for the password.
pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    sys::load(service, account)
}

/// Store `secret` for `account`, replacing an older one. `label` is what
/// the system's own list of passwords shows for it, where it shows one.
pub fn set(service: &str, account: &str, label: &str, secret: &str) -> Result<(), String> {
    sys::save(service, account, label, secret)
}

/// Remove the secret of `account`; fine if there is none.
pub fn delete(service: &str, account: &str) -> Result<(), String> {
    sys::remove(service, account)
}
