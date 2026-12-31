// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for Program updates in Driver Updater: installed programs
//! with a newer version, and the software of mice, keyboards and controllers.
//!
//! Looking changes nothing. Updates are installed by winget, one after the
//! other, as a job; each is written to the driver history and the audit log.

use std::path::PathBuf;
use std::sync::Mutex;

use core_drivers::programs::{self, ProgramsReport};
use core_drivers::store::{DriverStore, HistoryEntry, HistoryKind, new_id};
use core_drivers::{gear, inventory, now_ms};
use core_model::{AuditOutcome, Privilege};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::audit::AuditService;
use crate::jobs::{self, Jobs};

/// Held while programs are checked or updated: winget does one thing at a time.
#[derive(Default)]
pub struct ProgramState {
    busy: Mutex<()>,
}

fn dir(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("drivers")
}

fn last_path(app: &AppHandle) -> PathBuf {
    dir(app).join("last-programs.json")
}

fn save(app: &AppHandle, report: &ProgramsReport) {
    if let Err(error) = crate::store::write(&last_path(app), report) {
        tracing::warn!(%error, "could not keep the list of programs");
    }
}

/// The last check, so the page opens at once.
#[tauri::command]
pub async fn programs_last(app: AppHandle) -> Result<Option<ProgramsReport>, String> {
    // Damaged or of another version, it is simply made again.
    jobs::blocking(move || Ok(crate::store::read(&last_path(&app)).ok().flatten())).await
}

fn check(app: &AppHandle) -> Result<ProgramsReport, String> {
    let store = DriverStore::new(dir(app));
    let numbers: Vec<String> = inventory::list_devices()?
        .iter()
        .filter_map(|device| gear::vendor_id(&device.device_id))
        .collect();
    let report = programs::report(&dir(app), &store.ignored(), &numbers);
    save(app, &report);
    Ok(report)
}

/// Compares every installed program with winget's index. Read-only.
#[tauri::command]
pub async fn programs_check(app: AppHandle) -> Result<ProgramsReport, String> {
    jobs::blocking(move || {
        let state = app.state::<ProgramState>();
        let _guard = state.busy.lock().unwrap_or_else(|held| held.into_inner());
        let job = app
            .state::<Jobs>()
            .begin(&app, "programCheck", "Check program updates");
        job.progress(None, "Comparing your programs with the newest versions");
        match check(&app) {
            Ok(report) => {
                let count = report
                    .programs
                    .iter()
                    .filter(|program| program.outdated && !program.ignored)
                    .count();
                let summary = match count {
                    0 => "No program updates found.".to_owned(),
                    1 => "1 program update found.".to_owned(),
                    count => format!("{count} program updates found."),
                };
                job.finish(true, summary, None);
                Ok(report)
            }
            Err(error) => {
                job.finish(false, error.clone(), None);
                Err(error)
            }
        }
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramResult {
    pub id: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramsUpdated {
    pub results: Vec<ProgramResult>,
    /// The list after the updates.
    pub report: ProgramsReport,
}

/// Updates these programs through winget.
#[tauri::command]
pub async fn programs_update(app: AppHandle, ids: Vec<String>) -> Result<ProgramsUpdated, String> {
    if ids.is_empty() {
        return Err("Select at least one program.".into());
    }
    jobs::blocking(move || {
        let state = app.state::<ProgramState>();
        let _guard = state.busy.lock().unwrap_or_else(|held| held.into_inner());
        let last: Option<ProgramsReport> = crate::store::read(&last_path(&app)).ok().flatten();
        let known = |id: &str| {
            last.as_ref()
                .and_then(|report| report.programs.iter().find(|program| program.id == id))
        };
        let title = match ids.as_slice() {
            [id] => format!(
                "Update {}",
                known(id).map_or(id.as_str(), |p| p.name.as_str())
            ),
            ids => format!("Update {} programs", ids.len()),
        };
        let job = app.state::<Jobs>().begin(&app, "programUpdate", title);
        let store = DriverStore::new(dir(&app));
        let audit = app.state::<AuditService>();
        let mut results = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            let program = known(id);
            let name = program.map_or_else(|| id.clone(), |program| program.name.clone());
            job.progress(
                Some(index as f32 / ids.len() as f32 * 100.0),
                format!("Updating {name} ({} of {})", index + 1, ids.len()),
            );
            let result = programs::update(id);
            let (ok, message) = match result {
                Ok(message) => (true, message),
                Err(message) => (false, message),
            };
            let _ = store.record(&HistoryEntry {
                id: new_id("program"),
                at_ms: now_ms(),
                kind: HistoryKind::Program,
                title: name.clone(),
                detail: message.clone(),
                ok,
                device_id: None,
                old_version: program.map(|program| program.installed.clone()),
                new_version: program.map(|program| program.latest.clone()),
                backup_id: None,
                old_inf: None,
                new_inf: None,
                rolled_back: false,
            });
            audit.record(
                "programs.update",
                "end",
                Privilege::Standard,
                if ok {
                    AuditOutcome::Success
                } else {
                    AuditOutcome::Failure
                },
                audit.hash_path(id),
                "medium",
                format!("{name}: {message}"),
            );
            results.push(ProgramResult {
                id: id.clone(),
                ok,
                message,
            });
        }
        job.progress(Some(98.0), "Reading the new versions");
        let report = check(&app);
        let ok = results.iter().filter(|result| result.ok).count();
        let summary = match results.as_slice() {
            [one] => one.message.clone(),
            all => format!("{ok} of {} programs updated.", all.len()),
        };
        job.finish(ok > 0, summary, None);
        Ok(ProgramsUpdated {
            results,
            report: report?,
        })
    })
    .await
}

/// Hides the updates of a program, or shows them again.
#[tauri::command]
pub async fn programs_set_ignored(
    app: AppHandle,
    id: String,
    ignore: bool,
) -> Result<Option<ProgramsReport>, String> {
    jobs::blocking(move || {
        DriverStore::new(dir(&app))
            .set_ignored(&programs::ignore_id(&id), ignore)
            .map_err(|error| error.to_string())?;
        let mut last: Option<ProgramsReport> = crate::store::read(&last_path(&app)).ok().flatten();
        if let Some(report) = last.as_mut() {
            for program in report
                .programs
                .iter_mut()
                .filter(|program| program.id == id)
            {
                program.ignored = ignore;
            }
            save(&app, report);
        }
        Ok(last)
    })
    .await
}
