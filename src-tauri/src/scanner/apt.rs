use super::super::blocklist::is_protected;
use super::super::models::{AppSource, InstalledApp};
use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone)]
struct DesktopEntry {
    path: PathBuf,
    name: String,
    icon: Option<String>,
}

fn desktop_entries() -> Vec<DesktopEntry> {
    let mut dirs = vec![PathBuf::from("/usr/share/applications")];
    if let Some(home) = env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let mut entries = Vec::new();
    for dir in dirs {
        let Ok(files) = fs::read_dir(dir) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(contents) = fs::read_to_string(&path) else {
                continue;
            };
            let mut name = None;
            let mut icon = None;
            for line in contents.lines() {
                if name.is_none() {
                    name = line.strip_prefix("Name=").map(str::trim);
                }
                if let Some(value) = line.strip_prefix("Icon=") {
                    icon = Some(value.trim().to_owned());
                }
            }
            let stem = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let name = name
                .filter(|value| !value.is_empty())
                .unwrap_or(&stem)
                .to_owned();
            entries.push(DesktopEntry { path, name, icon });
        }
    }
    entries
}

fn package_owners(paths: &[PathBuf]) -> Result<HashMap<PathBuf, String>, String> {
    let mut owners = HashMap::new();
    for chunk in paths.chunks(128) {
        let mut command = Command::new("dpkg-query");
        command.arg("-S").args(chunk);
        command
            .env("LC_ALL", "C")
            .env("DEBIAN_FRONTEND", "noninteractive");
        let output = command
            .output()
            .map_err(|error| format!("Unable to map desktop files to APT packages: {error}"))?;
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let Some((package, path)) = line.split_once(": ") else {
                continue;
            };
            let package = package.split(',').next().unwrap_or(package).trim();
            let package = package.split(':').next().unwrap_or(package);
            owners.insert(PathBuf::from(path), package.to_owned());
        }
    }
    Ok(owners)
}

fn resolve_icon(icon: Option<&str>) -> Option<String> {
    let icon = icon?;
    let path = Path::new(icon);
    if path.is_absolute() && path.is_file() {
        return Some(icon.to_owned());
    }
    let roots = [
        "/usr/share/icons/hicolor/48x48/apps",
        "/usr/share/icons/hicolor/64x64/apps",
        "/usr/share/icons/hicolor/128x128/apps",
        "/usr/share/icons/hicolor/256x256/apps",
        "/usr/share/icons/hicolor/scalable/apps",
        "/usr/share/pixmaps",
    ];
    for root in roots {
        for extension in ["", ".png", ".svg", ".xpm"] {
            let candidate = Path::new(root).join(format!("{icon}{extension}"));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn parse_installed(
    text: &str,
    by_package: &HashMap<String, DesktopEntry>,
    show_system: bool,
) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 5 || fields[4].trim() != "install ok installed" {
            continue;
        }
        let package = fields[0].trim();
        let desktop = by_package.get(&package.to_lowercase());
        let is_system = desktop.is_none();
        if is_system && !show_system {
            continue;
        }
        let name = desktop
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| package.to_owned());
        let size_bytes = fields[3]
            .trim()
            .parse::<u64>()
            .ok()
            .and_then(|size_kib| size_kib.checked_mul(1024));
        apps.push(InstalledApp {
            id: format!("apt:{package}"),
            name,
            package_name: package.to_owned(),
            source: AppSource::Apt,
            version: fields[1].trim().to_owned(),
            arch: Some(fields[2].trim().to_owned()),
            size_bytes,
            icon_path: desktop.and_then(|entry| resolve_icon(entry.icon.as_deref())),
            desktop_file: desktop.map(|entry| entry.path.to_string_lossy().into_owned()),
            executable_path: None,
            is_protected: is_protected(package),
            is_system_package: is_system,
        });
    }
    apps.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    apps
}

pub fn scan(show_system: bool) -> Result<Vec<InstalledApp>, String> {
    let output = Command::new("dpkg-query")
        .args([
            "-W",
            "-f=${Package}\t${Version}\t${Architecture}\t${Installed-Size}\t${Status}\n",
        ])
        .env("LC_ALL", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .output()
        .map_err(|error| format!("dpkg-query unavailable: {error}"))?;
    if !output.status.success() {
        return Err("Unable to query installed APT packages".to_owned());
    }

    let entries = desktop_entries();
    let paths = entries
        .iter()
        .map(|entry| entry.path.clone())
        .collect::<Vec<_>>();
    let owners = package_owners(&paths)?;
    let mut by_package = HashMap::new();
    for entry in &entries {
        let package = owners.get(&entry.path).map(String::as_str).or_else(|| {
            entry
                .path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|stem| !stem.is_empty())
        });
        if let Some(package) = package {
            by_package
                .entry(package.to_lowercase())
                .or_insert_with(|| entry.clone());
        }
    }

    Ok(parse_installed(
        &String::from_utf8_lossy(&output.stdout),
        &by_package,
        show_system,
    ))
}

#[cfg(test)]
mod tests {
    use super::parse_installed;
    use std::collections::HashMap;

    #[test]
    fn only_includes_fully_installed_packages() {
        let rows = "firefox\t1.0\tamd64\t1024\tinstall ok installed\nhalf-configured\t1.0\tamd64\t1024\tinstall ok unpacked\n";
        let apps = parse_installed(rows, &HashMap::new(), true);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].package_name, "firefox");
        assert!(apps[0].is_system_package);
    }

    #[test]
    fn hides_packages_without_desktop_entries_by_default() {
        let rows = "libc6\t1.0\tamd64\t1024\tinstall ok installed\n";
        assert!(parse_installed(rows, &HashMap::new(), false).is_empty());
        assert_eq!(parse_installed(rows, &HashMap::new(), true).len(), 1);
    }
}
