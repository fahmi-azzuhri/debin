pub mod blocklist;
mod commands;
mod copot_commands;
pub mod executor;
pub mod history;
pub mod models;
pub mod scanner;

use tauri::Manager;

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(copot_commands::PlanSnapshotStore::default())
        .setup(|app| {
            let icon = app.default_window_icon().cloned().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Ikon default Debin tidak ditemukan.",
                )
            })?;
            let window = app.get_webview_window("main").ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Window utama Debin tidak ditemukan.",
                )
            })?;
            window.set_icon(icon)?;
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_cli_deb_paths,
            commands::get_installed_launchers,
            commands::launch_installed_app,
            commands::check_debin_update,
            commands::is_debin_release_newer,
            commands::update_debin,
            commands::open_debin_release_notes,
            commands::export_diagnostic_report,
            commands::inspect_deb,
            commands::inspect_debs,
            commands::simulate_install,
            commands::install_deb,
            commands::uninstall_package,
            commands::repair_broken_packages,
            copot_commands::scan_installed_apps,
            copot_commands::flatpak_available,
            copot_commands::integrate_appimage,
            copot_commands::simulate_apt_uninstall,
            copot_commands::scan_leftovers,
            copot_commands::execute_uninstall,
            copot_commands::get_uninstall_history,
            copot_commands::read_uninstall_log,
            copot_commands::export_uninstall_report,
            copot_commands::open_location
        ])
        .run(tauri::generate_context!())
}
