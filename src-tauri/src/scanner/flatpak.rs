use super::super::models::{AppSource, InstalledApp};
use std::{env, path::PathBuf, process::Command};

pub fn is_available() -> Result<bool, String> {
    match Command::new("flatpak").arg("--version").output() {
        Ok(output) => Ok(output.status.success()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Unable to check flatpak availability: {error}")),
    }
}

pub fn scan() -> Result<Vec<InstalledApp>, String> {
    if !is_available()? {
        return Ok(Vec::new());
    }
    let output = Command::new("flatpak")
        .args(["list", "--app", "--columns=application,name,version,size"])
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("Unable to run flatpak: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let mut apps = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.is_empty() {
            continue;
        }
        let id = fields.first().copied().unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let name = fields.get(1).copied().unwrap_or(id).trim();
        let version = fields.get(2).copied().unwrap_or("").trim();
        let size_bytes = fields.get(3).and_then(|value| parse_size(value.trim()));
        let desktop_file = desktop_file(id);
        apps.push(InstalledApp {
            id: format!("flatpak:{id}"),
            name: if name.is_empty() {
                id.to_owned()
            } else {
                name.to_owned()
            },
            package_name: id.to_owned(),
            source: AppSource::Flatpak,
            version: version.to_owned(),
            arch: None,
            size_bytes,
            icon_path: None,
            desktop_file,
            executable_path: None,
            is_protected: false,
            is_system_package: false,
        });
    }
    Ok(apps)
}

fn parse_size(value: &str) -> Option<u64> {
    if let Ok(bytes) = value.parse() {
        return Some(bytes);
    }
    let mut parts = value.split_whitespace();
    let amount: f64 = parts.next()?.replace(',', ".").parse().ok()?;
    let unit = parts.next()?.to_ascii_lowercase();
    let multiplier = match unit.as_str() {
        "b" | "byte" | "bytes" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0_f64.powi(2),
        "g" | "gb" | "gib" => 1024.0_f64.powi(3),
        "t" | "tb" | "tib" => 1024.0_f64.powi(4),
        _ => return None,
    };
    let bytes = amount * multiplier;
    (bytes.is_finite() && bytes >= 0.0 && bytes <= u64::MAX as f64).then_some(bytes as u64)
}

fn desktop_file(app_id: &str) -> Option<String> {
    let mut dirs = vec![PathBuf::from("/var/lib/flatpak/exports/share/applications")];
    if let Some(home) = env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/flatpak/exports/share/applications"));
    }

    dirs.into_iter()
        .map(|dir| dir.join(format!("{app_id}.desktop")))
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::parse_size;

    #[test]
    fn parses_flatpak_size_units() {
        assert_eq!(parse_size("1234"), Some(1234));
        assert_eq!(parse_size("1.5 MB"), Some(1_572_864));
        assert_eq!(parse_size("unknown"), None);
    }
}
