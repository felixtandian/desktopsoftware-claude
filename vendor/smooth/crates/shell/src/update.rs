//! Utility: updating is up to the app this program comes with. What the original has for fetching a new version and
//! putting it in its own place is not in here, so there is nothing that could do it.
use crate::jobs::{Link, Msg};
use smooth_core::release::{self, Release, REPO};
use smooth_platform::util::thread;
use smooth_platform::web;
use std::path::{Path, PathBuf};

/// Utility: this copy is part of Windows All-in-One Utility and gets new versions with it. Fetching one
/// from here would put the original in its place, so it neither looks nor fetches.
pub const ON: bool = false;
/// Utility: what the program is called that this copy belongs to. The edition of the Microsoft Store has a name of its own.
pub const PART_OF: &str = match option_env!("UTILITY_EDITION") {
    Some(e) if matches!(e.as_bytes(), b"store") => "Desktop Utility & Widgets",
    _ => "Windows All-in-One Utility",
};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    clean_beside(&exe());
}
pub fn clean_beside(exe: &Path) {
    for f in [new(exe), old(exe)] {
        let _ = std::fs::remove_file(f);
    }
}

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        let path = format!("repos/{REPO}/releases/latest");
        let text = match web::get(&format!("https://api.github.com/{path}")) {
            Err(e) if web::missing(&e) => Ok(None),
            r => r.map(Some),
        };
        link.send(Msg::Release(match text {
            Ok(t) => t.and_then(|t| release::read(&t)).map_or(Answer::Nothing, Answer::Newest),
            Err(_) => Answer::Silence,
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\smooth.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\smooth.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
}
