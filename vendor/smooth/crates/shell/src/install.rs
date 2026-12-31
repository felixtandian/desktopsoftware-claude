//! Everything written outside the data folder: starting with Windows, and the connection to
//! Claude Code. All of it belongs to the current user and can be undone.
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::APP;
use smooth_platform::{package, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows::core::{Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    if package::STORE {
        return package::starts();
    }
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    if package::STORE {
        return match package::set_starts(on)? {
            true => Ok(()),
            false => Err(wrong(tr("It is turned off in Windows. Turn it on under Settings, Apps, Startup"))),
        };
    }
    if on {
        util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &at_sign_in())
    } else {
        // Utility: kept and marked, as Task Manager does. The app only sets it up for those who never said no.
        util::reg_set_bytes(HKEY_CURRENT_USER, APPROVED, APP, &[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    }
}
/// Utility: what Windows runs at sign-in.
pub const SIGN_IN: &str = "--signin";
fn at_sign_in() -> String {
    format!("\"{}\" {SIGN_IN}", exe().display())
}
/// Utility: there while the user has turned it off, so that it does not come back at the next sign-in.
fn off_note() -> PathBuf {
    util::data_dir().join("turned-off.txt")
}
pub fn turned_off() -> bool {
    off_note().exists()
}
pub fn note_off(off: bool) {
    let _ = if off { std::fs::write(off_note(), "") } else { std::fs::remove_file(off_note()) };
}
/// Utility: there once the app has set the entry up. If the entry is gone then, the user has removed it.
fn set_up_note() -> PathBuf {
    util::data_dir().join("starts-with-windows.txt")
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}

/// Utility: take back all of the above, before the app this copy belongs to is removed.
pub fn forget() -> Done {
    // Without the switch it is from before 1.5.2.
    let ours = [at_sign_in(), format!("\"{}\"", exe().display())];
    if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|line| ours.iter().any(|o| line.eq_ignore_ascii_case(o))) {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    }
    let _ = std::fs::remove_file(set_up_note());
    claude_undo().map_err(wrong)?;
    // Both were only there to give the status line back.
    for f in [earlier_line(), before_us(&claude_settings())] {
        let _ = std::fs::remove_file(f);
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), &HSTRING::from(smooth_core::NAME), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Smooth first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-smooth")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of Smooth that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of Smooth a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::copy;
    use std::path::Path;

    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/smooth.exe --claude-statusline"), Some(Path::new("C:/Apps/smooth.exe")));
        assert_eq!(copy("\"C:/My Apps/smooth.exe\" --claude-statusline"), Some(Path::new("C:/My Apps/smooth.exe")));
        for own in [
            "bash -c 'C:/Apps/smooth.exe --claude-statusline | head -1'",
            "& \"C:/Apps/smooth.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/smooth.exe --claude-statusline",
            "~/smooth.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
