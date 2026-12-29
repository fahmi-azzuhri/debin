use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub timestamp: String,
    pub app_name: String,
    pub package_name: String,
    pub source: String,
    pub version: String,
    pub mode: String,
    pub removed_leftovers: Vec<String>,
    pub exit_status: String,
    pub saved_log_path: Option<String>,
}

fn history_dir() -> Result<PathBuf, String> {
    let home = env::var_os("HOME").ok_or_else(|| "HOME unavailable".to_owned())?;
    let dir = PathBuf::from(home).join(".local/share/copot");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn history_file() -> Result<PathBuf, String> {
    Ok(history_dir()?.join("history.json"))
}

fn log_dir() -> Result<PathBuf, String> {
    let dir = history_dir()?.join("logs");
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

pub fn load() -> Result<Vec<HistoryEntry>, String> {
    let path = history_file()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn save(mut entry: HistoryEntry, logs: &[String]) -> Result<(), String> {
    let log_dir = log_dir()?;
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let slug = entry
        .package_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '-'
            }
        })
        .take(60)
        .collect::<String>();
    let log_path = log_dir.join(format!("{unique}-{slug}.log"));
    fs::write(&log_path, logs.join("\n")).map_err(|error| error.to_string())?;
    entry.saved_log_path = Some(log_path.to_string_lossy().into_owned());

    let mut entries = load()?;
    entries.insert(0, entry);
    entries.truncate(100);
    fs::write(
        history_file()?,
        serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn read_log(path: &str) -> Result<String, String> {
    let log_dir = log_dir()?;
    let allowed = fs::canonicalize(&log_dir).map_err(|error| error.to_string())?;
    let path = PathBuf::from(path);
    let canonical = fs::canonicalize(path).map_err(|error| error.to_string())?;
    if !canonical.starts_with(allowed) {
        return Err("Log path is outside the uninstall history directory".to_owned());
    }
    fs::read_to_string(canonical).map_err(|error| error.to_string())
}

pub fn redacted_report(entries: &[HistoryEntry]) -> String {
    let mut report = String::from("# Copot Diagnostic Report\n\n");
    let home = env::var("HOME").unwrap_or_default();
    for entry in entries {
        let line = format!(
            "- {} | {} ({}) | {} {} | {} | {}\n",
            entry.timestamp,
            entry.app_name,
            entry.package_name,
            entry.source,
            entry.version,
            entry.mode,
            entry.exit_status
        );
        report.push_str(&redact_home(&line, &home));
        for path in &entry.removed_leftovers {
            report.push_str(&format!("  - Cleaned: {}\n", redact_home(path, &home)));
        }
    }
    report
}

fn redact_home(value: &str, home: &str) -> String {
    if home.is_empty() || home == "/" {
        value.to_owned()
    } else {
        value.replace(home, "~")
    }
}

#[cfg(test)]
mod tests {
    use super::redact_home;

    #[test]
    fn replaces_home_paths_and_preserves_text_without_home() {
        assert_eq!(
            redact_home("/home/alice/.config/app", "/home/alice"),
            "~/.config/app"
        );
        assert_eq!(redact_home("diagnostic report", ""), "diagnostic report");
    }
}
