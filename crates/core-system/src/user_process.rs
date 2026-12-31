// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Starting other programs with the signed-in user's ordinary rights.
//!
//! Children inherit the rights of their parent, so a program started by the
//! elevated app would silently run as administrator. For programs that live
//! where any process of the user can change them, that would be a way around
//! UAC. They are therefore created as children of Explorer, which always has
//! the user's ordinary rights.

use std::path::Path;

/// A program started by [`spawn`].
#[derive(Debug)]
pub struct UserProcess(imp::Child);

impl UserProcess {
    /// Waits for the program to end; its exit code, or `None` on timeout.
    pub fn wait(&self, timeout_ms: u32) -> Option<u32> {
        self.0.wait(timeout_ms)
    }
}

/// Starts `exe` without administrator rights, whether or not this process has
/// them. `args` may contain spaces, but no quotes and no backslash at the end.
pub fn spawn(exe: &Path, args: &[&str]) -> Result<UserProcess, String> {
    if !exe.is_absolute()
        || args
            .iter()
            .any(|arg| arg.contains('"') || arg.ends_with('\\'))
    {
        return Err("invalid program or arguments".to_owned());
    }
    imp::spawn(exe, args, imp::sheds_rights()).map(UserProcess)
}

/// Whether process `pid` has administrator rights it should not have: always
/// false when UAC is off, because every program has them then.
pub fn unexpectedly_elevated(pid: u32) -> bool {
    imp::unexpectedly_elevated(pid)
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::Security::{
        EqualSid, GetTokenInformation, TOKEN_ELEVATION, TOKEN_ELEVATION_TYPE, TOKEN_QUERY,
        TOKEN_USER, TokenElevation, TokenElevationType, TokenElevationTypeDefault, TokenUser,
    };
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
        DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
        GetExitCodeProcess, InitializeProcThreadAttributeList, OpenProcess, OpenProcessToken,
        PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS,
        PROCESS_CREATE_PROCESS, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
        STARTUPINFOEXW, STARTUPINFOW, UpdateProcThreadAttribute, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

    /// Closes the handle when dropped.
    #[derive(Debug)]
    struct Owned(HANDLE);

    impl Owned {
        fn new(handle: HANDLE) -> Option<Self> {
            (!handle.is_null()).then_some(Self(handle))
        }
    }

    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    #[derive(Debug)]
    pub struct Child(Owned);

    impl Child {
        pub fn wait(&self, timeout_ms: u32) -> Option<u32> {
            unsafe {
                if WaitForSingleObject(self.0.0, timeout_ms) != WAIT_OBJECT_0 {
                    return None;
                }
                let mut code = 0;
                (GetExitCodeProcess(self.0.0, &mut code) != 0).then_some(code)
            }
        }
    }

    fn token_of(process: HANDLE) -> Option<Owned> {
        let mut token = null_mut();
        let ok = unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) };
        if ok == 0 { None } else { Owned::new(token) }
    }

    fn elevated(token: &Owned) -> Option<bool> {
        let mut info = TOKEN_ELEVATION::default();
        let mut returned = 0;
        let ok = unsafe {
            GetTokenInformation(
                token.0,
                TokenElevation,
                (&raw mut info).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            )
        };
        (ok != 0).then_some(info.TokenIsElevated != 0)
    }

    /// True when the token is not one half of a UAC pair: UAC is off, or this
    /// is the built-in Administrator. There are no lesser rights to go to.
    fn has_no_counterpart(token: &Owned) -> bool {
        let mut kind: TOKEN_ELEVATION_TYPE = 0;
        let mut returned = 0;
        let ok = unsafe {
            GetTokenInformation(
                token.0,
                TokenElevationType,
                (&raw mut kind).cast(),
                size_of::<TOKEN_ELEVATION_TYPE>() as u32,
                &mut returned,
            )
        };
        ok != 0 && kind == TokenElevationTypeDefault
    }

    /// The TOKEN_USER structure, in a buffer aligned for it.
    fn user_of(token: &Owned) -> Option<Vec<u64>> {
        let mut size = 0;
        unsafe {
            GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut size);
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let ok = GetTokenInformation(
                token.0,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                size,
                &mut size,
            );
            (ok != 0).then_some(buffer)
        }
    }

    fn same_user(a: &Owned, b: &Owned) -> bool {
        let (Some(a), Some(b)) = (user_of(a), user_of(b)) else {
            return false;
        };
        unsafe {
            let a = &*a.as_ptr().cast::<TOKEN_USER>();
            let b = &*b.as_ptr().cast::<TOKEN_USER>();
            EqualSid(a.User.Sid, b.User.Sid) != 0
        }
    }

    /// Whether this process has rights that a child must not inherit.
    pub fn sheds_rights() -> bool {
        // Unknown counts as elevated: the safe assumption.
        token_of(unsafe { GetCurrentProcess() })
            .is_none_or(|token| elevated(&token).unwrap_or(true) && !has_no_counterpart(&token))
    }

    pub fn unexpectedly_elevated(pid: u32) -> bool {
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        let Some(process) = Owned::new(process) else {
            return false;
        };
        match token_of(process.0) {
            Some(token) => elevated(&token) == Some(true) && !has_no_counterpart(&token),
            // Windows refuses this question only about processes above us.
            None => true,
        }
    }

    /// Explorer, with the right to create children for it.
    fn explorer() -> Result<Owned, String> {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(GetShellWindow(), &mut pid);
            if pid == 0 {
                return Err("Windows Explorer isn't running".to_owned());
            }
            Owned::new(OpenProcess(
                PROCESS_CREATE_PROCESS | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            ))
            .ok_or_else(last_error)
        }
    }

    fn last_error() -> String {
        std::io::Error::last_os_error().to_string()
    }

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain([0]).collect()
    }

    pub fn spawn(exe: &Path, args: &[&str], from_explorer: bool) -> Result<Child, String> {
        let program = wide(exe.as_os_str());
        let mut line = std::ffi::OsString::from("\"");
        line.push(exe);
        line.push("\"");
        for arg in args {
            let quote = if arg.contains(' ') { "\"" } else { "" };
            line.push(" ");
            line.push(quote);
            line.push(arg);
            line.push(quote);
        }
        let mut line = wide(&line);
        let folder = wide(exe.parent().unwrap_or(exe).as_os_str());
        let flags = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;

        // Programs of the package see the same settings only as part of it.
        if core_model::STORE
            && !from_explorer
            && let Ok(child) = within_package(&program, &mut line.clone(), flags, &folder)
        {
            return Ok(child);
        }
        if !from_explorer {
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                ..Default::default()
            };
            return create(&program, &mut line, flags, null(), &folder, &startup);
        }

        let parent = explorer()?;
        let parent_token = token_of(parent.0).ok_or_else(last_error)?;
        let own_token = token_of(unsafe { GetCurrentProcess() }).ok_or_else(last_error)?;
        if elevated(&parent_token) != Some(false) {
            return Err("Windows Explorer itself runs as administrator".to_owned());
        }
        // Folders and settings would belong to somebody else otherwise.
        if !same_user(&parent_token, &own_token) {
            return Err(
                "the app runs as a different user than the desktop; start it normally first"
                    .to_owned(),
            );
        }
        unsafe {
            let mut environment = null_mut();
            if CreateEnvironmentBlock(&mut environment, parent_token.0, 0) == 0 {
                return Err(last_error());
            }
            let mut size = 0;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
            let mut buffer = vec![0u64; size.div_ceil(8)];
            let list = buffer.as_mut_ptr().cast();
            let ready = InitializeProcThreadAttributeList(list, 1, 0, &mut size) != 0;
            let result = if ready
                && UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                    (&raw const parent.0).cast(),
                    size_of::<HANDLE>(),
                    null_mut(),
                    null(),
                ) != 0
            {
                let mut startup = STARTUPINFOEXW::default();
                startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
                startup.lpAttributeList = list;
                create(
                    &program,
                    &mut line,
                    flags | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                    environment,
                    &folder,
                    &startup.StartupInfo,
                )
            } else {
                Err(last_error())
            };
            if ready {
                DeleteProcThreadAttributeList(list);
            }
            DestroyEnvironmentBlock(environment);
            result
        }
    }

    /// Starts a program of the package so that it belongs to the package too.
    fn within_package(
        program: &[u16],
        line: &mut [u16],
        flags: u32,
        folder: &[u16],
    ) -> Result<Child, String> {
        /// PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_OVERRIDE
        static STAY: u32 = 4;
        unsafe {
            let mut size = 0;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
            let mut buffer = vec![0u64; size.div_ceil(8)];
            let list = buffer.as_mut_ptr().cast();
            if InitializeProcThreadAttributeList(list, 1, 0, &mut size) == 0 {
                return Err(last_error());
            }
            let told = UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY as usize,
                (&raw const STAY).cast(),
                size_of::<u32>(),
                null_mut(),
                null(),
            ) != 0;
            let result = if told {
                let mut startup = STARTUPINFOEXW::default();
                startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
                startup.lpAttributeList = list;
                create(
                    program,
                    line,
                    flags | EXTENDED_STARTUPINFO_PRESENT,
                    null(),
                    folder,
                    &startup.StartupInfo,
                )
            } else {
                Err(last_error())
            };
            DeleteProcThreadAttributeList(list);
            result
        }
    }

    /// `startup` may be the first field of a STARTUPINFOEXW.
    fn create(
        program: &[u16],
        line: &mut [u16],
        flags: u32,
        environment: *const core::ffi::c_void,
        folder: &[u16],
        startup: *const STARTUPINFOW,
    ) -> Result<Child, String> {
        let mut info = PROCESS_INFORMATION::default();
        let ok = unsafe {
            CreateProcessW(
                program.as_ptr(),
                line.as_mut_ptr(),
                null(),
                null(),
                0,
                flags,
                environment,
                folder.as_ptr(),
                startup,
                &mut info,
            )
        };
        if ok == 0 {
            return Err(last_error());
        }
        drop(Owned::new(info.hThread));
        Owned::new(info.hProcess).map(Child).ok_or_else(last_error)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn cmd() -> std::path::PathBuf {
            std::path::PathBuf::from(std::env::var("SystemRoot").unwrap()).join(r"System32\cmd.exe")
        }

        #[test]
        fn runs_a_program_and_reports_its_exit_code() {
            let child = spawn(&cmd(), &["/c", "exit", "7"], false).unwrap();
            assert_eq!(child.wait(20_000), Some(7));
        }

        #[test]
        fn explorer_can_be_the_parent() {
            // Needs a desktop, and an Explorer with ordinary rights.
            let ordinary = explorer()
                .ok()
                .and_then(|process| token_of(process.0))
                .and_then(|token| elevated(&token))
                == Some(false);
            if !ordinary {
                eprintln!("skipped: no Explorer with ordinary rights here");
                return;
            }
            let child = spawn(&cmd(), &["/c", "exit", "7"], true).unwrap();
            assert_eq!(child.wait(20_000), Some(7));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    #[derive(Debug)]
    pub struct Child;

    impl Child {
        pub fn wait(&self, _timeout_ms: u32) -> Option<u32> {
            None
        }
    }

    pub fn sheds_rights() -> bool {
        false
    }

    pub fn unexpectedly_elevated(_pid: u32) -> bool {
        false
    }

    pub fn spawn(_exe: &Path, _args: &[&str], _from_explorer: bool) -> Result<Child, String> {
        Err("only supported on Windows".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_relative_programs_and_arguments_that_break_quoting() {
        assert!(spawn(Path::new("cmd.exe"), &[]).is_err());
        let absolute = std::env::current_exe().unwrap();
        assert!(spawn(&absolute, &[r"C:\a b\"]).is_err());
        assert!(spawn(&absolute, &["\"x\""]).is_err());
    }

    #[test]
    fn this_test_is_not_unexpectedly_elevated_unless_run_so() {
        assert_eq!(
            unexpectedly_elevated(std::process::id()),
            imp::sheds_rights()
        );
    }
}
