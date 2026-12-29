use super::super::models::{AppSource, InstalledApp};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub fn scan() -> Result<Vec<InstalledApp>, String> {
    let Some(home) = env::var_os("HOME") else {
        return Ok(Vec::new());
    };
    let home = PathBuf::from(home);
    let dirs = [
        home.join("Applications"),
        home.join("Downloads"),
        home.join(".local/bin"),
    ];
    let desktop_dir = home.join(".local/share/applications");
    let mut apps = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|v| v.to_str()) != Some("AppImage") {
                continue;
            }
            let stem = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let desktop = find_desktop(&desktop_dir, &path);
            apps.push(InstalledApp {
                id: format!("appimage:{}", path.to_string_lossy()),
                name: stem.clone(),
                package_name: stem,
                source: AppSource::Appimage,
                version: "".to_owned(),
                arch: None,
                size_bytes: fs::metadata(&path).ok().map(|m| m.len()),
                icon_path: None,
                desktop_file: desktop,
                executable_path: Some(path.to_string_lossy().into_owned()),
                is_protected: false,
                is_system_package: false,
            });
        }
    }
    Ok(apps)
}

fn find_desktop(dir: &Path, appimage: &Path) -> Option<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    let target = appimage.to_string_lossy();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if text
            .lines()
            .any(|line| line.starts_with("Exec=") && line.contains(target.as_ref()))
        {
            return Some(path.to_string_lossy().into_owned());
        }
    }
    None
}
