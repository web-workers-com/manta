//! The password store on Windows: the Credential Manager (generic
//! credentials of the signed-in user, encrypted by Windows with the user's
//! login; they show up under "Windows Credentials" in the Control Panel).
//!
//! One credential per secret, named `<service>/<account>`, with the same
//! service and account names as in the macOS Keychain and the Linux Secret
//! Service. A secret is at most 2560 bytes (the system's limit for a
//! generic credential), enough for passwords, passphrases and tokens.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

/// The system's limit for a generic credential's secret
/// (`CRED_MAX_CREDENTIAL_BLOB_SIZE`).
pub const MAX_SECRET_BYTES: usize = 5 * 512;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn target(service: &str, account: &str) -> Vec<u16> {
    wide(&format!("{service}/{account}"))
}

fn last_error(what: &str) -> String {
    // SAFETY: reads the calling thread's last error code.
    let code = unsafe { GetLastError() };
    format!("Credential Manager: {what} failed (error {code})")
}

/// The secret for `account`; `Ok(None)` if there is none.
pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    let name = target(service, account);
    let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: `name` is NUL-terminated; `cred` receives a buffer that is
    // freed with CredFree below.
    let ok = unsafe { CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred) };
    if ok == 0 {
        // SAFETY: as in `last_error`.
        return if unsafe { GetLastError() } == ERROR_NOT_FOUND {
            Ok(None)
        } else {
            Err(last_error("reading"))
        };
    }
    // SAFETY: CredReadW succeeded, so `cred` points to a credential whose
    // blob is `CredentialBlobSize` bytes long.
    let bytes = unsafe {
        let c = &*cred;
        if c.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
        }
    };
    // SAFETY: the buffer CredReadW allocated.
    unsafe { CredFree(cred as *const c_void) };
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| "Credential Manager: the stored secret is not UTF-8".to_string())
}

/// Create or replace the secret for `account`.
pub fn set(service: &str, account: &str, secret: &str) -> Result<(), String> {
    if secret.len() > MAX_SECRET_BYTES {
        return Err(format!(
            "Credential Manager: the secret is longer than {MAX_SECRET_BYTES} bytes"
        ));
    }
    let mut name = target(service, account);
    let mut user = wide(account);
    let mut blob = secret.as_bytes().to_vec();
    // SAFETY: an all-zero CREDENTIALW is valid (null pointers, zero counts).
    let mut cred: CREDENTIALW = unsafe { std::mem::zeroed() };
    cred.Type = CRED_TYPE_GENERIC;
    cred.TargetName = name.as_mut_ptr();
    cred.UserName = user.as_mut_ptr();
    cred.CredentialBlobSize = blob.len() as u32;
    cred.CredentialBlob = blob.as_mut_ptr();
    cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
    // SAFETY: every pointer in `cred` outlives the call.
    let ok = unsafe { CredWriteW(&cred, 0) };
    // The copy of the secret made for the call.
    blob.fill(0);
    if ok == 0 {
        return Err(last_error("saving"));
    }
    Ok(())
}

/// Remove the secret for `account` (no error if there is none).
pub fn delete(service: &str, account: &str) -> Result<(), String> {
    let name = target(service, account);
    // SAFETY: `name` is NUL-terminated.
    let ok = unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) };
    // SAFETY: as in `last_error`.
    if ok == 0 && unsafe { GetLastError() } != ERROR_NOT_FOUND {
        return Err(last_error("deleting"));
    }
    Ok(())
}

// ---------------------------------------------------------------- for the parent module

pub const NAME: &str = "Credential Manager";

pub(super) fn load(service: &str, account: &str) -> Result<Option<String>, String> {
    get(service, account)
}

// A credential is listed under its target name (service and account); it
// has no label of its own here.
pub(super) fn save(service: &str, account: &str, _label: &str, secret: &str) -> Result<(), String> {
    set(service, account, secret)
}

pub(super) fn remove(service: &str, account: &str) -> Result<(), String> {
    delete(service, account)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the real Credential Manager of the signed-in user, under a
    /// service name of its own; the entry is removed again.
    #[test]
    fn secrets_round_trip_and_are_removed() {
        let service = "com.manta-filemanager.manta.test";
        let account = format!("sftp://anna@example.org:22#{}", std::process::id());
        assert_eq!(get(service, &account), Ok(None));
        set(service, &account, "pässword ✓").unwrap();
        assert_eq!(get(service, &account), Ok(Some("pässword ✓".into())));
        set(service, &account, "second").unwrap();
        assert_eq!(get(service, &account), Ok(Some("second".into())));
        delete(service, &account).unwrap();
        assert_eq!(get(service, &account), Ok(None));
        // Deleting what isn't there is fine.
        delete(service, &account).unwrap();
        assert!(set(service, &account, &"x".repeat(MAX_SECRET_BYTES + 1)).is_err());
    }
}
