use super::super::models::{AppSource, LeftoverItem};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn normalize(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .replace(' ', "-")
        .replace('_', "-")
}

fn default_checked(category: &str) -> bool {
    matches!(category, "cache" | "desktop" | "appimage")
}

fn matches(candidate: &str, package_name: &str, app_name: &str, source: &AppSource) -> bool {
    let candidate = normalize(candidate);
    if candidate.len() < 4 {
        return [normalize(package_name), normalize(app_name)].contains(&candidate);
    }
    let mut names = vec![normalize(package_name), normalize(app_name)];
    names.push(normalize(app_name).replace('-', "_"));
    names.push(normalize(app_name).replace('_', "-"));
    if *source == AppSource::Flatpak {
        names.push(package_name.to_lowercase());
    }
    names.iter().any(|name| candidate == *name)
}

fn folder_size(path: &Path) -> Result<u64, String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Ok(metadata.len());
    }
    let mut entries = fs::read_dir(path).map_err(|error| error.to_string())?;
    entries.try_fold(0_u64, |total, entry| {
        let entry = entry.map_err(|error| error.to_string())?;
        total
            .checked_add(folder_size(&entry.path())?)
            .ok_or_else(|| "Leftover size exceeds supported limits".to_owned())
    })
}

pub fn scan(
    package_name: &str,
    app_name: &str,
    source: AppSource,
    appimage_path: Option<&str>,
) -> Result<Vec<LeftoverItem>, String> {
    let Some(home) = env::var_os("HOME") else {
        return Ok(Vec::new());
    };
    let home = PathBuf::from(home);
    let mut items = Vec::new();
    for (base, category) in [
        (home.join(".config"), "config"),
        (home.join(".cache"), "cache"),
        (home.join(".local/share"), "data"),
    ] {
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if matches(name, package_name, app_name, &source) {
                    items.push(LeftoverItem {
                        id: format!("{category}:{}", path.to_string_lossy()),
                        path: path.to_string_lossy().into_owned(),
                        category: category.to_owned(),
                        size_bytes: folder_size(&path)?,
                        default_checked: default_checked(category),
                    });
                }
            }
        }
    }
    if source == AppSource::Flatpak {
        let base = home.join(".var/app").join(package_name);
        if base.exists() {
            items.push(LeftoverItem {
                id: format!("appdata:{}", base.to_string_lossy()),
                path: base.to_string_lossy().into_owned(),
                category: "data".to_owned(),
                size_bytes: folder_size(&base)?,
                default_checked: false,
            });
        }
    }
    if source == AppSource::Appimage {
        let desktop_dir = home.join(".local/share/applications");
        if let Ok(entries) = fs::read_dir(desktop_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|extension| extension.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(contents) = fs::read_to_string(&path) else {
                    continue;
                };
                let exec = contents
                    .lines()
                    .find_map(|line| line.strip_prefix("Exec="))
                    .unwrap_or_default();
                if appimage_path.is_some_and(|appimage| exec.contains(appimage)) {
                    items.push(LeftoverItem {
                        id: format!("desktop:{}", path.to_string_lossy()),
                        path: path.to_string_lossy().into_owned(),
                        category: "desktop".to_owned(),
                        size_bytes: folder_size(&path)?,
                        default_checked: default_checked("desktop"),
                    });
                }
            }
        }
    }
    Ok(items)
}

pub fn strict_match(candidate: &str, package_name: &str, app_name: &str) -> bool {
    matches(candidate, package_name, app_name, &AppSource::Apt)
}

#[cfg(test)]
mod tests {
    use super::{default_checked, matches, strict_match};
    use crate::models::AppSource;

    #[test]
    fn short_names_need_exact_match() {
        assert!(matches("git", "git", "Git", &AppSource::Apt));
        assert!(!strict_match("github", "git", "Git"));
        assert!(!strict_match("vi", "vim", "Vi IMproved"));
    }

    #[test]
    fn long_names_do_not_use_fuzzy_matching() {
        assert!(strict_match("firefox", "firefox", "Firefox"));
        assert!(!strict_match("firefox-profile", "firefox", "Firefox"));
    }

    #[test]
    fn leftover_categories_have_safe_defaults() {
        assert!(default_checked("cache"));
        assert!(default_checked("desktop"));
        assert!(default_checked("appimage"));
        assert!(!default_checked("config"));
        assert!(!default_checked("data"));
    }
}
