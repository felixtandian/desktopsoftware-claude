//! Utility: what is known about web browsers: which there are, how to open a new or a private window, and which of
//! them Windows opens web pages with. The table and the command lines are pure; only `installed` and `default_exe` look
//! at the registry.
use crate::util::{reg_keys, reg_text};
use windows::Win32::System::Registry::{HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// How a browser is spoken to on its command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Edge,
    /// Chrome and most that are made from it.
    Chrome,
    Opera,
    Firefox,
    SeaMonkey,
    /// Registered as a browser, but nothing is known about it.
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Kind {
    /// What the setting `search.browser` holds.
    pub id: &'static str,
    pub name: &'static str,
    /// File names of the program, in small letters.
    exes: &'static [&'static str],
    /// Part of its path, in small letters, for names that others use too. Empty: any.
    path: &'static str,
    pub family: Family,
}

const fn kind(id: &'static str, name: &'static str, exes: &'static [&'static str], path: &'static str, family: Family) -> Kind {
    Kind { id, name, exes, path, family }
}
use Family::{Chrome, Edge, Firefox, Opera, SeaMonkey};

/// Those told apart by their path come before the ones with the same file name.
pub const KINDS: &[Kind] = &[
    kind("msedge", "Microsoft Edge", &["msedge.exe"], "", Edge),
    kind("chromium", "Chromium", &["chrome.exe", "chromium.exe"], "\\chromium\\", Chrome),
    kind("cent", "Cent Browser", &["chrome.exe"], "centbrowser", Chrome),
    kind("thorium", "Thorium", &["thorium.exe", "chrome.exe"], "thorium", Chrome),
    kind("chrome", "Google Chrome", &["chrome.exe"], "", Chrome),
    kind("brave", "Brave", &["brave.exe"], "", Chrome),
    kind("vivaldi", "Vivaldi", &["vivaldi.exe"], "", Chrome),
    kind("yandex", "Yandex Browser", &["browser.exe"], "yandex", Chrome),
    kind("iridium", "Iridium", &["iridium.exe"], "", Chrome),
    kind("comet", "Comet", &["comet.exe"], "", Chrome),
    kind("opera-gx", "Opera GX", &["opera.exe", "launcher.exe"], "opera gx", Opera),
    kind("opera", "Opera", &["opera.exe"], "", Opera),
    kind("opera", "Opera", &["launcher.exe"], "opera", Opera),
    kind("firefox", "Firefox", &["firefox.exe"], "", Firefox),
    kind("librewolf", "LibreWolf", &["librewolf.exe"], "", Firefox),
    kind("waterfox", "Waterfox", &["waterfox.exe"], "", Firefox),
    kind("zen", "Zen", &["zen.exe"], "", Firefox),
    kind("floorp", "Floorp", &["floorp.exe"], "", Firefox),
    kind("mullvad", "Mullvad Browser", &["mullvadbrowser.exe"], "", Firefox),
    kind("palemoon", "Pale Moon", &["palemoon.exe"], "", Firefox),
    kind("seamonkey", "SeaMonkey", &["seamonkey.exe"], "", SeaMonkey),
];

/// What a program is, from its path.
pub fn kind_of(exe: &str) -> Option<&'static Kind> {
    let path = exe.to_lowercase().replace('/', "\\");
    let file = path.rsplit('\\').next()?;
    KINDS.iter().find(|k| k.exes.contains(&file) && path.contains(k.path))
}

/// The switch that opens a private window. Arc has none that is written down, so it is not here.
pub fn private_switch(f: Family) -> Option<&'static str> {
    match f {
        Family::Edge => Some("--inprivate"),
        Family::Chrome => Some("--incognito"),
        Family::Opera => Some("--private"),
        Family::Firefox => Some("-private-window"),
        Family::SeaMonkey => Some("-private"),
        Family::Other => None,
    }
}

/// Only an address made by us goes on a command line: `https`, and nothing that could end the argument.
pub fn safe(url: &str) -> bool {
    url.starts_with("https://") && url.len() < 2000 && url.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\\' | '^' | '|' | '<' | '>'))
}

/// The command line for a new window, with the page to show in it if there is one. An address that is not fit for a
/// command line is left out.
pub fn window_args(f: Family, url: Option<&str>) -> String {
    let url = url.filter(|u| safe(u)).map(|u| format!("\"{u}\""));
    match f {
        Family::Edge | Family::Chrome | Family::Opera => ["--new-window".into(), url.unwrap_or_default()].join(" ").trim_end().into(),
        // These want to be told what to show.
        Family::Firefox => format!("-new-window {}", url.as_deref().unwrap_or("about:newtab")),
        Family::SeaMonkey => format!("-new-window {}", url.as_deref().unwrap_or("about:blank")),
        Family::Other => url.unwrap_or_default(),
    }
}
/// The command line that shows a page in the window used last.
pub fn tab_args(url: &str) -> String {
    if safe(url) {
        format!("\"{url}\"")
    } else {
        String::new()
    }
}
/// The command line for a private window, if it is known how.
pub fn private_args(f: Family) -> Option<String> {
    private_switch(f).map(Into::into)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Browser {
    pub kind: &'static Kind,
    /// Full path of the program.
    pub exe: String,
    /// Windows opens web pages with it.
    pub default: bool,
}

/// The program in a command line of the registry: `"C:\a b\x.exe" -- "%1"`, or without the marks.
pub fn program(command: &str) -> Option<String> {
    let c = command.trim();
    let p = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => &c[..c.to_ascii_lowercase().find(".exe")? + 4],
    };
    p.to_ascii_lowercase().ends_with(".exe").then(|| p.to_string())
}

/// The path of the program Windows opens `https` addresses with.
fn default_exe() -> Option<String> {
    const HTTPS: &str = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https";
    // Newer builds of Windows write it down in a second place, and the first one may be left over or gone.
    let choice = |key: &str| reg_text(HKEY_CURRENT_USER, &format!(r"{HTTPS}\{key}"), "ProgId");
    let id = choice(r"UserChoiceLatest\ProgId").or_else(|| choice("UserChoice"))?;
    program(&reg_text(HKEY_CLASSES_ROOT, &format!(r"{id}\shell\open\command"), "")?)
}

/// What Windows lists as browsers, then what it can start by name. One of each kind.
pub fn installed() -> Vec<Browser> {
    const LIST: &str = r"SOFTWARE\Clients\StartMenuInternet";
    const WOW: &str = r"SOFTWARE\WOW6432Node\Clients\StartMenuInternet";
    const PATHS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    let mut found: Vec<String> = vec![];
    for (root, base) in [(HKEY_CURRENT_USER, LIST), (HKEY_LOCAL_MACHINE, LIST), (HKEY_LOCAL_MACHINE, WOW)] {
        for key in reg_keys(root, base) {
            found.extend(reg_text(root, &format!(r"{base}\{key}\shell\open\command"), "").and_then(|c| program(&c)));
        }
    }
    let by_name = |root: HKEY, exe: &str| reg_text(root, &format!(r"{PATHS}\{exe}"), "").and_then(|c| program(&c));
    for exe in KINDS.iter().flat_map(|k| k.exes).filter(|e| !matches!(**e, "launcher.exe" | "browser.exe")) {
        found.extend(by_name(HKEY_CURRENT_USER, exe).or_else(|| by_name(HKEY_LOCAL_MACHINE, exe)));
    }
    list(found, default_exe(), |p| std::path::Path::new(p).is_file())
}

/// One of each known kind among the paths that exist, the default one marked and first.
fn list(paths: Vec<String>, default: Option<String>, exists: impl Fn(&str) -> bool) -> Vec<Browser> {
    let default = default.and_then(|d| kind_of(&d)).map(|k| k.id);
    let mut out: Vec<Browser> = vec![];
    for exe in paths {
        let Some(kind) = kind_of(&exe) else { continue };
        if !out.iter().any(|b| b.kind.id == kind.id) && exists(&exe) {
            out.push(Browser { kind, exe, default: default == Some(kind.id) });
        }
    }
    out.sort_by_key(|b| (!b.default, b.kind.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(p: &str) -> Option<&'static str> {
        kind_of(p).map(|k| k.id)
    }
    #[test]
    fn browsers_are_told_apart_by_name_and_folder() {
        assert_eq!(id(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), Some("msedge"));
        assert_eq!(id(r"C:\Program Files\Google\Chrome\Application\CHROME.EXE"), Some("chrome"));
        assert_eq!(id(r"C:\Tools\Chromium\Application\chrome.exe"), Some("chromium"));
        assert_eq!(id(r"C:\Program Files\Opera GX\opera.exe"), Some("opera-gx"));
        assert_eq!(id(r"C:\Programs\Opera\launcher.exe"), Some("opera"));
        assert_eq!(id(r"C:\Yandex\YandexBrowser\Application\browser.exe"), Some("yandex"));
        assert_eq!(id(r"C:\Some\browser.exe"), None);
        assert_eq!(id(r"C:\Games\launcher.exe"), None);
        assert_eq!(id(r"C:\Program Files\Internet Explorer\iexplore.exe"), None);
        assert_eq!(id("firefox.exe"), Some("firefox"));
        assert!(KINDS.iter().all(|k| k.id.chars().all(|c| c.is_ascii_lowercase() || c == '-')));
    }
    #[test]
    fn each_family_has_its_own_words() {
        assert_eq!(private_switch(Family::Edge), Some("--inprivate"));
        assert_eq!(private_switch(Family::Chrome), Some("--incognito"));
        assert_eq!(private_switch(Family::Opera), Some("--private"));
        assert_eq!(private_switch(Family::Firefox), Some("-private-window"));
        assert_eq!(private_args(Family::Other), None);
        assert_eq!(window_args(Family::Chrome, None), "--new-window");
        assert_eq!(window_args(Family::Edge, Some("https://a.example/?q=x%20y")), "--new-window \"https://a.example/?q=x%20y\"");
        assert_eq!(window_args(Family::Firefox, None), "-new-window about:newtab");
    }
    #[test]
    fn nothing_typed_can_add_to_a_command_line() {
        for bad in ["https://a.example/\" --no-sandbox", "https://a.example/ --x", "file:///c:/x", "--gpu-launcher=calc", "https://a.example/\\\""] {
            assert_eq!(window_args(Family::Chrome, Some(bad)), "--new-window", "{bad}");
        }
        let words = smooth_core::config::Engine::Google.url("a \"b\" --c & | ^");
        assert!(safe(&words), "{words}");
    }
    #[test]
    fn the_program_is_read_from_a_command() {
        assert_eq!(program(r#""C:\a b\x.exe" -- "%1""#).as_deref(), Some(r"C:\a b\x.exe"));
        assert_eq!(program(r"C:\a b\x.EXE -url %1").as_deref(), Some(r"C:\a b\x.EXE"));
        assert_eq!(program("rundll32 thing"), None);
    }
    #[test]
    #[ignore = "reads the registry of the computer it runs on"]
    fn lists_the_browsers_here() {
        for b in installed() {
            println!("{} default={}", b.kind.id, b.default);
        }
    }
    #[test]
    fn one_of_each_kind_and_the_default_first() {
        let paths = [r"C:\f\firefox.exe", r"C:\e\msedge.exe", r"C:\f2\firefox.exe", r"C:\gone\brave.exe", r"C:\x\iexplore.exe"].map(String::from).to_vec();
        let v = list(paths, Some(r"C:\e\msedge.exe".into()), |p| !p.contains("gone"));
        assert_eq!(v.iter().map(|b| (b.kind.id, b.default)).collect::<Vec<_>>(), [("msedge", true), ("firefox", false)]);
    }
}
