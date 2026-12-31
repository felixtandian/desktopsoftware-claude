// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for the disk space explorer.
//!
//! Scans run on blocking workers so the WebView never freezes; progress is
//! streamed as `scan://progress` events and can be cancelled. The last scan's
//! directory tree is cached in the backend, so expanding a folder afterwards is
//! instant. Deletions go to the Recycle Bin only.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use core_files::{
    ScanProgress, ScanResult, ScanTree, ScannedEntry, delete_to_recycle_bin,
    scan_shallow as shallow_listing, scan_tree,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

/// Event emitted while a scan runs (matches the frontend constant).
pub const SCAN_PROGRESS_EVENT: &str = "scan://progress";

/// Cancellation flag plus the cached tree of the last scan.
pub struct ScanState {
    cancel: Arc<AtomicBool>,
    tree: Mutex<Option<ScanTree>>,
}

impl ScanState {
    pub fn new() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
            tree: Mutex::new(None),
        }
    }
}

impl Default for ScanState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanProgressPayload {
    path: String,
    files: u64,
    folders: u64,
    bytes: u64,
}

/// Fast shallow listing: names and file sizes without walking subfolders.
#[tauri::command]
pub async fn scan_shallow(path: String) -> Result<Vec<ScannedEntry>, String> {
    // A network drive that sleeps takes its time.
    crate::jobs::blocking(move || {
        shallow_listing(std::path::Path::new(&path), &|| false).map_err(|error| error.to_string())
    })
    .await
}

/// Scans one directory level, streaming progress events on the way. The
/// resulting tree is cached for instant folder expansion.
#[tauri::command]
pub async fn scan_directory(
    app: AppHandle,
    state: State<'_, ScanState>,
    path: String,
) -> Result<ScanResult, String> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let root = PathBuf::from(&path);
    let progress_path = path.clone();

    let stopped = cancel.clone();
    let (result, tree) = tauri::async_runtime::spawn_blocking(move || {
        let mut last_emit = Instant::now() - Duration::from_millis(500);
        let mut progress = |sample: ScanProgress| {
            if last_emit.elapsed() >= Duration::from_millis(150) {
                last_emit = Instant::now();
                let _ = app.emit(
                    SCAN_PROGRESS_EVENT,
                    ScanProgressPayload {
                        path: progress_path.clone(),
                        files: sample.files,
                        folders: sample.folders,
                        bytes: sample.bytes,
                    },
                );
            }
        };
        scan_tree(&root, &mut progress, &|| cancel.load(Ordering::Relaxed))
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;

    // Whoever has left the page meanwhile has let go of it already.
    if !stopped.load(Ordering::SeqCst) {
        *state.tree.lock().unwrap() = Some(tree);
    }
    Ok(result)
}

/// Cached children of a directory from the last scan, or `None` when the
/// directory was never scanned (the caller then runs a normal scan).
#[tauri::command]
pub fn scan_children(state: State<'_, ScanState>, path: String) -> Option<Vec<ScannedEntry>> {
    let guard = state.tree.lock().unwrap();
    guard.as_ref()?.children(std::path::Path::new(&path))
}

/// Lets go of the last scan. The tree of a full drive takes some 100 MB.
pub fn forget_scan(app: &AppHandle) {
    let tree = app.state::<ScanState>().tree.lock().unwrap().take();
    // Freeing half a million names takes a moment.
    std::thread::spawn(move || drop(tree));
}

/// The page with the scan is left.
#[tauri::command]
pub async fn scan_forget(app: AppHandle) {
    forget_scan(&app);
}

/// Requests cancellation of the running scan.
#[tauri::command]
pub fn scan_cancel(state: State<'_, ScanState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Moves a file or folder to the Recycle Bin. Never a permanent delete.
#[tauri::command]
pub async fn delete_to_bin(app: AppHandle, path: String) -> Result<(), String> {
    crate::jobs::blocking(move || {
        let result =
            delete_to_recycle_bin(std::path::Path::new(&path)).map_err(|error| error.to_string());
        let audit = app.state::<crate::audit::AuditService>();
        audit.record(
            "files.recycle",
            "end",
            core_model::Privilege::Standard,
            if result.is_ok() {
                core_model::AuditOutcome::Success
            } else {
                core_model::AuditOutcome::Failure
            },
            audit.hash_path(&path),
            "medium",
            result
                .as_ref()
                .err()
                .map_or("moved to the Recycle Bin", String::as_str)
                .to_owned(),
        );
        result
    })
    .await
}

fn explorer_exe() -> PathBuf {
    core_system::os::windows_tool("explorer")
}

fn safe_user_arg(path: &std::path::Path) -> Result<String, String> {
    let text = path.to_string_lossy();
    let trimmed = if text.len() > 3 {
        text.trim_end_matches(['\\', '/']).to_owned()
    } else if text.ends_with('\\') {
        format!("{text}.")
    } else {
        text.into_owned()
    };
    if trimmed.contains('"') {
        return Err("Path contains invalid quote characters.".to_owned());
    }
    Ok(trimmed)
}

/// Opens a path in File Explorer (selects it when it is a file).
#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err("That path no longer exists.".to_owned());
    }
    #[cfg(windows)]
    if core_model::STORE && target.is_dir() {
        return core_system::package::open_outside(&path, "");
    }
    let arg = safe_user_arg(&target)?;
    let explorer = explorer_exe();
    if target.is_dir() {
        core_system::user_process::spawn(&explorer, &[&arg]).map(|_| ())
    } else {
        let select = format!("/select,{arg}");
        core_system::user_process::spawn(&explorer, &[&select]).map(|_| ())
    }
}

// -- Space analyzer ----------------------------------------------------------

/// Event carrying duplicate-search progress (matches the frontend constant).
pub const DUPLICATES_PROGRESS_EVENT: &str = "duplicates://progress";

/// File-type breakdown and the largest files under `path`. Streams
/// `scan://progress` while walking; cancellable with `scan_cancel`.
#[tauri::command]
pub async fn analyze_folder(
    app: AppHandle,
    state: State<'_, ScanState>,
    path: String,
    skip_system: bool,
) -> Result<core_files::analyze::Analysis, String> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let progress_path = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut progress = |sample: ScanProgress| {
            let _ = app.emit(
                SCAN_PROGRESS_EVENT,
                ScanProgressPayload {
                    path: progress_path.clone(),
                    files: sample.files,
                    folders: sample.folders,
                    bytes: sample.bytes,
                },
            );
        };
        core_files::analyze::analyze(
            std::path::Path::new(&path),
            100,
            skip_system,
            &mut progress,
            &|| cancel.load(Ordering::Relaxed),
        )
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())
}

/// Byte-identical files of at least `min_size` bytes under `path`.
#[tauri::command]
pub async fn find_duplicates(
    app: AppHandle,
    state: State<'_, ScanState>,
    path: String,
    min_size: u64,
) -> Result<core_files::duplicates::DuplicateReport, String> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let mut progress = |sample: core_files::duplicates::DuplicateProgress| {
            let _ = app.emit(DUPLICATES_PROGRESS_EVENT, sample);
        };
        core_files::duplicates::find_duplicates(
            std::path::Path::new(&path),
            min_size,
            &mut progress,
            &|| cancel.load(Ordering::Relaxed),
        )
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())
}

/// Moves several files to the Recycle Bin as one job (duplicates, large
/// files). Never a permanent delete; failures are reported per file.
#[tauri::command]
pub async fn delete_many_to_bin(app: AppHandle, paths: Vec<String>) -> Result<Vec<String>, String> {
    crate::jobs::blocking(move || {
        let jobs = app.state::<crate::jobs::Jobs>();
        let audit = app.state::<crate::audit::AuditService>();
        let job = jobs.begin(&app, "recycle", "Move to Recycle Bin");
        let total = paths.len();
        let items: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        let sizes: std::collections::HashMap<&PathBuf, u64> = items
            .iter()
            .map(|item| (item, std::fs::metadata(item).map_or(0, |meta| meta.len())))
            .collect();
        let mut told = Instant::now();
        let mut progress = |done: usize| {
            if done < total && told.elapsed() < Duration::from_millis(100) {
                return;
            }
            told = Instant::now();
            job.progress(
                Some(done as f32 / total.max(1) as f32 * 100.0),
                format!("{done} of {total}"),
            );
        };
        let mut failed = Vec::new();
        let mut freed = 0u64;
        for item in core_files::bin::recycle_many(&items, &mut progress) {
            match item.result {
                Ok(()) => freed += sizes.get(&item.path).copied().unwrap_or(0),
                Err(_) => failed.push(item.path.display().to_string()),
            }
        }
        let moved = total - failed.len();
        audit.record(
            "files.recycle",
            "end",
            core_model::Privilege::Standard,
            if failed.is_empty() {
                core_model::AuditOutcome::Success
            } else {
                core_model::AuditOutcome::Failure
            },
            audit.hash_path(paths.first().map_or("", String::as_str)),
            "low",
            format!("{moved} of {total} items moved to the Recycle Bin"),
        );
        let mut summary = format!(
            "{moved} item{} ({}) moved to the Recycle Bin. Restore them from there if needed.",
            if moved == 1 { "" } else { "s" },
            human_size(freed)
        );
        if !failed.is_empty() {
            summary.push_str(&format!(" {} could not be moved.", failed.len()));
        }
        job.finish(moved > 0 || total == 0, summary, None);
        Ok(failed)
    })
    .await
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

// -- Right-click menu actions ----------------------------------------------
// Sync commands run on the UI thread, which the shell dialogs and the
// native menu need (they run a modal message loop on it).

#[tauri::command]
pub fn file_open(path: String) -> Result<(), String> {
    let target = std::path::Path::new(&path);
    if core_system::elevation::is_elevated() {
        if !target.exists() {
            return Err("That path no longer exists.".to_owned());
        }
        // Drop administrator rights by delegating to non-elevated Explorer.
        let arg = safe_user_arg(target)?;
        return core_system::user_process::spawn(&explorer_exe(), &[&arg]).map(|_| ());
    }
    core_files::shell::open(target).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn file_properties(path: String) -> Result<(), String> {
    core_files::shell::properties(std::path::Path::new(&path)).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn file_rename(
    audit: State<'_, crate::audit::AuditService>,
    path: String,
    new_name: String,
) -> Result<String, String> {
    let target = core_files::shell::rename(std::path::Path::new(&path), &new_name)
        .map_err(|error| error.to_string())?;
    audit.record(
        "files.rename",
        "end",
        core_model::Privilege::Standard,
        core_model::AuditOutcome::Success,
        audit.hash_path(&path),
        "low",
        format!("renamed to {new_name}"),
    );
    Ok(target.display().to_string())
}

#[tauri::command]
pub fn open_terminal_here(path: String) -> Result<(), String> {
    let dir = std::path::Path::new(&path);
    if core_system::elevation::is_elevated() {
        if !dir.is_dir() {
            return Err("Not a folder.".to_owned());
        }
        let arg = safe_user_arg(dir)?;
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let wt = PathBuf::from(local).join(r"Microsoft\WindowsApps\wt.exe");
            if wt.is_file() {
                return core_system::user_process::spawn(&wt, &["-d", &arg]).map(|_| ());
            }
        }
        return Err(
            "Windows Terminal (wt.exe) is required to open a standard terminal while running as administrator."
                .to_owned(),
        );
    }
    core_files::shell::open_terminal(dir).map_err(|error| error.to_string())
}

/// Shows the native Explorer menu ("Show more options") at a point given
/// in CSS pixels relative to the window's client area.
#[tauri::command]
pub fn shell_context_menu(
    window: tauri::WebviewWindow,
    path: String,
    x: f64,
    y: f64,
) -> Result<(), String> {
    if core_system::elevation::is_elevated() {
        return Err(
            "Native Explorer shell extensions are disabled while running as administrator. Use 'Show in Explorer' instead."
                .to_owned(),
        );
    }
    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    let origin = window.inner_position().map_err(|error| error.to_string())?;
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let screen_x = origin.x + (x * scale).round() as i32;
    let screen_y = origin.y + (y * scale).round() as i32;
    core_files::shell::native_context_menu(
        hwnd.0 as isize,
        std::path::Path::new(&path),
        screen_x,
        screen_y,
    )
    .map_err(|error| error.to_string())
}

/// The user's common folders, as quick targets for the analyzer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownFolder {
    pub id: &'static str,
    pub label: &'static str,
    pub path: String,
}

#[tauri::command]
pub fn known_folders() -> Vec<KnownFolder> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return Vec::new();
    };
    let mut folders = vec![KnownFolder {
        id: "home",
        label: "Home",
        path: home.display().to_string(),
    }];
    for (id, label, name) in [
        ("downloads", "Downloads", "Downloads"),
        ("desktop", "Desktop", "Desktop"),
        ("documents", "Documents", "Documents"),
        ("videos", "Videos", "Videos"),
        ("pictures", "Pictures", "Pictures"),
    ] {
        let path = home.join(name);
        if path.is_dir() {
            folders.push(KnownFolder {
                id,
                label,
                path: path.display().to_string(),
            });
        }
    }
    folders
}
