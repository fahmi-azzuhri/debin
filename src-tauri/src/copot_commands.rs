use crate::{
    executor::{apt_plan, pkexec, trash},
    history::store,
    models::{AptPlan, InstalledApp, LeftoverItem},
    scanner,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};
use tauri::{Emitter, State};

#[derive(Default)]
pub struct PlanSnapshotStore {
    snapshots: Mutex<HashMap<String, SavedPlan>>,
    next_id: AtomicU64,
}

#[derive(Clone)]
struct SavedPlan {
    package_name: String,
    purge: bool,
    plan: AptPlan,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanResponse {
    pub plan: AptPlan,
    pub snapshot_id: String,
}

#[tauri::command]
pub fn scan_installed_apps(show_system: bool) -> Result<Vec<InstalledApp>, String> {
    let mut apps = scanner::apt::scan(show_system)?;
    apps.extend(scanner::flatpak::scan()?);
    apps.extend(scanner::appimage::scan()?);
    Ok(apps)
}

#[tauri::command]
pub fn flatpak_available() -> Result<bool, String> {
    scanner::flatpak::is_available()
}

#[tauri::command]
pub fn integrate_appimage(path: String) -> Result<String, String> {
    scanner::appimage::integrate(&path)
}

#[tauri::command]
pub fn simulate_apt_uninstall(
    package_name: String,
    purge: bool,
    snapshots: State<'_, PlanSnapshotStore>,
) -> Result<PlanResponse, String> {
    if crate::blocklist::is_protected(&package_name) {
        return Err("This system package is protected and cannot be uninstalled".to_owned());
    }
    let plan = apt_plan::simulate(&package_name, purge)?;
    let snapshot_id = format!(
        "{}-{}",
        std::process::id(),
        snapshots.next_id.fetch_add(1, Ordering::Relaxed)
    );
    let mut saved = snapshots
        .snapshots
        .lock()
        .map_err(|_| "APT plan snapshot state is unavailable".to_owned())?;
    if saved.len() >= 64 {
        if let Some(oldest) = saved.keys().next().cloned() {
            saved.remove(&oldest);
        }
    }
    saved.insert(
        snapshot_id.clone(),
        SavedPlan {
            package_name,
            purge,
            plan: plan.clone(),
        },
    );
    Ok(PlanResponse { plan, snapshot_id })
}

#[tauri::command]
pub fn scan_leftovers(
    package_name: String,
    app_name: String,
    source: String,
    appimage_path: Option<String>,
) -> Result<Vec<LeftoverItem>, String> {
    let source = match source.as_str() {
        "apt" => crate::models::AppSource::Apt,
        "flatpak" => crate::models::AppSource::Flatpak,
        "appimage" => crate::models::AppSource::Appimage,
        _ => return Err("Unsupported application source".to_owned()),
    };
    scanner::leftovers::scan(&package_name, &app_name, source, appimage_path.as_deref())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub message: String,
    pub logs: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    step: u8,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LogEvent {
    stream: String,
    line: String,
}

fn emit_step(window: &tauri::Window, step: u8, logs: &mut Vec<String>) {
    if let Err(error) = window.emit("copot-operation-step", ProgressEvent { step }) {
        logs.push(format!("Progress update could not be sent: {error}"));
    }
}

fn output_result(output: pkexec::StreamOutput) -> UninstallResult {
    UninstallResult {
        success: output.success,
        exit_code: output.exit_code,
        message: if output.success {
            "Uninstall completed".to_owned()
        } else {
            "Uninstall failed".to_owned()
        },
        logs: output.logs,
    }
}

#[tauri::command]
pub fn execute_uninstall(
    window: tauri::Window,
    app: InstalledApp,
    mode: String,
    leftover_paths: Vec<String>,
    permanent: bool,
    remove_autoremove: bool,
    delete_flatpak_data: bool,
    snapshot_id: Option<String>,
    snapshots: State<'_, PlanSnapshotStore>,
) -> Result<UninstallResult, String> {
    if mode != "standard" && mode != "clean" {
        return Err("Unsupported uninstall mode".to_owned());
    }
    let app = find_installed_app(&app.id)?;
    if app.is_protected {
        return Err("This package is protected and cannot be uninstalled".to_owned());
    }
    let purge = mode == "clean";
    let cleanup_paths = if purge {
        validate_leftover_paths(&app, leftover_paths)?
    } else if leftover_paths.is_empty() {
        Vec::new()
    } else {
        return Err("Standard uninstall cannot clean leftover files".to_owned());
    };
    let flatpak_data_path =
        if app.source == crate::models::AppSource::Flatpak && purge && delete_flatpak_data {
            let home = std::env::var_os("HOME").ok_or_else(|| "HOME is unavailable".to_owned())?;
            let candidate = PathBuf::from(home).join(".var/app").join(&app.package_name);
            if candidate.exists() {
                Some(
                    validate_home_path(&candidate.to_string_lossy())?
                        .to_string_lossy()
                        .into_owned(),
                )
            } else {
                None
            }
        } else {
            None
        };
    let mut logs = Vec::new();
    let mut result;
    emit_step(&window, 1, &mut logs);

    if app.source == crate::models::AppSource::Apt {
        if crate::blocklist::is_protected(&app.package_name) {
            return Err("This system package is protected and cannot be uninstalled".to_owned());
        }
        let refreshed = apt_plan::simulate(&app.package_name, purge)?;
        let expected_id = snapshot_id
            .as_deref()
            .ok_or_else(|| "An APT plan must be reviewed before uninstalling".to_owned())?;
        let saved = snapshots
            .snapshots
            .lock()
            .map_err(|_| "APT plan snapshot state is unavailable".to_owned())?
            .get(expected_id)
            .cloned()
            .ok_or_else(|| {
                "PLAN_CHANGED: The reviewed APT plan expired. Review a fresh plan.".to_owned()
            })?;
        if saved.package_name != app.package_name
            || saved.purge != purge
            || !apt_plan::same_removal_lists(&saved.plan, &refreshed)
        {
            return Err("PLAN_CHANGED: The removal plan changed. Review the refreshed plan before continuing.".to_owned());
        }
        emit_step(&window, 2, &mut logs);
        let action = if purge { "purge" } else { "remove" };
        let mut event_errors = Vec::new();
        let output = pkexec::apt(&[action, "-y", &app.package_name], |stream, line| {
            if let Err(error) = window.emit(
                "copot-operation-log",
                LogEvent {
                    stream: stream.to_owned(),
                    line: line.to_owned(),
                },
            ) {
                event_errors.push(format!("Log update could not be sent: {error}"));
            }
        })
        .map_err(|e| e.to_string())?;
        result = output_result(output);
        logs.append(&mut result.logs);
        logs.append(&mut event_errors);
        if result.success && purge && remove_autoremove {
            let refreshed_autoremove = apt_plan::simulate_autoremove()?;
            if refreshed_autoremove != saved.plan.packages_to_autoremove {
                logs.push("Autoremove plan changed after uninstall; autoremove was not run. Review the current package plan.".to_owned());
            } else {
                let mut event_errors = Vec::new();
                let autoremove = pkexec::apt(&["autoremove", "-y"], |stream, line| {
                    if let Err(error) = window.emit(
                        "copot-operation-log",
                        LogEvent {
                            stream: stream.to_owned(),
                            line: line.to_owned(),
                        },
                    ) {
                        event_errors.push(format!("Log update could not be sent: {error}"));
                    }
                })
                .map_err(|e| e.to_string())?;
                let mut extra = output_result(autoremove);
                logs.append(&mut extra.logs);
                logs.append(&mut event_errors);
                result.success = extra.success;
                result.exit_code = extra.exit_code;
            }
        }
    } else if app.source == crate::models::AppSource::Flatpak {
        emit_step(&window, 2, &mut logs);
        let mut args = vec!["uninstall", "-y"];
        if purge && delete_flatpak_data {
            args.push("--delete-data");
        }
        args.push(&app.package_name);
        let mut event_errors = Vec::new();
        let output = pkexec::flatpak(&args, |stream, line| {
            if let Err(error) = window.emit(
                "copot-operation-log",
                LogEvent {
                    stream: stream.to_owned(),
                    line: line.to_owned(),
                },
            ) {
                event_errors.push(format!("Log update could not be sent: {error}"));
            }
        })
        .map_err(|e| e.to_string())?;
        result = output_result(output);
        logs.append(&mut result.logs);
        logs.append(&mut event_errors);
    } else {
        emit_step(&window, 2, &mut logs);
        let path = app
            .executable_path
            .as_deref()
            .ok_or_else(|| "AppImage path is unavailable".to_owned())?;
        let path = validate_home_path(path)?;
        let operation = if permanent {
            trash::permanent(&path.to_string_lossy())
        } else {
            trash::trash(&path.to_string_lossy())
        };
        let success = operation.is_ok();
        if let Err(error) = operation {
            logs.push(format!("AppImage cleanup failed: {error}"));
        }
        result = UninstallResult {
            success,
            exit_code: if success { Some(0) } else { Some(1) },
            message: "AppImage operation completed".to_owned(),
            logs: Vec::new(),
        };
    }

    let mut removed_paths = Vec::new();
    if result.success {
        if let Some(path) = &flatpak_data_path {
            if cleanup_paths.iter().any(|cleanup| cleanup == path) {
                removed_paths.push(path.clone());
            }
        }
    }
    emit_step(&window, 3, &mut logs);
    if result.success {
        for path in &cleanup_paths {
            if flatpak_data_path.as_deref() == Some(path.as_str()) {
                continue;
            }
            let cleaned = if permanent {
                trash::permanent(path)
            } else {
                trash::trash(path)
            };
            match cleaned {
                Ok(()) => removed_paths.push(path.clone()),
                Err(error) => {
                    logs.push(format!("Cleanup failed for {path}: {error}"));
                    result.success = false;
                    result.exit_code = Some(1);
                }
            }
        }
    }
    result.logs = logs;
    emit_step(&window, 4, &mut result.logs);

    if let Err(error) = store::save(
        store::HistoryEntry {
            timestamp: unix_timestamp()?,
            app_name: app.name,
            package_name: app.package_name,
            source: format!("{:?}", app.source).to_lowercase(),
            version: app.version,
            mode: mode,
            removed_leftovers: removed_paths,
            exit_status: if result.success {
                "success".to_owned()
            } else {
                "failed".to_owned()
            },
            saved_log_path: None,
        },
        &result.logs,
    ) {
        result
            .logs
            .push(format!("Uninstall history could not be saved: {error}"));
        result.message = if result.success {
            "Uninstall completed, but history could not be saved".to_owned()
        } else {
            "Uninstall failed, and history could not be saved".to_owned()
        };
    }
    Ok(result)
}

fn find_installed_app(id: &str) -> Result<InstalledApp, String> {
    let mut apps = scanner::apt::scan(true)?;
    apps.extend(scanner::flatpak::scan()?);
    apps.extend(scanner::appimage::scan()?);
    apps.into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| "The selected application is no longer installed".to_owned())
}

fn validate_leftover_paths(app: &InstalledApp, paths: Vec<String>) -> Result<Vec<String>, String> {
    let allowed = scanner::leftovers::scan(
        &app.package_name,
        &app.name,
        app.source.clone(),
        app.executable_path.as_deref(),
    )?
    .into_iter()
    .map(|item| item.path)
    .collect::<Vec<_>>();
    paths
        .into_iter()
        .map(|path| {
            if !allowed.iter().any(|candidate| candidate == &path) {
                return Err(
                    "A selected leftover is not associated with this application".to_owned(),
                );
            }
            validate_home_path(&path).map(|validated| validated.to_string_lossy().into_owned())
        })
        .collect()
}

fn validate_home_path(path: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or_else(|| "HOME is unavailable".to_owned())?;
    let home = std::fs::canonicalize(home).map_err(|error| error.to_string())?;
    let candidate = Path::new(path);
    if !candidate.is_absolute() || candidate.file_name().is_none() {
        return Err("Refusing to modify a path outside the user home directory".to_owned());
    }
    let parent = candidate
        .parent()
        .ok_or_else(|| "The selected path has no parent directory".to_owned())?;
    let canonical_parent = std::fs::canonicalize(parent).map_err(|error| error.to_string())?;
    if !canonical_parent.starts_with(&home) {
        return Err("Refusing to modify a path outside the user home directory".to_owned());
    }
    let validated = canonical_parent.join(
        candidate
            .file_name()
            .ok_or_else(|| "The selected path is invalid".to_owned())?,
    );
    std::fs::symlink_metadata(&validated).map_err(|error| error.to_string())?;
    Ok(validated)
}

fn unix_timestamp() -> Result<String, String> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();
    Ok(format!("{secs}"))
}

#[tauri::command]
pub fn get_uninstall_history() -> Result<Vec<store::HistoryEntry>, String> {
    store::load()
}

#[tauri::command]
pub fn read_uninstall_log(path: String) -> Result<String, String> {
    store::read_log(&path)
}

#[tauri::command]
pub fn export_uninstall_report(path: String) -> Result<(), String> {
    if !Path::new(&path).is_absolute() {
        return Err("Report destination must be an absolute path".to_owned());
    }
    let report = store::redacted_report(&store::load()?);
    if report.len() > 1_000_000 {
        return Err("Uninstall diagnostic report is too large to export".to_owned());
    }
    std::fs::write(path, report).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_location(path: String) -> Result<(), String> {
    let parent = std::path::Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or(path);
    let output = std::process::Command::new("gio")
        .arg("open")
        .arg(parent)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err("Unable to open location".to_owned())
    }
}
