use super::super::models::{AppSource, InstalledApp};
use std::{
    collections::{hash_map::DefaultHasher, HashSet},
    env, fs,
    hash::{Hash, Hasher},
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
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
    let mut paths = HashSet::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_appimage(&path) {
                continue;
            }
            paths.insert(path);
        }
    }
    if let Ok(entries) = fs::read_dir(&desktop_dir) {
        for entry in entries.flatten() {
            let Ok(contents) = fs::read_to_string(entry.path()) else {
                continue;
            };
            if let Some(path) = contents
                .lines()
                .find_map(|line| line.strip_prefix("TryExec="))
                .and_then(parse_quoted_exec_path)
                .map(PathBuf::from)
            {
                if path.starts_with(&home) && is_appimage(&path) && path.is_file() {
                    paths.insert(path);
                }
            }
        }
    }

    let mut apps = Vec::new();
    for path in paths {
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let desktop = find_desktop(&desktop_dir, &path);
        let icon_path = desktop
            .as_deref()
            .and_then(|desktop| fs::read_to_string(desktop).ok())
            .and_then(|contents| desktop_value(&contents, "Icon"))
            .filter(|icon| Path::new(icon).is_absolute());
        apps.push(InstalledApp {
            id: format!("appimage:{}", path.to_string_lossy()),
            name: stem.clone(),
            package_name: stem,
            source: AppSource::Appimage,
            version: "".to_owned(),
            arch: None,
            size_bytes: fs::metadata(&path).ok().map(|m| m.len()),
            icon_path,
            desktop_file: desktop,
            executable_path: Some(path.to_string_lossy().into_owned()),
            is_protected: false,
            is_system_package: false,
        });
    }
    Ok(apps)
}

fn parse_quoted_exec_path(value: &str) -> Option<String> {
    let mut value = value.strip_prefix('"')?.chars();
    let mut path = String::new();
    while let Some(character) = value.next() {
        match character {
            '"' => return Some(path.replace("%%", "%")),
            '\\' => path.push(value.next()?),
            _ => path.push(character),
        }
    }
    None
}

pub fn integrate(path: &str) -> Result<String, String> {
    let input = Path::new(path);
    let canonical =
        fs::canonicalize(input).map_err(|error| format!("Could not open the AppImage: {error}"))?;
    let home = env::var_os("HOME").ok_or_else(|| "HOME is unavailable".to_owned())?;
    let home =
        fs::canonicalize(home).map_err(|error| format!("Could not resolve HOME: {error}"))?;
    if !canonical.starts_with(&home) || !is_appimage(&canonical) {
        return Err("Choose an AppImage file inside your home folder.".to_owned());
    }

    let metadata = fs::metadata(&canonical).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("The AppImage path is not a regular file.".to_owned());
    }
    if metadata.permissions().mode() & 0o111 == 0 {
        return Err(
            "Make the AppImage executable before adding it to the applications menu.".to_owned(),
        );
    }
    if canonical
        .to_string_lossy()
        .chars()
        .any(|character| matches!(character, '\n' | '\r'))
    {
        return Err("AppImage paths cannot contain newline characters.".to_owned());
    }

    let offset = find_squashfs_offset(&canonical)?;
    let listing = unsquashfs(
        &canonical,
        offset,
        &["-lc", "-max-depth", "8"],
        None,
        16 * 1024 * 1024,
    )?;
    let files = String::from_utf8_lossy(&listing)
        .lines()
        .filter_map(normalize_squashfs_path)
        .collect::<Vec<_>>();

    let mut desktop_contents = None;
    for file in files.iter().filter(|file| file.ends_with(".desktop")) {
        let bytes = unsquashfs(&canonical, offset, &["-cat"], Some(file), 256 * 1024)?;
        if let Ok(contents) = String::from_utf8(bytes) {
            if crate::commands::desktop_entry_name(&contents).is_some() {
                desktop_contents = Some(contents);
                break;
            }
        }
    }
    let name = desktop_contents
        .as_deref()
        .and_then(crate::commands::desktop_entry_name)
        .unwrap_or_else(|| {
            canonical
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });

    let mut hasher = DefaultHasher::new();
    canonical.hash(&mut hasher);
    let key = format!("{:016x}", hasher.finish());
    let safe_name = slug(&name);
    let applications_dir = home.join(".local/share/applications");
    let icons_dir = home.join(".local/share/icons/debin");
    fs::create_dir_all(&applications_dir).map_err(|error| error.to_string())?;

    let icon_path = match desktop_contents
        .as_deref()
        .and_then(|contents| desktop_value(contents, "Icon"))
        .and_then(|icon| find_icon(&files, &icon))
    {
        Some(icon) => {
            let extension = Path::new(&icon)
                .extension()
                .and_then(|extension| extension.to_str())
                .filter(|extension| matches!(*extension, "png" | "svg" | "xpm"))
                .ok_or_else(|| "Unsupported embedded AppImage icon format.".to_owned())?;
            let bytes = unsquashfs(&canonical, offset, &["-cat"], Some(&icon), 2 * 1024 * 1024)?;
            fs::create_dir_all(&icons_dir).map_err(|error| error.to_string())?;
            let output_path = icons_dir.join(format!("{key}.{extension}"));
            fs::write(&output_path, bytes).map_err(|error| error.to_string())?;
            Some(output_path)
        }
        None => None,
    };

    let desktop_path = applications_dir.join(format!("{safe_name}-{key}.desktop"));
    let mut desktop = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={} %U\nTryExec={}\nTerminal=false\nCategories=Utility;\nStartupNotify=true\n",
        desktop_escape(&name),
        desktop_quote(&canonical.to_string_lossy()),
        desktop_quote(&canonical.to_string_lossy())
    );
    if let Some(icon_path) = icon_path {
        desktop.push_str(&format!("Icon={}\n", icon_path.to_string_lossy()));
    }
    fs::write(&desktop_path, desktop).map_err(|error| error.to_string())?;
    Ok(desktop_path.to_string_lossy().into_owned())
}

fn is_appimage(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("appimage"))
}

fn find_squashfs_offset(path: &Path) -> Result<u64, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut buffer = vec![0; 1024 * 1024 + 3];
    let mut carry = 0;
    let mut read_total = 0_u64;
    loop {
        let read = file
            .read(&mut buffer[carry..])
            .map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("No embedded SquashFS filesystem was found in this AppImage.".to_owned());
        }
        let available = carry + read;
        if let Some(index) = buffer[..available]
            .windows(4)
            .position(|window| window == b"hsqs" || window == b"sqsh")
        {
            return Ok(read_total - carry as u64 + index as u64);
        }
        carry = available.min(3);
        buffer.copy_within(available - carry..available, 0);
        read_total += read as u64;
    }
}

fn unsquashfs(
    image: &Path,
    offset: u64,
    options: &[&str],
    member: Option<&str>,
    output_limit: usize,
) -> Result<Vec<u8>, String> {
    let offset = offset.to_string();
    let mut command = Command::new("unsquashfs");
    command
        .arg("-quiet")
        .arg("-no-progress")
        .arg("-offset")
        .arg(offset)
        .args(options)
        .arg(image);
    if let Some(member) = member {
        command.arg(member);
    }
    let output = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start unsquashfs: {error}"))?;
    let mut output = output;
    let stdout = output
        .stdout
        .take()
        .ok_or_else(|| "Could not read AppImage metadata.".to_owned())?;
    let mut bytes = Vec::new();
    stdout
        .take(output_limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > output_limit {
        let _ = output.kill();
        let _ = output.wait();
        return Err("Embedded AppImage metadata is too large.".to_owned());
    }
    let status = output.wait().map_err(|error| error.to_string())?;
    if !status.success() {
        return Err("Could not read the embedded AppImage filesystem.".to_owned());
    }
    Ok(bytes)
}

fn normalize_squashfs_path(path: &str) -> Option<String> {
    let path = path.trim().trim_start_matches("./");
    let path = path.strip_prefix("squashfs-root/").unwrap_or(path);
    let path = Path::new(path);
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return None;
    }
    Some(path.to_string_lossy().into_owned())
}

fn desktop_value(contents: &str, key: &str) -> Option<String> {
    let mut in_entry = false;
    for line in contents.lines() {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if in_entry {
            if let Some(value) = line.strip_prefix(&format!("{key}=")) {
                let value = value.trim();
                if !value.is_empty()
                    && !value
                        .chars()
                        .any(|character| matches!(character, '\n' | '\r' | '\0'))
                {
                    return Some(value.to_owned());
                }
            }
        }
    }
    None
}

fn find_icon(files: &[String], icon: &str) -> Option<String> {
    let icon_path = Path::new(icon);
    if icon_path.is_absolute()
        || icon_path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return None;
    }
    let name = icon_path.file_name()?.to_str()?;
    let base = icon_path.file_stem()?.to_str()?;
    let candidates = [
        name.to_owned(),
        format!("{base}.png"),
        format!("{base}.svg"),
        format!("{base}.xpm"),
    ];
    files
        .iter()
        .find(|file| {
            let path = Path::new(file);
            let Some(filename) = path.file_name().and_then(|filename| filename.to_str()) else {
                return false;
            };
            let matching_name = candidates.iter().any(|candidate| candidate == filename);
            matching_name
                && (path
                    .components()
                    .any(|component| component.as_os_str() == "icons")
                    || path.starts_with("usr/share/pixmaps")
                    || path.parent().is_some_and(|parent| parent == Path::new(".")))
        })
        .cloned()
}

fn slug(value: &str) -> String {
    let slug = value
        .chars()
        .filter_map(|character| {
            if character.is_ascii_alphanumeric() {
                Some(character.to_ascii_lowercase())
            } else if character == ' ' || character == '-' || character == '_' {
                Some('-')
            } else {
                None
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_owned();
    if slug.is_empty() {
        "appimage".to_owned()
    } else {
        slug
    }
}

fn desktop_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "")
}

fn desktop_quote(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    )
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

#[cfg(test)]
mod tests {
    use super::{desktop_value, find_icon, normalize_squashfs_path, parse_quoted_exec_path, slug};

    #[test]
    fn parses_desktop_values_only_from_desktop_entry_section() {
        let contents = "[Desktop Entry]\nIcon=example\n[Desktop Action]\nIcon=wrong\n";
        assert_eq!(desktop_value(contents, "Icon").as_deref(), Some("example"));
    }

    #[test]
    fn rejects_unsafe_archive_paths_and_selects_embedded_icons() {
        assert_eq!(
            normalize_squashfs_path("squashfs-root/usr/share/icons/example.png"),
            Some("usr/share/icons/example.png".to_owned())
        );
        assert_eq!(normalize_squashfs_path("../outside.desktop"), None);
        assert_eq!(
            find_icon(
                &[
                    "usr/share/icons/hicolor/64x64/apps/example.png".to_owned(),
                    "usr/share/icons/hicolor/64x64/apps/other.png".to_owned(),
                ],
                "example"
            )
            .as_deref(),
            Some("usr/share/icons/hicolor/64x64/apps/example.png")
        );
    }

    #[test]
    fn creates_a_safe_desktop_file_slug() {
        assert_eq!(slug("Example App!"), "example-app");
        assert_eq!(slug("***"), "appimage");
    }

    #[test]
    fn parses_escaped_appimage_paths_from_generated_desktop_entries() {
        assert_eq!(
            parse_quoted_exec_path(r#""/home/user/My\\ App%%20.AppImage" %U"#).as_deref(),
            Some("/home/user/My\\ App%20.AppImage")
        );
    }
}
