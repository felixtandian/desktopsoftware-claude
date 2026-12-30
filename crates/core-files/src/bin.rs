// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0
//
// The way of recycling by renaming, and the checks before it, are adapted from
// RustyFiles (crates/rf-win/src/fastrecycle.rs and organize.rs),
// https://github.com/gelenmedya/rustyfiles, Copyright (c) 2026 Özer Güzel,
// used under the MIT license (see THIRD_PARTY_NOTICES.md).

//! Sends items to the Recycle Bin with one rename each.
//!
//! Windows' own engine handles a folder file by file, which takes long for
//! many small files. On an NTFS drive the bin is a folder,
//! `X:\$Recycle.Bin\<SID>`: a recycled item is the item itself, renamed to
//! `$R<six characters><extension>`, next to a small `$I<same>` file that says
//! where it came from, when, and how big it is. Explorer lists, restores and
//! empties such items like any others.
//!
//! This way is taken only where nothing can go differently than with Windows'
//! engine. Everything else is returned to the caller, which hands it to the
//! engine: other drives, a bin that is switched off, missing, too small or not
//! made by Windows, links, system folders, files in use, and files whose
//! content is only in the cloud (the rename would download them first).

use std::path::{Path, PathBuf};

use crate::FileError;

/// What became of one item.
pub struct Recycled {
    pub path: PathBuf,
    pub result: Result<(), FileError>,
}

/// Moves `paths` to the Recycle Bin: by renaming where that is sure, else with
/// Windows' engine. Never deletes for good. `progress` hears how many are done.
pub fn recycle_many(paths: &[PathBuf], progress: &mut dyn FnMut(usize)) -> Vec<Recycled> {
    let mut done = Vec::with_capacity(paths.len());
    let mut allowed = Vec::with_capacity(paths.len());
    for path in paths {
        if crate::is_protected_system_path(path) {
            done.push(Recycled {
                path: path.clone(),
                result: Err(FileError::Io {
                    path: path.display().to_string(),
                    message: "this is a protected Windows system or user profile folder".to_owned(),
                }),
            });
        } else {
            allowed.push(path.clone());
        }
    }
    let mut rest = Vec::new();
    #[cfg(windows)]
    for group in windows_way::by_drive(&allowed) {
        let before = done.len();
        let left = windows_way::rename_into_bin(&group, &mut |path| {
            done.push(Recycled {
                path: path.to_path_buf(),
                result: Ok(()),
            });
            if (done.len() - before).is_multiple_of(16) {
                progress(done.len());
            }
        });
        rest.extend(left);
    }
    #[cfg(not(windows))]
    rest.extend(allowed);
    progress(done.len());
    for path in rest {
        let result = crate::recycle_with_windows(&path);
        done.push(Recycled { path, result });
        progress(done.len());
    }
    done
}

/// Whether Windows would read this path as another one: it drops a dot or a
/// space at the end of a name, so `Studio Inc.` would mean `Studio Inc`.
pub(crate) fn name_is_changed_by_windows(path: &Path) -> bool {
    path.components().any(|part| match part {
        std::path::Component::Normal(name) => {
            let name = name.to_string_lossy();
            name.ends_with('.') || name.ends_with(' ')
        }
        _ => false,
    })
}

#[cfg(windows)]
mod windows_way {
    use std::collections::BTreeMap;
    use std::fs::Metadata;
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use std::path::{Path, PathBuf};

    use rayon::prelude::*;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use windows::Win32::Security::{
        GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, TOKEN_QUERY,
        TOKEN_USER, TokenUser,
    };
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
        GetVolumeNameForVolumeMountPointW, MOVE_FILE_FLAGS, MoveFileExW,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
    };
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::{PCWSTR, PWSTR};

    const SYSTEM: u32 = 0x4;
    const REPARSE_POINT: u32 = 0x400;
    /// Offline, or recalled when it is opened or read.
    const ONLY_IN_THE_CLOUD: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
    const DRIVE_FIXED: u32 = 3;

    fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    /// The path as it is written, also a long one or one ending with a dot.
    fn exact(path: &Path) -> PathBuf {
        let text = path.to_string_lossy();
        if text.starts_with(r"\\") {
            return path.to_path_buf();
        }
        let mut name = std::ffi::OsString::from(r"\\?\");
        name.push(path.as_os_str());
        PathBuf::from(name)
    }

    /// `X:\` of a plain path on a drive letter; nothing for a share or a
    /// path that has to be worked out first.
    fn drive_root(path: &Path) -> Option<String> {
        let text = path.to_str()?;
        let plain = text.strip_prefix(r"\\?\").unwrap_or(text);
        let bytes = plain.as_bytes();
        let is_drive = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == br":\";
        let clear =
            !plain.contains('/') && !plain.split('\\').any(|part| part == "." || part == "..");
        (is_drive && clear).then(|| format!("{}:\\", bytes[0].to_ascii_uppercase() as char))
    }

    /// The paths of each drive; those of no drive come last, together.
    pub fn by_drive(paths: &[PathBuf]) -> Vec<Vec<PathBuf>> {
        let mut groups: BTreeMap<(bool, String), Vec<PathBuf>> = BTreeMap::new();
        for path in paths {
            let root = drive_root(path);
            groups
                .entry((root.is_none(), root.unwrap_or_default()))
                .or_default()
                .push(path.clone());
        }
        groups.into_values().collect()
    }

    /// Renames what it can of `paths` (all on one drive) into that drive's
    /// bin, says so for each, and returns the others untouched.
    pub fn rename_into_bin(paths: &[PathBuf], done: &mut dyn FnMut(&Path)) -> Vec<PathBuf> {
        let Some(bin) = paths
            .first()
            .and_then(|path| drive_root(path))
            .and_then(|root| Bin::open(&root))
        else {
            return paths.to_vec();
        };
        let measured: Vec<Option<u64>> = paths.par_iter().map(|path| bin.may_take(path)).collect();
        let wanted: u64 = measured.iter().flatten().sum();
        // When it would overflow, Windows decides what has to go.
        if measured.iter().all(Option::is_none) || !bin.has_room_for(wanted) {
            return paths.to_vec();
        }

        // SAFETY: only returns a value.
        let now = unsafe { GetSystemTimeAsFileTime() };
        let now = (u64::from(now.dwHighDateTime) << 32) | u64::from(now.dwLowDateTime);
        let mut seed = now ^ u64::from(std::process::id()).rotate_left(32);
        let mut rest = Vec::new();
        let mut moved = Vec::new();
        // One after another on purpose: they all go into the same folder, and
        // several threads there made 2000 files take 5 (two) to 13 seconds
        // (four) in place of 2.
        for (path, size) in paths.iter().zip(measured) {
            match size.and_then(|size| bin.take(path, size, now, &mut seed)) {
                Some(is_dir) => {
                    moved.push((path, is_dir));
                    done(path);
                }
                None => rest.push(path.clone()),
            }
        }
        if !moved.is_empty() {
            tell_folders(&moved);
            tell_bin();
        }
        rest
    }

    /// This user's bin on one drive.
    struct Bin {
        dir: PathBuf,
        /// Lower case, to know what lies in a bin already.
        all_bins: String,
        limit: u64,
    }

    impl Bin {
        /// Nothing when this drive's bin is not one that is sure.
        fn open(root: &str) -> Option<Self> {
            let sid = current_sid()?;
            if !is_fixed_ntfs(root) {
                return None;
            }
            let limit = bin_limit(root)?;
            let top = PathBuf::from(format!("{root}$Recycle.Bin"));
            let dir = top.join(&sid);
            // It has to be the folder Windows made. Another user could have
            // put a link, or a folder of their own, in its place.
            if is_link(&top) || is_link(&dir) || !dir.is_dir() || !owner_is_trusted(&dir, &sid) {
                return None;
            }
            Some(Self {
                dir,
                all_bins: format!("{root}$recycle.bin").to_lowercase(),
                limit,
            })
        }

        /// The size of an item this way is right for, else nothing.
        fn may_take(&self, path: &Path) -> Option<u64> {
            if super::name_is_changed_by_windows(path) {
                return None;
            }
            let text = path.to_string_lossy().to_lowercase();
            let plain = text.strip_prefix(r"\\?\").unwrap_or(&text);
            if plain.starts_with(&self.all_bins) || plain.ends_with('\\') {
                return None;
            }
            let meta = std::fs::symlink_metadata(exact(path)).ok()?;
            if meta.file_attributes() & (REPARSE_POINT | SYSTEM) != 0 {
                return None;
            }
            size_of(&exact(path), &meta)
        }

        fn has_room_for(&self, bytes: u64) -> bool {
            held(&self.dir).is_some_and(|held| held + bytes <= self.limit)
        }

        /// Writes the item's `$I` and renames the item to its `$R`. Returns
        /// whether it was a folder, or nothing when it stayed where it was.
        fn take(&self, path: &Path, size: u64, now: u64, seed: &mut u64) -> Option<bool> {
            let from = exact(path);
            let is_dir = std::fs::symlink_metadata(&from).ok()?.is_dir();
            let text = path.to_string_lossy();
            let original = text.strip_prefix(r"\\?\").unwrap_or(&text);
            for _ in 0..20 {
                *seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let (item, info) = names(path, &six(*seed >> 16));
                let (item, info) = (self.dir.join(item), self.dir.join(info));
                if item.exists() || info.exists() {
                    continue;
                }
                let mut record = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&info)
                    .ok()?;
                let written = record.write_all(&info_bytes(size, now, original));
                drop(record);
                let (old, new) = (wide(&from), wide(exact(&item)));
                // SAFETY: both strings end with NUL and outlive the call. No
                // flags: never over another item, and never as a copy.
                let renamed = written.is_ok()
                    && unsafe {
                        MoveFileExW(
                            PCWSTR(old.as_ptr()),
                            PCWSTR(new.as_ptr()),
                            MOVE_FILE_FLAGS(0),
                        )
                    }
                    .is_ok();
                if renamed {
                    return Some(is_dir);
                }
                // The record just written, of an item that did not come.
                let _ = std::fs::remove_file(&info);
                return None;
            }
            None
        }
    }

    /// Version 2 of the `$I` file (Windows 10 and later): version, size, time
    /// of deletion, length of the path in UTF-16 with its NUL, and the path.
    pub(super) fn info_bytes(size: u64, deleted: u64, original: &str) -> Vec<u8> {
        let path: Vec<u16> = original.encode_utf16().chain([0]).collect();
        let mut bytes = Vec::with_capacity(28 + path.len() * 2);
        bytes.extend_from_slice(&2u64.to_le_bytes());
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&deleted.to_le_bytes());
        bytes.extend_from_slice(&(path.len() as u32).to_le_bytes());
        bytes.extend(path.into_iter().flat_map(u16::to_le_bytes));
        bytes
    }

    /// The names of an item and its record in the bin.
    pub(super) fn names(path: &Path, six: &str) -> (String, String) {
        let extension = path
            .extension()
            .map(|extension| format!(".{}", extension.to_string_lossy()))
            .unwrap_or_default();
        let extension = extension.trim_end_matches(['.', ' ']);
        (format!("$R{six}{extension}"), format!("$I{six}{extension}"))
    }

    fn six(mut number: u64) -> String {
        const LETTERS: &[u8; 36] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        (0..6)
            .map(|_| {
                let letter = LETTERS[(number % 36) as usize] as char;
                number /= 36;
                letter
            })
            .collect()
    }

    /// Bytes in an item with everything below it; nothing when a part of it is
    /// only in the cloud or cannot be read. Links are not followed.
    fn size_of(path: &Path, meta: &Metadata) -> Option<u64> {
        let attributes = meta.file_attributes();
        if attributes & ONLY_IN_THE_CLOUD != 0 {
            return None;
        }
        if !meta.is_dir() || attributes & REPARSE_POINT != 0 {
            return Some(meta.len());
        }
        let entries: Vec<(PathBuf, Metadata)> = std::fs::read_dir(path)
            .ok()?
            .map(|entry| entry.and_then(|entry| Ok((entry.path(), entry.metadata()?))))
            .collect::<Result<_, _>>()
            .ok()?;
        entries
            .par_iter()
            .with_min_len(256)
            .map(|(path, meta)| size_of(path, meta))
            .sum()
    }

    /// Bytes the bin holds: the size of each item, and for a folder what its
    /// record says.
    fn held(bin: &Path) -> Option<u64> {
        let mut total = 0;
        let mut folders = Vec::new();
        for entry in std::fs::read_dir(bin).ok()? {
            let entry = entry.ok()?;
            let name = entry.file_name();
            let Some(rest) = name.to_str().and_then(|name| name.strip_prefix("$R")) else {
                continue;
            };
            let meta = entry.metadata().ok()?;
            if meta.is_dir() {
                folders.push(bin.join(format!("$I{rest}")));
            } else {
                total += meta.len();
            }
        }
        let folders: u64 = folders
            .par_iter()
            .map(|record| {
                let mut head = [0u8; 16];
                std::fs::File::open(record)?.read_exact(&mut head)?;
                Ok(u64::from_le_bytes(head[8..].try_into().unwrap_or_default()))
            })
            .sum::<std::io::Result<u64>>()
            .ok()?;
        Some(total + folders)
    }

    fn is_link(path: &Path) -> bool {
        std::fs::symlink_metadata(path)
            .map_or(true, |meta| meta.file_attributes() & REPARSE_POINT != 0)
    }

    fn is_fixed_ntfs(root: &str) -> bool {
        let root = wide(root);
        let mut name = [0u16; 32];
        // SAFETY: the string ends with NUL; the buffer's length goes along.
        unsafe {
            GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_FIXED
                && GetVolumeInformationW(
                    PCWSTR(root.as_ptr()),
                    None,
                    None,
                    None,
                    None,
                    Some(&mut name),
                )
                .is_ok()
        }
        .then(|| text(&name))
        .is_some_and(|name| name.eq_ignore_ascii_case("NTFS"))
    }

    fn text(buffer: &[u16]) -> String {
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    }

    /// How much the drive's bin may hold. Nothing when it is switched off, or
    /// when how it is set cannot be found out.
    fn bin_limit(root: &str) -> Option<u64> {
        const POLICIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            if number(hive, POLICIES, "NoRecycleFiles").is_some_and(|value| value != 0) {
                return None;
            }
        }
        let root = wide(root);
        let mut volume = [0u16; 64];
        let mut size = 0u64;
        // SAFETY: the string ends with NUL; the buffers outlive the calls.
        unsafe {
            GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut volume).ok()?;
            GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), None, Some(&mut size), None).ok()?;
        }
        let volume = text(&volume);
        let id = &volume[volume.find('{')?..=volume.find('}')?];
        let key =
            format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{id}");
        if number(HKEY_CURRENT_USER, &key, "NukeOnDelete").is_some_and(|value| value != 0) {
            return None;
        }
        // Without a size of its own a bin takes about a tenth of the drive; a
        // smaller figure only means that Windows' engine does it.
        let set = number(HKEY_CURRENT_USER, &key, "MaxCapacity").map(|mb| u64::from(mb) << 20);
        Some(set.unwrap_or(size / 20))
    }

    fn number(hive: HKEY, key: &str, name: &str) -> Option<u32> {
        let (key, name) = (wide(key), wide(name));
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: the strings end with NUL; the value is as big as `size`.
        unsafe {
            RegGetValueW(
                hive,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&mut size),
            )
        }
        .is_ok()
        .then_some(value)
    }

    /// The signed-in user as Windows names the bin's folder: `S-1-5-21-...`.
    fn current_sid() -> Option<String> {
        // SAFETY: the token is closed again; the buffer is as big as Windows
        // said and aligned for the structure that starts it.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let mut need = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut need);
            let mut buffer = vec![0u64; (need as usize).div_ceil(8)];
            let read = !buffer.is_empty()
                && GetTokenInformation(
                    token,
                    TokenUser,
                    Some(buffer.as_mut_ptr().cast()),
                    need,
                    &mut need,
                )
                .is_ok();
            let _ = CloseHandle(token);
            if !read {
                return None;
            }
            sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
        }
    }

    /// # Safety
    /// `sid` has to point at a valid SID.
    unsafe fn sid_text(sid: PSID) -> Option<String> {
        let mut text = PWSTR::null();
        // SAFETY: Windows makes the string, which is freed after the copy.
        unsafe {
            ConvertSidToStringSidW(sid, &mut text).ok()?;
            let copy = text.to_string().ok();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            copy
        }
    }

    /// Owned by this user, the system or the administrators, as Windows does.
    fn owner_is_trusted(dir: &Path, user: &str) -> bool {
        let name = wide(dir);
        let mut owner = PSID::default();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `owner` points into the descriptor, which is freed last.
        let owner = unsafe {
            let answer = GetNamedSecurityInfoW(
                PCWSTR(name.as_ptr()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                Some(&mut owner),
                None,
                None,
                None,
                &mut descriptor,
            );
            if answer.is_err() {
                return false;
            }
            let text = (!owner.0.is_null()).then(|| sid_text(owner)).flatten();
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));
            text
        };
        owner.is_some_and(|owner| {
            owner.eq_ignore_ascii_case(user) || owner == "S-1-5-18" || owner == "S-1-5-32-544"
        })
    }

    /// Open folder windows take the items off their lists; of many items they
    /// hear only that the folders have changed.
    fn tell_folders(moved: &[(&PathBuf, bool)]) {
        use windows::Win32::UI::Shell::{
            SHCNE_DELETE, SHCNE_ID, SHCNE_RMDIR, SHCNE_UPDATEDIR, SHCNF_PATHW, SHChangeNotify,
        };
        let tell = |event: SHCNE_ID, path: &Path| {
            // The shell would read this name as the one of the item beside it.
            if super::name_is_changed_by_windows(path) {
                return;
            }
            let name = wide(path);
            // SAFETY: the string ends with NUL and outlives the call.
            unsafe { SHChangeNotify(event, SHCNF_PATHW, Some(name.as_ptr().cast()), None) };
        };
        if moved.len() > 64 {
            let folders: std::collections::BTreeSet<&Path> =
                moved.iter().filter_map(|(path, _)| path.parent()).collect();
            for folder in folders {
                tell(SHCNE_UPDATEDIR, folder);
            }
            return;
        }
        for (path, is_dir) in moved {
            tell(if *is_dir { SHCNE_RMDIR } else { SHCNE_DELETE }, path);
        }
    }

    /// The bin's windows show the new items and its icon turns full. The call
    /// for the icon is the shell's own, which is exported but not in its
    /// import library; the notice alone leaves the icon empty.
    fn tell_bin() {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        use windows::Win32::UI::Shell::{
            FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, SHCNE_UPDATEDIR, SHCNE_UPDATEITEM,
            SHCNF_IDLIST, SHChangeNotify, SHGetKnownFolderIDList,
        };
        use windows::core::{s, w};
        // SAFETY: the export takes and returns nothing; the list is freed.
        unsafe {
            if let Some(update) = LoadLibraryW(w!("shell32.dll"))
                .ok()
                .and_then(|shell| GetProcAddress(shell, s!("SHUpdateRecycleBinIcon")))
            {
                let update: unsafe extern "system" fn() = std::mem::transmute(update);
                update();
            }
            if let Ok(list) =
                SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT.0 as u32, None)
            {
                SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_IDLIST, Some(list.cast()), None);
                SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_IDLIST, Some(list.cast()), None);
                CoTaskMemFree(Some(list.cast()));
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_plain_paths_on_a_drive_are_taken() {
            assert_eq!(
                drive_root(Path::new(r"d:\a\b.txt")).as_deref(),
                Some(r"D:\")
            );
            assert_eq!(drive_root(Path::new(r"\\?\C:\a")).as_deref(), Some(r"C:\"));
            for other in [r"C:\", r"\\server\share\a", r"a\b", r"C:\a\..\b", "C:/a"] {
                assert_eq!(drive_root(Path::new(other)), None, "{other}");
            }
        }

        #[test]
        fn a_record_is_what_windows_writes() {
            let bytes = info_bytes(5, 7, "C:\\a");
            assert_eq!(bytes.len(), 28 + 5 * 2);
            assert_eq!(bytes[..8], 2u64.to_le_bytes());
            assert_eq!(bytes[8..16], 5u64.to_le_bytes());
            assert_eq!(bytes[16..24], 7u64.to_le_bytes());
            assert_eq!(bytes[24..28], 5u32.to_le_bytes());
            assert_eq!(bytes[36..], [0, 0]);
        }

        #[test]
        fn an_item_keeps_its_extension_in_the_bin() {
            let pair = |name: &str| names(Path::new(name), "ABC123");
            assert_eq!(
                pair("a.txt"),
                ("$RABC123.txt".into(), "$IABC123.txt".into())
            );
            assert_eq!(pair("folder"), ("$RABC123".into(), "$IABC123".into()));
            assert_eq!(pair("Inc."), ("$RABC123".into(), "$IABC123".into()));
        }

        #[test]
        fn what_is_in_a_bin_already_stays_with_windows() {
            let bin = Bin {
                dir: PathBuf::from(r"C:\$Recycle.Bin\S-1"),
                all_bins: r"c:\$recycle.bin".into(),
                limit: 0,
            };
            assert!(
                bin.may_take(Path::new(r"C:\$Recycle.Bin\S-1\$RABC123"))
                    .is_none()
            );
            assert!(bin.may_take(Path::new(r"C:\Windows\")).is_none());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_windows_would_change_are_known() {
        for name in [r"C:\a\Studio Inc.", r"C:\a \b", r"C:\a\b "] {
            assert!(name_is_changed_by_windows(Path::new(name)), "{name:?}");
        }
        assert!(!name_is_changed_by_windows(Path::new(r"C:\a.b\c.txt")));
    }

    /// An empty folder of its own, whose name no other item in a bin has.
    #[cfg(windows)]
    fn scratch() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "core-files-bin-{}-{}",
            std::process::id(),
            crate::tests_support::unique()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// The items in this user's bins that came from below `root`: where each
    /// was, the item, and its record.
    #[cfg(windows)]
    fn in_the_bin(root: &Path) -> Vec<(String, PathBuf, PathBuf)> {
        let drive = root.to_str().unwrap()[..3].to_owned();
        let below = format!("{}\\", root.display());
        let mut found = Vec::new();
        for bin in std::fs::read_dir(format!("{drive}$Recycle.Bin"))
            .unwrap()
            .flatten()
        {
            // Another user's cannot be read.
            let Ok(entries) = std::fs::read_dir(bin.path()) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(rest) = name.strip_prefix("$I") else {
                    continue;
                };
                let record = std::fs::read(entry.path()).unwrap_or_default();
                let units: Vec<u16> = record
                    .get(28..)
                    .unwrap_or_default()
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_le_bytes(*pair))
                    .take_while(|&unit| unit != 0)
                    .collect();
                let original = String::from_utf16_lossy(&units);
                if original.starts_with(&below) {
                    let item = bin.path().join(format!("$R{rest}"));
                    found.push((original, item, entry.path()));
                }
            }
        }
        found.sort();
        found
    }

    /// Takes the items of a test, and only those, out of the bin again.
    #[cfg(windows)]
    fn clean_up(root: &Path) {
        for (_, item, record) in in_the_bin(root) {
            if item.is_dir() {
                std::fs::remove_dir_all(item).unwrap();
            } else {
                std::fs::remove_file(item).unwrap();
            }
            std::fs::remove_file(record).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Times both ways and asks Windows what it sees. By hand:
    /// `cargo test --release -p core-files -- --ignored --nocapture speed`
    #[cfg(windows)]
    #[test]
    #[ignore = "measures, and fills the Recycle Bin for a moment"]
    fn speed_of_recycling() {
        let files = |root: &Path, count: usize| -> Vec<PathBuf> {
            std::fs::create_dir_all(root).unwrap();
            (0..count)
                .map(|n| {
                    let path = root.join(format!("{n}.txt"));
                    std::fs::write(&path, b"some text").unwrap();
                    path
                })
                .collect()
        };
        let root = scratch();
        let by_windows = files(&root.join("a"), 200);
        let start = std::time::Instant::now();
        for path in &by_windows {
            crate::recycle_with_windows(path).unwrap();
        }
        println!("200 files, one by one with Windows: {:?}", start.elapsed());

        let ours = files(&root.join("b"), 2000);
        let start = std::time::Instant::now();
        let done = recycle_many(&ours, &mut |_| {});
        println!("2000 files, renamed: {:?}", start.elapsed());
        assert!(done.iter().all(|item| item.result.is_ok()));

        for (name, windows) in [("c", true), ("d", false)] {
            for part in 0..10 {
                files(&root.join(name).join(part.to_string()), 1000);
            }
            let start = std::time::Instant::now();
            if windows {
                crate::recycle_with_windows(&root.join(name)).unwrap();
            } else {
                delete_one(&root.join(name));
            }
            let way = if windows { "Windows" } else { "renamed" };
            println!("a folder of 10000 files, {way}: {:?}", start.elapsed());
        }

        assert_eq!(in_the_bin(&root).len(), 2202);
        let script = format!(
            "@((New-Object -ComObject Shell.Application).NameSpace(10).Items() | \
             Where-Object {{ $_.ExtendedProperty('System.Recycle.DeletedFrom') -like '{}*' }}).Count",
            root.display()
        );
        let answer = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .unwrap();
        let answer = String::from_utf8_lossy(&answer.stdout).trim().to_owned();
        println!("Windows lists {answer} of them in the Recycle Bin");
        clean_up(&root);
        assert_eq!(answer, "2202");
    }

    #[cfg(windows)]
    fn delete_one(path: &Path) {
        crate::delete_to_recycle_bin(path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn many_items_go_and_missing_ones_are_reported() {
        let root = scratch();
        std::fs::create_dir_all(root.join("folder/inner")).unwrap();
        std::fs::write(root.join("folder/inner/a.txt"), b"a").unwrap();
        std::fs::write(root.join("b.txt"), b"b").unwrap();
        let paths = [
            root.join("folder"),
            root.join("b.txt"),
            root.join("not-there"),
        ];
        let mut last = 0;
        let done = recycle_many(&paths, &mut |count| last = count);
        assert_eq!(last, 3);
        assert_eq!(done.len(), 3);
        let failed: Vec<_> = done
            .iter()
            .filter(|item| item.result.is_err())
            .map(|item| item.path.clone())
            .collect();
        assert_eq!(failed, [root.join("not-there")]);
        assert!(!root.join("folder").exists() && !root.join("b.txt").exists());
        // Both are whole in the bin, with where they came from.
        let kept = in_the_bin(&root);
        let origins: Vec<_> = kept.iter().map(|(from, ..)| PathBuf::from(from)).collect();
        assert_eq!(origins, [root.join("b.txt"), root.join("folder")]);
        assert_eq!(std::fs::read(&kept[0].1).unwrap(), b"b");
        assert_eq!(std::fs::read(kept[1].1.join("inner/a.txt")).unwrap(), b"a");
        clean_up(&root);
    }
}
