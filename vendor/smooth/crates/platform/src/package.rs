//! Utility: what the edition of the Microsoft Store does differently, because it runs from a package. Windows itself keeps the list
//! of what starts at sign-in, and what is written to AppData and the registry stays private to the app. A program started from here
//! would inherit that and lose its new files when the app is removed, so others are started by Explorer. The app does the same in
//! `crates/core-system/src/package.rs`, which this is made from.
use std::path::PathBuf;
use std::sync::LazyLock;
use windows::core::{Interface, Result, BSTR, HSTRING, PWSTR};
use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const STORE: bool = match option_env!("UTILITY_EDITION") {
    Some(e) => matches!(e.as_bytes(), b"store"),
    None => false,
};
/// The name of the entry in `crates/app/msix/AppxManifest.xml`.
const ENTRY: &str = "Widgets";

/// The folder of this package for settings. Everybody can see it, unlike what is written elsewhere in AppData, and it goes when the
/// app is removed.
pub fn folder() -> Option<PathBuf> {
    static FOLDER: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
        let mut size = 128;
        let mut name = [0; 128];
        unsafe { GetCurrentPackageFamilyName(&mut size, Some(PWSTR(name.as_mut_ptr()))) }.ok().ok()?;
        // The end is counted.
        let family = String::from_utf16(name.get(..(size as usize).checked_sub(1)?)?).ok()?;
        Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages").join(family).join("LocalState"))
    });
    FOLDER.clone().filter(|_| STORE)
}

/// On a thread of its own: these wait for others.
fn apart<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(work).join().unwrap_or_else(|_| Err(windows::Win32::Foundation::E_FAIL.into()))
}
fn task() -> Result<StartupTask> {
    StartupTask::GetAsync(&HSTRING::from(ENTRY))?.join()
}
fn on(s: StartupTaskState) -> bool {
    matches!(s, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy)
}
/// Whether Windows starts the widgets at sign-in.
pub fn starts() -> bool {
    apart(|| task()?.State()).is_ok_and(on)
}
/// `false`: Windows does not allow it, or the user has turned it off there and has to turn it on there as well.
pub fn set_starts(wanted: bool) -> Result<bool> {
    apart(move || {
        let t = task()?;
        if wanted {
            return t.RequestEnableAsync()?.join().map(on);
        }
        t.Disable().map(|()| true)
    })
}
/// Whether Windows has started this process at sign-in.
pub fn started_at_sign_in() -> bool {
    apart(|| AppInstance::GetActivatedEventArgs()?.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask)
}

/// Have Explorer open something, as a double click does.
pub fn outside(target: &str, args: &str, dir: &str, verb: &str) -> Result<()> {
    let (target, args, dir, verb) = (target.to_string(), args.to_string(), dir.to_string(), verb.to_string());
    apart(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut window = 0;
        let desktop = all.FindWindowSW(&VARIANT::from(0), &VARIANT::default(), SWC_DESKTOP, &mut window, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let background: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = background.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        // Otherwise the new window stays behind others.
        let mut explorer = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut explorer));
        let _ = AllowSetForegroundWindow(explorer);
        shell.ShellExecute(&BSTR::from(target.as_str()), &VARIANT::from(args.as_str()), &VARIANT::from(dir.as_str()), &VARIANT::from(verb.as_str()), &VARIANT::from(SW_SHOWNORMAL.0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests run without a package. Every question gets an answer all the same.
    #[test]
    fn without_a_package_nothing_starts_and_nothing_breaks() {
        assert!(!starts() && !started_at_sign_in());
        assert!(set_starts(true).is_err());
        assert_eq!(folder(), None);
    }

    /// Explorer does it, so it needs a desktop. The script has no window.
    #[test]
    #[ignore]
    fn explorer_opens_what_it_is_told() {
        let dir = std::env::temp_dir().join(format!("utility outside {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (script, done) = (dir.join("a script.vbs"), dir.join("done.txt"));
        std::fs::write(&script, "CreateObject(\"Scripting.FileSystemObject\").CreateTextFile(WScript.Arguments(0)).Close").unwrap();
        outside("wscript.exe", &format!("//B \"{}\" \"{}\"", script.display(), done.display()), "", "open").unwrap();
        for _ in 0..50 {
            if done.is_file() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let there = done.is_file();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(there);
    }
}
