mod commands;

use tauri::Manager;

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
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
            commands::update_debin,
            commands::open_debin_release_notes,
            commands::export_diagnostic_report,
            commands::inspect_deb,
            commands::inspect_debs,
            commands::simulate_install,
            commands::install_deb,
            commands::uninstall_package
        ])
        .run(tauri::generate_context!())
}
