//! "Open With" on macOS: the apps `NSWorkspace` offers for a file.

use crate::info::App;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};
use std::path::{Path, PathBuf};

fn url(path: &Path) -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

fn path_of(u: &NSURL) -> Option<PathBuf> {
    u.path().map(|p| PathBuf::from(p.to_string()))
}

pub fn default_app(path: &Path) -> Option<App> {
    objc2::rc::autoreleasepool(|_| {
        let ws = NSWorkspace::sharedWorkspace();
        let app = ws.URLForApplicationToOpenURL(&url(path))?;
        path_of(&app).map(App::at)
    })
}

pub fn apps(path: &Path) -> Vec<App> {
    objc2::rc::autoreleasepool(|_| {
        let ws = NSWorkspace::sharedWorkspace();
        let list = ws.URLsForApplicationsToOpenURL(&url(path));
        let mut out: Vec<App> = list
            .iter()
            .filter_map(|u| path_of(&u))
            .map(App::at)
            .collect();
        out.sort_by(|a, b| util::natural_cmp(&a.name, &b.name));
        out.dedup_by(|a, b| a.path == b.path);
        out
    })
}

use crate::util;
