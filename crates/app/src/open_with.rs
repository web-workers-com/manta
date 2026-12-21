//! "Open With": the programs the system offers for a file, and its default.
//!
//! Each system answers in its own module, with the same two functions
//! ([`default_app`], [`apps`]): `NSWorkspace` on macOS, the desktop
//! entries on Linux, the shell's handlers on Windows. An [`App`] is what
//! that system names a program by (a bundle, a desktop entry, a program
//! file or an app id).
//!
//! [`App`]: crate::info::App

// The Info window's tests answer with fixed apps instead.
#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod linux;
#[cfg(target_os = "macos")]
#[cfg_attr(test, allow(dead_code))]
mod macos;
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(windows)]
use windows as sys;

#[cfg_attr(test, allow(unused_imports))]
pub(crate) use sys::{apps, default_app};
