use serde::Serialize;
use std::{
    cmp::Ordering,
    ffi::OsStr,
    fs,
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
};
use tauri::Emitter;

const LOCALE: &str = "C";
const DEBIAN_FRONTEND: &str = "noninteractive";

#[derive(Debug, Serialize)]
pub struct DebMetadata {
    pub package: String,
    pub version: String,
    pub architecture: String,
    pub system_arch: String,
    pub arch_compatible: bool,
    pub architecture_warning: Option<String>,
    pub maintainer: String,
    pub description: String,
    pub file_size_bytes: u64,
    pub installed_version: Option<String>,
    pub version_status: Option<PackageVersionStatus>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageVersionStatus {
    Newer,
    Same,
    Older,
}

#[derive(Debug, Serialize)]
pub struct SimulatedPackage {
    pub package: String,
    pub version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SimulationResult {
    pub dependencies: Vec<SimulatedPackage>,
    pub dependencies_satisfied: bool,
    pub changes: Vec<PackageChange>,
    pub has_downgrades: bool,
    pub download_size_bytes: Option<u64>,
    pub disk_space_change_bytes: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PackageChange {
    pub package: String,
    pub version: Option<String>,
    pub installed_version: Option<String>,
    pub action: PackageAction,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageAction {
    Install,
    Upgrade,
    Downgrade,
    Reinstall,
    Remove,
}

#[derive(Debug, Serialize)]
pub struct InstallResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
struct InstallLog {
    stream: &'static str,
    line: String,
    progress: Option<u8>,
}

struct ReadOutput {
    text: String,
    event_error: Option<String>,
}

#[tauri::command]
pub fn get_cli_deb_paths() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .filter(|argument| Path::new(argument).extension() == Some(OsStr::new("deb")))
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

#[tauri::command]
pub fn inspect_deb(path: String) -> Result<DebMetadata, String> {
    inspect_deb_metadata(&path)
}

#[tauri::command]
pub fn inspect_debs(paths: Vec<String>) -> Result<Vec<DebMetadata>, String> {
    if paths.is_empty() {
        return Err("Pilih setidaknya satu file .deb.".to_owned());
    }

    let mut packages = std::collections::HashSet::new();
    paths
        .iter()
        .map(|path| {
            let metadata = inspect_deb_metadata(path)?;
            if !packages.insert(metadata.package.clone()) {
                return Err(format!(
                    "Pilih hanya satu versi untuk paket {}.",
                    metadata.package
                ));
            }
            Ok(metadata)
        })
        .collect()
}

fn inspect_deb_metadata(path: &str) -> Result<DebMetadata, String> {
    let path = canonical_deb_path(&path)?;

    // Validate the archive first, then read individual control fields to preserve descriptions.
    run_checked("dpkg-deb", &[OsStr::new("-I"), path.as_os_str()])?;
    let package = deb_control_field(&path, "Package")?;
    let version = deb_control_field(&path, "Version")?;
    let architecture = deb_control_field(&path, "Architecture")?;
    let maintainer = deb_control_field(&path, "Maintainer")?;
    let description = normalize_description(&deb_control_field(&path, "Description")?);
    let system_arch = run_checked("dpkg", &[OsStr::new("--print-architecture")])?
        .trim()
        .to_owned();

    if package.is_empty() || version.is_empty() || architecture.is_empty() {
        return Err("Metadata paket tidak lengkap atau file .deb tidak valid.".to_owned());
    }
    if system_arch.is_empty() {
        return Err("Arsitektur komputer tidak dapat diketahui.".to_owned());
    }

    let arch_compatible = architecture == "all" || architecture == system_arch;
    let architecture_warning = (!arch_compatible).then(|| {
        format!(
            "Paket ini dibuat untuk arsitektur {architecture}, sedangkan komputer Anda menggunakan {system_arch}."
        )
    });

    let installed_version = installed_version(&package)?;
    let version_status = installed_version
        .as_deref()
        .map(|installed| compare_debian_versions(installed, &version))
        .transpose()?
        .map(|ordering| match ordering {
            Ordering::Less => PackageVersionStatus::Newer,
            Ordering::Equal => PackageVersionStatus::Same,
            Ordering::Greater => PackageVersionStatus::Older,
        });

    Ok(DebMetadata {
        package: package.clone(),
        version,
        architecture,
        system_arch,
        arch_compatible,
        architecture_warning,
        maintainer,
        description,
        file_size_bytes: fs::metadata(&path)
            .map_err(|error| format!("Ukuran file .deb tidak dapat dibaca: {error}"))?
            .len(),
        installed_version,
        version_status,
    })
}

#[tauri::command]
pub fn simulate_install(paths: Vec<String>) -> Result<SimulationResult, String> {
    let paths = canonical_deb_paths(&paths)?;
    let target_packages = paths
        .iter()
        .map(|path| deb_control_field(path, "Package"))
        .collect::<Result<std::collections::HashSet<_>, _>>()?;
    let mut arguments = vec![OsStr::new("-s"), OsStr::new("install")];
    arguments.extend(paths.iter().map(|path| path.as_os_str()));
    let simulation = command_output("apt-get", &arguments)?;

    if !simulation.status.success() {
        return Err(friendly_error(&output_text(&simulation), None));
    }

    let changes = output_text(&simulation)
        .lines()
        .filter_map(parse_simulated_change)
        .map(classify_package_change)
        .collect::<Result<Vec<_>, _>>()?;
    let dependencies = changes
        .iter()
        .filter(|change| {
            !target_packages.contains(&change.package)
                && !matches!(change.action, PackageAction::Remove)
        })
        .map(|change| SimulatedPackage {
            package: change.package.clone(),
            version: change.version.clone(),
        })
        .collect::<Vec<_>>();

    let has_downgrades = changes
        .iter()
        .any(|change| matches!(change.action, PackageAction::Downgrade));
    let mut estimate_arguments = vec![OsStr::new("--print-uris"), OsStr::new("--yes")];
    if has_downgrades {
        estimate_arguments.push(OsStr::new("--allow-downgrades"));
    }
    estimate_arguments.push(OsStr::new("install"));
    estimate_arguments.extend(paths.iter().map(|path| path.as_os_str()));
    let estimates = command_output("apt-get", &estimate_arguments)?;
    if !estimates.status.success() {
        return Err(friendly_error(&output_text(&estimates), None));
    }
    let estimates = output_text(&estimates);

    Ok(SimulationResult {
        dependencies_satisfied: dependencies.is_empty(),
        dependencies,
        changes,
        has_downgrades,
        download_size_bytes: parse_apt_download_size(&estimates),
        disk_space_change_bytes: parse_disk_space_change(&estimates),
    })
}

#[tauri::command]
pub async fn install_deb(
    window: tauri::Window,
    paths: Vec<String>,
) -> Result<InstallResult, String> {
    run_in_background(move || {
        let paths = canonical_deb_paths(&paths)?;
        let reinstall = if paths.len() == 1 {
            let package_name = deb_control_field(&paths[0], "Package")?;
            installed_version(&package_name)?.is_some()
        } else {
            false
        };
        let mut arguments = vec![OsStr::new("install")];
        if reinstall {
            arguments.push(OsStr::new("--reinstall"));
        }
        arguments.push(OsStr::new("-y"));
        arguments.extend(paths.iter().map(|path| path.as_os_str()));

        run_privileged_apt(window, &arguments, "install")
    })
    .await
}

#[tauri::command]
pub async fn uninstall_package(
    window: tauri::Window,
    package_name: String,
) -> Result<InstallResult, String> {
    run_in_background(move || {
        if !is_valid_package_name(&package_name) {
            return Err("Nama paket tidak valid.".to_owned());
        }

        run_privileged_apt(
            window,
            &[
                OsStr::new("remove"),
                OsStr::new("-y"),
                OsStr::new("--"),
                OsStr::new(&package_name),
            ],
            "remove",
        )
    })
    .await
}

async fn run_in_background(
    action: impl FnOnce() -> Result<InstallResult, String> + Send + 'static,
) -> Result<InstallResult, String> {
    tauri::async_runtime::spawn_blocking(action)
        .await
        .map_err(|error| format!("Proses installer berhenti secara tidak terduga: {error}"))?
}

fn run_privileged_apt(
    window: tauri::Window,
    arguments: &[&OsStr],
    operation: &str,
) -> Result<InstallResult, String> {
    let mut child = Command::new("pkexec")
        .arg("env")
        .arg(format!("LC_ALL={LOCALE}"))
        .arg(format!("DEBIAN_FRONTEND={DEBIAN_FRONTEND}"))
        .arg("apt-get")
        .arg("-o")
        .arg("APT::Status-Fd=1")
        .args(arguments)
        .env("LC_ALL", LOCALE)
        .env("DEBIAN_FRONTEND", DEBIAN_FRONTEND)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                "PolicyKit (pkexec) tidak ditemukan. Pastikan policykit-1 terpasang.".to_owned()
            } else {
                format!("Installer tidak dapat dijalankan: {error}")
            }
        })?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Output installer tidak dapat dibaca.".to_owned())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Log error installer tidak dapat dibaca.".to_owned())?;

    let stdout_reader = spawn_log_reader(stdout, window.clone(), "stdout");
    let stderr_reader = spawn_log_reader(stderr, window, "stderr");

    let status = wait_for_child(&mut child)?;
    let stdout = join_log_reader(stdout_reader)?;
    let stderr = join_log_reader(stderr_reader)?;
    let combined_output = format!("{}\n{}", stdout.text, stderr.text);
    let event_error = stdout.event_error.or(stderr.event_error);

    if status.success() {
        let message = if operation == "remove" {
            if event_error.is_some() {
                "Paket berhasil dihapus, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi."
            } else {
                "Paket berhasil dihapus."
            }
        } else if event_error.is_some() {
            "Instalasi berhasil, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi."
        } else {
            "Instalasi berhasil."
        };
        return Ok(InstallResult {
            success: true,
            exit_code: status.code(),
            message: message.to_owned(),
        });
    }

    Ok(InstallResult {
        success: false,
        exit_code: status.code(),
        message: friendly_error(&combined_output, status.code()),
    })
}

fn is_valid_package_name(package_name: &str) -> bool {
    let mut characters = package_name.chars();
    matches!(characters.next(), Some('a'..='z' | '0'..='9'))
        && characters.all(|character| matches!(character, 'a'..='z' | '0'..='9' | '+' | '.' | '-'))
}

fn canonical_deb_path(path: &str) -> Result<PathBuf, String> {
    let input = Path::new(path);
    if input.extension() != Some(OsStr::new("deb")) {
        return Err("Pilih file dengan ekstensi .deb.".to_owned());
    }
    let canonical_path = fs::canonicalize(input)
        .map_err(|error| format!("File .deb tidak dapat dibuka: {error}"))?;
    if !canonical_path.is_file() {
        return Err("Path yang dipilih bukan file .deb.".to_owned());
    }
    Ok(canonical_path)
}

fn canonical_deb_paths(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    if paths.is_empty() {
        return Err("Pilih setidaknya satu file .deb.".to_owned());
    }

    let canonical_paths = paths
        .iter()
        .map(|path| canonical_deb_path(path))
        .collect::<Result<Vec<_>, _>>()?;
    let mut packages = std::collections::HashSet::new();
    for path in &canonical_paths {
        let package = deb_control_field(path, "Package")?;
        if !packages.insert(package.clone()) {
            return Err(format!("Pilih hanya satu file untuk paket {package}."));
        }
    }
    Ok(canonical_paths)
}

fn deb_control_field(path: &Path, field: &str) -> Result<String, String> {
    let output = command_output(
        "dpkg-deb",
        &[OsStr::new("-f"), path.as_os_str(), OsStr::new(field)],
    )?;
    if !output.status.success() {
        return Err(friendly_error(&output_text(&output), None));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

fn normalize_description(description: &str) -> String {
    description
        .lines()
        .map(|line| {
            let line = line.trim_start();
            if line == "." {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn installed_version(package: &str) -> Result<Option<String>, String> {
    let format = OsStr::new("-f=${db:Status-Status}\\t${Version}");
    let output = command_output(
        "dpkg-query",
        &[
            OsStr::new("-W"),
            format,
            OsStr::new("--"),
            OsStr::new(package),
        ],
    )?;
    if !output.status.success() {
        let error = output_text(&output);
        if error.to_ascii_lowercase().contains("no packages found") {
            return Ok(None);
        }
        return Err(friendly_error(&error, None));
    }

    let result = String::from_utf8_lossy(&output.stdout);
    let mut fields = result.trim().splitn(2, '\t');
    let status = fields
        .next()
        .ok_or_else(|| "Status paket tidak dapat dibaca dari dpkg-query.".to_owned())?;
    let version = fields
        .next()
        .ok_or_else(|| "Versi paket tidak dapat dibaca dari dpkg-query.".to_owned())?;
    if status == "installed" && !version.is_empty() {
        Ok(Some(version.to_owned()))
    } else {
        Ok(None)
    }
}

struct ParsedPackageChange {
    package: String,
    version: Option<String>,
    installed_version: Option<String>,
    remove: bool,
}

fn parse_simulated_change(line: &str) -> Option<ParsedPackageChange> {
    let (remove, remainder) = if let Some(remainder) = line.strip_prefix("Inst ") {
        (false, remainder)
    } else if let Some(remainder) = line.strip_prefix("Remv ") {
        (true, remainder)
    } else {
        return None;
    };
    let package = remainder.split_whitespace().next()?.to_owned();
    let installed_version = remainder
        .split_once('(')
        .map(|(installed, _)| installed)
        .unwrap_or(remainder)
        .split_once('[')
        .and_then(|(_, version)| version.split_once(']'))
        .map(|(version, _)| version.to_owned());
    let version = if remove {
        installed_version.clone()
    } else {
        remainder
            .split_once('(')
            .and_then(|(_, details)| details.split_whitespace().next())
            .map(str::to_owned)
    };
    Some(ParsedPackageChange {
        package,
        version,
        installed_version,
        remove,
    })
}

fn classify_package_change(change: ParsedPackageChange) -> Result<PackageChange, String> {
    let action = if change.remove {
        PackageAction::Remove
    } else if let Some(installed_version) = change.installed_version.as_deref() {
        let candidate_version = change.version.as_deref().ok_or_else(|| {
            format!(
                "Versi paket {} tidak dapat dibaca dari simulasi APT.",
                change.package
            )
        })?;
        match compare_debian_versions(installed_version, candidate_version)? {
            Ordering::Less => PackageAction::Upgrade,
            Ordering::Greater => PackageAction::Downgrade,
            Ordering::Equal => PackageAction::Reinstall,
        }
    } else {
        PackageAction::Install
    };

    Ok(PackageChange {
        package: change.package,
        version: change.version,
        installed_version: change.installed_version,
        action,
    })
}

fn compare_debian_versions(left: &str, right: &str) -> Result<Ordering, String> {
    for (comparison, ordering) in [("lt", Ordering::Less), ("gt", Ordering::Greater)] {
        let output = command_output(
            "dpkg",
            &[
                OsStr::new("--compare-versions"),
                OsStr::new(left),
                OsStr::new(comparison),
                OsStr::new(right),
            ],
        )?;
        match output.status.code() {
            Some(0) => return Ok(ordering),
            Some(1) => {}
            _ => {
                return Err(format!(
                    "Versi paket tidak dapat dibandingkan: {left} dan {right}."
                ));
            }
        }
    }
    Ok(Ordering::Equal)
}

fn parse_apt_download_size(output: &str) -> Option<u64> {
    let mut total = 0_u64;
    for line in output.lines().filter(|line| line.starts_with('\'')) {
        let mut fields = line.split_whitespace();
        let uri = fields.next()?.trim_matches('\'');
        let _filename = fields.next()?;
        let size = fields.next()?.parse::<u64>().ok()?;
        if !uri.starts_with("file:") {
            total = total.checked_add(size)?;
        }
    }
    Some(total)
}

fn parse_disk_space_change(output: &str) -> Option<i64> {
    let line = output
        .lines()
        .find(|line| line.trim_start().starts_with("After this operation, "))?
        .trim();
    let details = line.strip_prefix("After this operation, ")?;
    let mut fields = details.split_whitespace();
    let amount = fields.next()?.parse::<f64>().ok()?;
    let unit = fields.next()?;
    let remaining = fields.collect::<Vec<_>>().join(" ");
    let multiplier = match unit {
        "B" => 1.0,
        "kB" => 1_000.0,
        "MB" => 1_000_000.0,
        "GB" => 1_000_000_000.0,
        "TB" => 1_000_000_000_000.0,
        _ => return None,
    };
    let bytes = amount * multiplier;
    if !bytes.is_finite() || bytes > i64::MAX as f64 {
        return None;
    }
    let bytes = bytes.round() as i64;
    if remaining.ends_with("disk space will be freed.") {
        Some(-bytes)
    } else if remaining.ends_with("disk space will be used.")
        || remaining.ends_with("additional disk space will be used.")
    {
        Some(bytes)
    } else {
        None
    }
}

fn command_output(program: &str, arguments: &[&OsStr]) -> Result<std::process::Output, String> {
    Command::new(program)
        .args(arguments)
        .env("LC_ALL", LOCALE)
        .env("DEBIAN_FRONTEND", DEBIAN_FRONTEND)
        .output()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                format!("Perintah sistem {program} tidak ditemukan.")
            } else {
                format!("Perintah {program} tidak dapat dijalankan: {error}")
            }
        })
}

fn output_text(output: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn run_checked(program: &str, arguments: &[&OsStr]) -> Result<String, String> {
    let output = command_output(program, arguments)?;
    if !output.status.success() {
        return Err(friendly_error(&output_text(&output), None));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn friendly_error(output: &str, exit_code: Option<i32>) -> String {
    let normalized = output.to_ascii_lowercase();
    if normalized.contains("error executing command as another user")
        || normalized.contains("no authentication agent")
    {
        return "Agen autentikasi (PolicyKit) tidak ditemukan di sistem ini.".to_owned();
    }
    if matches!(exit_code, Some(126 | 127)) {
        return "Autentikasi dibatalkan. Tidak ada perubahan pada sistem.".to_owned();
    }
    if normalized.contains("could not get lock")
        || normalized.contains("dpkg/lock")
        || normalized.contains("lock-frontend")
    {
        return "Proses instalasi lain sedang berjalan. Tutup aplikasi update/installer lain lalu coba lagi."
            .to_owned();
    }
    if normalized.contains("temporary failure resolving") || normalized.contains("failed to fetch")
    {
        return "Gagal mengunduh komponen pendukung. Periksa koneksi internet Anda.".to_owned();
    }
    if normalized.contains("cancelled")
        || normalized.contains("canceled")
        || normalized.contains("was cancelled")
    {
        return "Autentikasi dibatalkan. Tidak ada perubahan pada sistem.".to_owned();
    }

    "Operasi paket gagal. Periksa detail log untuk informasi lebih lanjut.".to_owned()
}

fn spawn_log_reader<R>(
    reader: R,
    window: tauri::Window,
    stream: &'static str,
) -> thread::JoinHandle<io::Result<ReadOutput>>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut text = String::new();
        let mut event_error = None;
        let mut bytes = Vec::new();

        loop {
            bytes.clear();
            let read = reader.read_until(b'\n', &mut bytes)?;
            if read == 0 {
                break;
            }

            let line = String::from_utf8_lossy(&bytes);
            text.push_str(&line);
            let display_line = line
                .trim_end_matches(|character| character == '\r' || character == '\n')
                .to_owned();
            let progress = parse_apt_progress(&display_line);
            if let Err(error) = window.emit(
                "install-log",
                InstallLog {
                    stream,
                    line: display_line,
                    progress,
                },
            ) {
                if event_error.is_none() {
                    event_error = Some(error.to_string());
                }
            }
        }

        Ok(ReadOutput { text, event_error })
    })
}

fn parse_apt_progress(line: &str) -> Option<u8> {
    let fields = line.splitn(5, ':').collect::<Vec<_>>();
    let percentage = match fields.first().copied()? {
        "pmstatus" => fields.get(2)?,
        "dlstatus" => fields.get(3)?,
        _ => return None,
    }
    .parse::<f32>()
    .ok()?;

    percentage
        .is_finite()
        .then(|| percentage.round().clamp(0.0, 100.0) as u8)
}

fn wait_for_child(child: &mut Child) -> Result<ExitStatus, String> {
    match child.wait() {
        Ok(status) => Ok(status),
        Err(error) => {
            if let Err(kill_error) = child.kill() {
                eprintln!("Tidak dapat menghentikan installer setelah wait gagal: {kill_error}");
            }
            if let Err(wait_error) = child.wait() {
                eprintln!("Tidak dapat menunggu proses installer berhenti: {wait_error}");
            }
            Err(format!(
                "Status proses installer tidak dapat dibaca: {error}"
            ))
        }
    }
}

fn join_log_reader(
    reader: thread::JoinHandle<io::Result<ReadOutput>>,
) -> Result<ReadOutput, String> {
    match reader.join() {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(error)) => Err(format!("Log installer tidak dapat dibaca: {error}")),
        Err(_) => Err("Proses pembaca log installer berhenti secara tidak terduga.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        friendly_error, is_valid_package_name, normalize_description, parse_apt_download_size,
        parse_apt_progress, parse_disk_space_change, parse_simulated_change,
    };

    #[test]
    fn parses_apt_simulation_install_lines() {
        let package = parse_simulated_change("Inst libexample (1.2.3 repo [amd64])")
            .expect("Inst line should be parsed");

        assert_eq!(package.package, "libexample");
        assert_eq!(package.version.as_deref(), Some("1.2.3"));
        assert_eq!(package.installed_version, None);
        assert!(!package.remove);

        let upgraded =
            parse_simulated_change("Inst libexample [1.0] (1.2.3 repo [amd64])").unwrap();
        assert_eq!(upgraded.installed_version.as_deref(), Some("1.0"));
        assert_eq!(upgraded.version.as_deref(), Some("1.2.3"));

        let removed = parse_simulated_change("Remv libexample [1.2.3]").unwrap();
        assert!(removed.remove);
        assert_eq!(removed.installed_version.as_deref(), Some("1.2.3"));
        assert!(parse_simulated_change("Conf libexample (1.2.3)").is_none());
    }

    #[test]
    fn parses_apt_download_and_disk_space_estimates() {
        let output = concat!(
            "'https://example.invalid/libexample.deb' libexample.deb 2048 SHA256:abc\n",
            "'file:/tmp/local.deb' local.deb 4096 MD5Sum:abc\n",
            "After this operation, 1.2 MB of additional disk space will be used.\n",
        );
        assert_eq!(parse_apt_download_size(output), Some(2048));
        assert_eq!(parse_disk_space_change(output), Some(1_200_000));
        assert_eq!(
            parse_disk_space_change("After this operation, 512 kB disk space will be freed."),
            Some(-512_000)
        );
    }

    #[test]
    fn parses_apt_progress_status_lines() {
        assert_eq!(
            parse_apt_progress("pmstatus:libexample:42.5:Unpacking"),
            Some(43)
        );
        assert_eq!(
            parse_apt_progress("dlstatus:2:4:50.000:Downloading"),
            Some(50)
        );
        assert_eq!(
            parse_apt_progress("pmstatus:libexample:not-a-number:x"),
            None
        );
        assert_eq!(parse_apt_progress("apt-get output"), None);
    }

    #[test]
    fn maps_authentication_and_network_errors_to_friendly_messages() {
        assert_eq!(
            friendly_error("", Some(127)),
            "Autentikasi dibatalkan. Tidak ada perubahan pada sistem."
        );
        assert_eq!(
            friendly_error("E: Failed to fetch https://example.invalid", None),
            "Gagal mengunduh komponen pendukung. Periksa koneksi internet Anda."
        );
        assert_eq!(
            friendly_error("No authentication agent found", Some(127)),
            "Agen autentikasi (PolicyKit) tidak ditemukan di sistem ini."
        );
    }

    #[test]
    fn normalizes_multiline_control_descriptions() {
        assert_eq!(
            normalize_description("A useful package\n continuation\n .\n another paragraph\n"),
            "A useful package\ncontinuation\n\nanother paragraph"
        );
    }

    #[test]
    fn only_accepts_safe_debian_package_names_for_removal() {
        assert!(is_valid_package_name("libexample2+extra"));
        assert!(!is_valid_package_name("--remove"));
        assert!(!is_valid_package_name("package name"));
        assert!(!is_valid_package_name(""));
    }
}
