//! Utility: shortcuts that were dropped from the desktop into a folder of the widgets. As on a phone they are in one place only:
//! they leave the desktop and wait in a folder of ours. Whoever takes one out of its folder, removes the folder, switches the
//! cards off or uninstalls finds it on the desktop again. Only shortcuts are ever moved, never a file or a folder.
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::*;

fn store() -> PathBuf {
    // A package is removed with all of its folders, and nobody is asked first. So they wait where they stay.
    if crate::package::folder().is_some() {
        if let Some(home) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(home).join("Desktop Utility").join("Desktop shortcuts");
        }
    }
    crate::util::data_dir().join("desktop-shortcuts")
}
fn desktop() -> Option<PathBuf> {
    let p = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) }.ok()?;
    Some(PathBuf::from(crate::util::take(p)))
}
fn is_shortcut(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url"))
}
fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(b.to_string_lossy().trim_end_matches('\\'))
}
/// A name nothing has there yet.
fn place(dir: &Path, name: &Path) -> Option<PathBuf> {
    let (stem, ext) = (name.file_stem()?.to_string_lossy().into_owned(), name.extension()?.to_string_lossy().into_owned());
    (1..100).map(|n| dir.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") })).find(|p| !p.exists())
}
fn go(from: &Path, to: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(to).ok()?;
    let there = place(to, Path::new(from.file_name()?))?;
    // Within one drive this is a move and nothing can get lost on the way. The desktop may be on another one.
    if std::fs::rename(from, &there).is_err() {
        std::fs::copy(from, &there).ok()?;
        if std::fs::remove_file(from).is_err() {
            let _ = std::fs::remove_file(&there);
            return None;
        }
    }
    told(from, &there);
    Some(there)
}
/// Explorer looks at its folders now and then. Told of it, the icon on the desktop is gone, or there, at once.
fn told(from: &Path, to: &Path) {
    let path = |p: &Path| windows::core::HSTRING::from(p.as_os_str());
    unsafe {
        for (what, p) in [(SHCNE_DELETE, path(from)), (SHCNE_CREATE, path(to))] {
            SHChangeNotify(what, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(p.as_ptr() as _), None);
        }
    }
}

fn wishes() -> PathBuf {
    crate::util::data_dir().join("folder-wishes")
}
/// The menu of Windows has been used on this shortcut: a note for the running copy, which makes a folder of all it finds. For
/// several of them at once Windows starts a program for each.
pub fn wish(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if !(is_shortcut(p) && p.is_absolute() && p.is_file()) {
        return None;
    }
    std::fs::create_dir_all(wishes()).ok()?;
    let note = wishes().join(format!("{}.txt", std::process::id()));
    std::fs::write(&note, path).ok().map(|()| note)
}
pub fn wished() -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for f in std::fs::read_dir(wishes()).into_iter().flatten().flatten().map(|f| f.path()) {
        all.extend(std::fs::read_to_string(&f).ok().filter(|p| is_shortcut(Path::new(p)) && Path::new(p).is_file()));
        let _ = std::fs::remove_file(f);
    }
    all.sort();
    all.dedup();
    all
}

/// Is this one of those that wait here?
pub fn kept(path: &str) -> bool {
    Path::new(path).parent().is_some_and(|p| same(p, &store()))
}
/// Take a shortcut from the desktop of the user. Where it is then; `None` if it is none, or stays where it is.
pub fn take_in(path: &str) -> Option<String> {
    take_from(&desktop()?, &store(), Path::new(path))
}
fn take_from(desk: &Path, store: &Path, p: &Path) -> Option<String> {
    let ours = is_shortcut(p) && p.is_file() && p.parent().is_some_and(|d| same(d, desk));
    ours.then(|| go(p, store)).flatten().map(|p| p.to_string_lossy().into_owned())
}
/// Bring everything in line with the folders there are now. `held`: all that is in them. `on`: they can be seen.
pub fn settle(on: bool, held: &[String]) {
    if let Some(d) = desktop() {
        settle_in(&d, &store(), on, held);
    }
}
fn settle_in(desk: &Path, store: &Path, on: bool, held: &[String]) {
    let held = |p: &Path| held.iter().any(|h| same(Path::new(h), p));
    for f in std::fs::read_dir(store).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| is_shortcut(p)) {
        if !on || !held(&f) {
            go(&f, desk);
        }
    }
}
/// The folders can be seen again: what is in them and lies on the desktop goes back into them.
pub fn gather(held: &[String]) {
    if let Some(d) = desktop() {
        gather_in(&d, &store(), held);
    }
}
fn gather_in(desk: &Path, store: &Path, held: &[String]) {
    for h in held.iter().map(Path::new).filter(|h| h.parent().is_some_and(|p| same(p, store)) && !h.exists()) {
        if let Some(name) = h.file_name() {
            let there = desk.join(name);
            if there.is_file() && std::fs::create_dir_all(store).is_ok() && std::fs::rename(&there, h).is_ok() {
                told(&there, h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_in_one_place_and_always_comes_back() {
        let root = std::env::temp_dir().join(format!("smooth-deskfolders-{}", std::process::id()));
        let (desk, store) = (root.join("Desktop"), root.join("store"));
        std::fs::create_dir_all(desk.join("Sub")).unwrap();
        let put = |p: PathBuf| std::fs::write(&p, p.to_string_lossy().as_bytes()).unwrap();
        ["Game.lnk", "Site.url", "letter.docx", "Sub\\Other.lnk"].iter().for_each(|n| put(desk.join(n)));
        let take = |n: &str| take_from(&desk, &store, &desk.join(n));
        assert_eq!([take("letter.docx"), take("Sub\\Other.lnk"), take("nothing.lnk")], [None, None, None], "only shortcuts right on the desktop");
        assert!(desk.join("letter.docx").is_file());
        let (game, site) = (take("Game.lnk").unwrap(), take("Site.url").unwrap());
        assert!(!desk.join("Game.lnk").exists() && Path::new(&game).is_file());
        // A second one of that name does not replace the first.
        put(desk.join("Game.lnk"));
        let second = take("Game.lnk").unwrap();
        assert!(second.ends_with("Game (2).lnk") && Path::new(&game).is_file());

        settle_in(&desk, &store, true, &[game.clone(), site.clone()]);
        assert!(desk.join("Game (2).lnk").is_file(), "taken out of its folder");
        assert!(Path::new(&game).is_file() && Path::new(&site).is_file());
        settle_in(&desk, &store, false, &[game.clone(), site.clone()]);
        assert!(desk.join("Game.lnk").is_file() && desk.join("Site.url").is_file(), "the folders are switched off");
        gather_in(&desk, &store, &[game.clone(), site.clone(), r"C:\elsewhere\x.lnk".into()]);
        assert!(Path::new(&game).is_file() && !desk.join("Game.lnk").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
