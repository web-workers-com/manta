//! The password store on macOS: the login Keychain (generic password
//! items of a service).

use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

pub const NAME: &str = "Keychain";

/// `errSecItemNotFound`.
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

pub(super) fn load(service: &str, account: &str) -> Result<Option<String>, String> {
    match get_generic_password(service, account) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "Keychain item is not UTF-8".to_string()),
        Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(e) => Err(format!("Keychain: {e}")),
    }
}

// A Keychain item is listed under its service and account; it has no
// label of its own here.
pub(super) fn save(service: &str, account: &str, _label: &str, secret: &str) -> Result<(), String> {
    set_generic_password(service, account, secret.as_bytes()).map_err(|e| format!("Keychain: {e}"))
}

pub(super) fn remove(service: &str, account: &str) -> Result<(), String> {
    match delete_generic_password(service, account) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
        Err(e) => Err(format!("Keychain: {e}")),
    }
}
