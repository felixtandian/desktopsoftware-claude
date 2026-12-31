// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! What the edition of the Microsoft Store does differently, because it runs
//! from a package: Windows itself keeps the list of what starts at sign-in,
//! and what the app writes to AppData and the registry stays private to it.
//! A program started from here would inherit that, and lose its new files when
//! the app is removed, so others are started by Explorer. See
//! `docs/microsoft-store.md`; `vendor/smooth/crates/platform/src/package.rs`
//! does the same for the widgets.

/// Names of the two entries in `crates/app/msix/AppxManifest.xml`.
pub const APP: &str = "App";
pub const WIDGETS: &str = "Widgets";

/// The folder of this package for settings. Everybody can see it, unlike what is
/// written elsewhere in AppData, and it goes when the app is removed. `None`
/// outside of a package.
pub fn folder() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        let packages = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages");
        Some(packages.join(imp::family()?).join("LocalState"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether Windows starts this at sign-in. `None`: it is off, and nobody has
/// said no to it. `Some(false)`: the user has turned it off in Windows.
pub fn starts(entry: &'static str) -> Option<bool> {
    #[cfg(windows)]
    {
        imp::on_its_own(move || imp::starts(entry)).unwrap_or(None)
    }
    #[cfg(not(windows))]
    {
        let _ = entry;
        None
    }
}

/// Turns that on or off.
pub fn set_starts(entry: &'static str, on: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::on_its_own(move || imp::set_starts(entry, on))
            .unwrap_or_else(|| Err("Windows gave no answer".to_owned()))
    }
    #[cfg(not(windows))]
    {
        let _ = (entry, on);
        Err("only supported on Windows".to_owned())
    }
}

/// Whether Windows has started this process at sign-in.
pub fn started_at_sign_in() -> bool {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        static ANSWER: OnceLock<bool> = OnceLock::new();
        *ANSWER.get_or_init(|| imp::on_its_own(imp::started_at_sign_in).unwrap_or(false))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Has Explorer open `target` with `arguments`, as a double click does.
#[cfg(windows)]
pub fn open_outside(target: &str, arguments: &str) -> Result<(), String> {
    let (target, arguments) = (target.to_owned(), arguments.to_owned());
    imp::on_its_own(move || imp::open_outside(&target, &arguments))
        .unwrap_or_else(|| Err("Windows Explorer gave no answer".to_owned()))
}

#[cfg(windows)]
mod imp {
    use windows::ApplicationModel::Activation::ActivationKind;
    use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
    use windows::Win32::System::Com::{
        CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IDispatch,
        IServiceProvider,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows, SID_STopLevelBrowser,
        SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, GetShellWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
    };
    use windows::core::{BSTR, HSTRING, Interface, PWSTR};

    /// On a thread of its own: these wait for others, and the caller may be
    /// the one that paints the window.
    pub fn on_its_own<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        std::thread::spawn(work).join().ok()
    }

    /// Which package this is, without its version.
    pub fn family() -> Option<String> {
        let mut size = 128;
        let mut name = [0; 128];
        // SAFETY: the buffer is as long as said.
        unsafe { GetCurrentPackageFamilyName(&mut size, Some(PWSTR(name.as_mut_ptr()))) }
            .ok()
            .ok()?;
        // The end is counted.
        String::from_utf16(name.get(..(size as usize).checked_sub(1)?)?).ok()
    }

    fn task(entry: &str) -> windows::core::Result<StartupTask> {
        StartupTask::GetAsync(&HSTRING::from(entry))?.join()
    }

    pub fn starts(entry: &str) -> Option<bool> {
        match task(entry).and_then(|task| task.State()).ok()? {
            StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Some(true),
            StartupTaskState::DisabledByUser | StartupTaskState::DisabledByPolicy => Some(false),
            _ => None,
        }
    }

    pub fn set_starts(entry: &str, on: bool) -> Result<(), String> {
        let task = task(entry).map_err(|error| error.message())?;
        if !on {
            return task.Disable().map_err(|error| error.message());
        }
        let state = task
            .RequestEnableAsync()
            .and_then(|asked| asked.join())
            .map_err(|error| error.message())?;
        match state {
            StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Ok(()),
            // Nothing but the user can take that back.
            StartupTaskState::DisabledByUser => Err(
                "It is turned off in Windows. Turn it on under Settings, Apps, Startup".to_owned(),
            ),
            _ => Err("Windows does not allow it on this PC".to_owned()),
        }
    }

    pub fn started_at_sign_in() -> bool {
        AppInstance::GetActivatedEventArgs()
            .and_then(|how| how.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
    }

    pub fn open_outside(target: &str, arguments: &str) -> Result<(), String> {
        let open = || -> windows::core::Result<()> {
            // SAFETY: plain calls of COM objects, which live as long as they
            // are used; the thread ends right after.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let all: IShellWindows =
                    CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
                let mut window = 0;
                let desktop = all.FindWindowSW(
                    &VARIANT::from(0),
                    &VARIANT::default(),
                    SWC_DESKTOP,
                    &mut window,
                    SWFO_NEEDDISPATCH,
                )?;
                let browser: IShellBrowser = desktop
                    .cast::<IServiceProvider>()?
                    .QueryService(&SID_STopLevelBrowser)?;
                let background: IDispatch = browser
                    .QueryActiveShellView()?
                    .GetItemObject(SVGIO_BACKGROUND)?;
                let shell: IShellDispatch2 = background
                    .cast::<IShellFolderViewDual>()?
                    .Application()?
                    .cast()?;
                // Otherwise the new window stays behind ours.
                let mut explorer = 0;
                GetWindowThreadProcessId(GetShellWindow(), Some(&mut explorer));
                let _ = AllowSetForegroundWindow(explorer);
                shell.ShellExecute(
                    &BSTR::from(target),
                    &VARIANT::from(arguments),
                    &VARIANT::default(),
                    &VARIANT::from("open"),
                    &VARIANT::from(SW_SHOWNORMAL.0),
                )
            }
        };
        open().map_err(|error| error.message())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Tests run without a package. Every question gets an answer all the same.
    #[test]
    fn without_a_package_nothing_starts_and_nothing_breaks() {
        assert_eq!(starts(APP), None);
        assert!(set_starts(WIDGETS, true).is_err());
        assert!(!started_at_sign_in());
        assert_eq!(folder(), None);
    }

    #[test]
    fn the_package_knows_the_same_names() {
        // Not everybody who builds the app has the files of the package.
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/msix/AppxManifest.xml");
        let Ok(manifest) = std::fs::read_to_string(path) else {
            return;
        };
        for entry in [APP, WIDGETS] {
            assert!(manifest.contains(&format!("TaskId=\"{entry}\" Enabled=\"false\"")));
        }
    }

    /// Explorer does it, so it needs a desktop. The script has no window.
    #[test]
    #[ignore]
    fn explorer_opens_what_it_is_told() {
        let dir = std::env::temp_dir().join(format!("utility outside {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (script, done) = (dir.join("a script.vbs"), dir.join("done.txt"));
        std::fs::write(&script, "CreateObject(\"Scripting.FileSystemObject\").CreateTextFile(WScript.Arguments(0)).Close").unwrap();
        open_outside(
            "wscript.exe",
            &format!("//B \"{}\" \"{}\"", script.display(), done.display()),
        )
        .unwrap();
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
