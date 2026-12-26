mod commands;

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_cli_deb_path,
            commands::inspect_deb,
            commands::simulate_install,
            commands::install_deb,
            commands::uninstall_package
        ])
        .run(tauri::generate_context!())
}
