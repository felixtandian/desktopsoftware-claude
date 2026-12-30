// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC for the Processes and Services pages.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use core_model::{AuditOutcome, Privilege};
use core_process::processes::{Priority, ProcessInfo, ProcessMonitor};
use core_process::services::{self, ServiceAction, ServiceInfo, StartType};
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;

/// The process sampler keeps state between calls for CPU/disk deltas.
pub struct ProcessState(Mutex<Option<ProcessMonitor>>);

impl ProcessState {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

impl Default for ProcessState {
    fn default() -> Self {
        Self::new()
    }
}

/// Live process list. The first call primes the sampler (CPU reads 0).
#[tauri::command]
pub async fn process_list(app: AppHandle) -> Result<Vec<ProcessInfo>, String> {
    crate::jobs::blocking(move || {
        let state = app.state::<ProcessState>();
        let mut guard = state.0.lock().unwrap();
        Ok(guard.get_or_insert_with(ProcessMonitor::new).sample())
    })
    .await
}

#[tauri::command]
pub async fn process_kill(app: AppHandle, pid: u32) -> Result<String, String> {
    // The list may be sampling right now, so not on the thread of the window.
    crate::jobs::blocking(move || kill(&app, pid)).await
}

fn kill(app: &AppHandle, pid: u32) -> Result<String, String> {
    let state = app.state::<ProcessState>();
    let audit = app.state::<AuditService>();
    let mut guard = state.0.lock().unwrap();
    let result = guard.get_or_insert_with(ProcessMonitor::new).kill(pid);
    audit.record(
        "process.kill",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&pid.to_string()),
        "medium",
        match &result {
            Ok(name) => format!("ended {name} ({pid})"),
            Err(error) => error.clone(),
        },
    );
    result
}

#[tauri::command]
pub fn process_set_priority(
    audit: State<'_, AuditService>,
    pid: u32,
    priority: Priority,
) -> Result<(), String> {
    let result = core_process::processes::set_priority(pid, priority);
    audit.record(
        "process.priority",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&pid.to_string()),
        "low",
        format!("{priority:?}"),
    );
    result
}

// -- Services ---------------------------------------------------------------

/// Original start types, saved the first time this app changes a service,
/// so "Revert" restores exactly what Windows had.
fn backups_path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("service-backups.json")
}

fn load_backups(app: &AppHandle) -> Result<BTreeMap<String, StartType>, String> {
    Ok(crate::store::read(&backups_path(app))?.unwrap_or_default())
}

fn save_backups(app: &AppHandle, backups: &BTreeMap<String, StartType>) -> Result<(), String> {
    crate::store::write(&backups_path(app), backups).map_err(|error| error.to_string())
}

/// Reading, changing and saving the backups: one at a time.
fn backups_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|held| held.into_inner())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicesView {
    pub services: Vec<ServiceInfo>,
    /// Services this app changed, with their original start type.
    pub changed: BTreeMap<String, StartType>,
}

#[tauri::command]
pub async fn services_list(app: AppHandle) -> Result<ServicesView, String> {
    crate::jobs::blocking(move || {
        Ok(ServicesView {
            services: services::list()?,
            // The list is worth showing without them.
            changed: load_backups(&app).unwrap_or_default(),
        })
    })
    .await
}

#[tauri::command]
pub async fn service_control(
    app: AppHandle,
    name: String,
    action: ServiceAction,
) -> Result<(), String> {
    crate::jobs::blocking(move || {
        let result = services::control(&name, action);
        let audit = app.state::<AuditService>();
        audit.record(
            "service.control",
            "end",
            Privilege::Elevated,
            if result.is_ok() {
                AuditOutcome::Success
            } else {
                AuditOutcome::Failure
            },
            audit.hash_path(&name),
            "medium",
            format!(
                "{action:?} {name}: {}",
                result.as_ref().err().map_or("ok", String::as_str)
            ),
        );
        result
    })
    .await
}

fn find_backup_key(backups: &BTreeMap<String, StartType>, name: &str) -> Option<String> {
    backups
        .keys()
        .find(|key| key.eq_ignore_ascii_case(name))
        .cloned()
}

#[tauri::command]
pub async fn service_set_start_type(
    app: AppHandle,
    name: String,
    start_type: StartType,
) -> Result<(), String> {
    crate::jobs::blocking(move || {
        let _guard = backups_lock();
        let mut backups = load_backups(&app)?;
        // Back up before writing; keep the very first original only (case-insensitive).
        let existing_key = find_backup_key(&backups, &name);
        let first = existing_key.is_none();
        if first {
            let original = services::read_start_type(&name)?;
            backups.insert(name.clone(), original);
            save_backups(&app, &backups)?;
        }
        let result = services::set_start_type(&name, start_type);
        if result.is_err() && first {
            // Nothing changed, so there is nothing to take back.
            backups.remove(&name);
            let _ = save_backups(&app, &backups);
        }
        let audit = app.state::<AuditService>();
        audit.record(
            "service.start_type",
            "end",
            Privilege::Elevated,
            if result.is_ok() {
                AuditOutcome::Success
            } else {
                AuditOutcome::Failure
            },
            audit.hash_path(&name),
            "medium",
            format!("{name} -> {}", start_type.label()),
        );
        result
    })
    .await
}

/// Restores a service's original start type and forgets the backup.
#[tauri::command]
pub async fn service_revert(app: AppHandle, name: String) -> Result<StartType, String> {
    crate::jobs::blocking(move || {
        let _guard = backups_lock();
        let mut backups = load_backups(&app)?;
        let key = find_backup_key(&backups, &name)
            .ok_or_else(|| "No saved start type for this service.".to_owned())?;
        let original = backups[&key];
        let result = services::set_start_type(&name, original);
        if result.is_ok() {
            backups.remove(&key);
            save_backups(&app, &backups)?;
        }
        let audit = app.state::<AuditService>();
        audit.record(
            "service.revert",
            "end",
            Privilege::Elevated,
            if result.is_ok() {
                AuditOutcome::Success
            } else {
                AuditOutcome::Failure
            },
            audit.hash_path(&name),
            "low",
            match &result {
                Ok(()) => format!("{name} restored to {}", original.label()),
                Err(error) => error.clone(),
            },
        );
        result.map(|()| original)
    })
    .await
}
