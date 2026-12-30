use serde::{Deserialize, Serialize};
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
const DEBIN_APT_REPOSITORY: &str = "https://fahmi-azzuhri.github.io/debin";
const DEBIN_RELEASE_NOTES: &str = "https://github.com/fahmi-azzuhri/debin/releases/latest";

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
    pub repository_version: Option<String>,
    pub repository_check_error: Option<String>,
    pub file_size_bytes: u64,
    pub source_file: String,
    pub sha256: String,
    pub installed_version: Option<String>,
    pub version_status: Option<PackageVersionStatus>,
}

#[derive(Debug, Serialize)]
pub struct InstalledLauncher {
    pub package: String,
    pub name: String,
    pub desktop_file: String,
}

#[derive(Debug, Serialize)]
pub struct DebinUpdateInfo {
    pub current_version: String,
    pub candidate_version: Option<String>,
    pub repository_available: bool,
    pub installed: bool,
    pub update_available: bool,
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

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub struct PackageChange {
    pub package: String,
    pub version: Option<String>,
    pub installed_version: Option<String>,
    pub action: PackageAction,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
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
    let (repository_version, repository_check_error) = match apt_repository_candidate(&package) {
        Ok(Some(candidate)) => match compare_debian_versions(&candidate, &version) {
            Ok(Ordering::Greater) => (Some(candidate), None),
            Ok(_) => (None, None),
            Err(error) => (None, Some(error)),
        },
        Ok(None) => (None, None),
        Err(error) => (None, Some(error)),
    };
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
        repository_version,
        repository_check_error,
        file_size_bytes: fs::metadata(&path)
            .map_err(|error| format!("Ukuran file .deb tidak dapat dibaca: {error}"))?
            .len(),
        source_file: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        sha256: sha256_file(&path)?,
        installed_version,
        version_status,
    })
}

#[tauri::command]
pub fn get_installed_launchers(
    package_names: Vec<String>,
) -> Result<Vec<InstalledLauncher>, String> {
    if package_names.is_empty() {
        return Err("Tidak ada paket untuk mencari aplikasi.".to_owned());
    }
    installed_launchers_for_packages(&package_names)
}

#[tauri::command]
pub fn launch_installed_app(package_name: String, desktop_file: String) -> Result<(), String> {
    if !is_valid_package_name(&package_name) {
        return Err("Nama paket tidak valid.".to_owned());
    }
    let launchers = installed_launchers_for_packages(&[package_name.clone()])?;
    if !launchers
        .iter()
        .any(|launcher| launcher.desktop_file == desktop_file)
    {
        return Err("Launcher aplikasi tidak valid.".to_owned());
    }

    let output = command_output("gio", &[OsStr::new("launch"), OsStr::new(&desktop_file)])?;
    if !output.status.success() {
        return Err(
            "Aplikasi tidak dapat dibuka. Pastikan aplikasi desktopnya masih terpasang.".to_owned(),
        );
    }
    Ok(())
}

#[tauri::command]
pub fn check_debin_update() -> Result<DebinUpdateInfo, String> {
    check_debin_update_status()
}

#[tauri::command]
pub fn is_debin_release_newer(release_version: String) -> Result<bool, String> {
    if !is_valid_debian_version(&release_version) {
        return Err("Versi rilis Debin dari GitHub tidak valid.".to_owned());
    }

    let current_version =
        installed_version("debin")?.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    Ok(compare_debian_versions(&release_version, &current_version)? == Ordering::Greater)
}

#[tauri::command]
pub async fn update_debin(
    window: tauri::Window,
    expected_version: String,
) -> Result<InstallResult, String> {
    run_in_background(move || {
        if !is_valid_debian_version(&expected_version) {
            return Err("Versi rilis Debin dari GitHub tidak valid.".to_owned());
        }

        let installed = installed_version("debin")?;
        let Some(installed_version) = installed else {
            return Err(
                "Debin belum terpasang melalui APT, jadi tidak dapat diperbarui di sini."
                    .to_owned(),
            );
        };
        if compare_debian_versions(&expected_version, &installed_version)? != Ordering::Greater {
            return Err(
                "Versi Debin yang tersedia berubah. Periksa pembaruan lagi sebelum melanjutkan."
                    .to_owned(),
            );
        }

        let refresh = run_privileged_apt(window.clone(), &[OsStr::new("update")], "refresh")?;
        if !refresh.success {
            return Ok(refresh);
        }

        let update = check_debin_update_status()?;
        if !update.installed {
            return Err(
                "Debin belum terpasang melalui APT, jadi tidak dapat diperbarui di sini."
                    .to_owned(),
            );
        }
        if update.candidate_version.as_deref() != Some(expected_version.as_str()) {
            return Err(
                "Rilis GitHub belum tersedia di repositori APT. Coba lagi nanti.".to_owned(),
            );
        }

        let package_version = format!("debin={expected_version}");
        run_privileged_apt(
            window,
            &[
                OsStr::new("install"),
                OsStr::new("--only-upgrade"),
                OsStr::new("--no-remove"),
                OsStr::new("-y"),
                OsStr::new(&package_version),
            ],
            "update",
        )
    })
    .await
}

#[tauri::command]
pub fn open_debin_release_notes() -> Result<(), String> {
    let output = command_output(
        "gio",
        &[OsStr::new("open"), OsStr::new(DEBIN_RELEASE_NOTES)],
    )?;
    if !output.status.success() {
        return Err("Catatan rilis Debin tidak dapat dibuka.".to_owned());
    }
    Ok(())
}

#[tauri::command]
pub fn export_diagnostic_report(path: String, report: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        return Err("Lokasi penyimpanan laporan tidak valid.".to_owned());
    }
    if report.len() > 1_000_000 {
        return Err("Laporan diagnostik terlalu besar untuk disimpan.".to_owned());
    }

    let release = fs::read_to_string("/etc/os-release")
        .map_err(|error| format!("Informasi distro tidak dapat dibaca: {error}"))?;
    let distribution = os_release_value(&release, "PRETTY_NAME")
        .ok_or_else(|| "Nama distro tidak tersedia di /etc/os-release.".to_owned())?;
    let architecture = run_checked("dpkg", &[OsStr::new("--print-architecture")])?
        .trim()
        .to_owned();
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map_err(|error| format!("Versi kernel tidak dapat dibaca: {error}"))?
        .trim()
        .to_owned();
    let contents = format!(
        "Debin diagnostic report\nDistribution: {distribution}\nArchitecture: {architecture}\nKernel: {kernel}\n\n{report}"
    );
    let contents = redact_diagnostic_paths(&contents, &std::env::var("HOME").unwrap_or_default());
    fs::write(path, contents)
        .map_err(|error| format!("Laporan diagnostik tidak dapat disimpan: {error}"))
}

fn check_debin_update_status() -> Result<DebinUpdateInfo, String> {
    let installed_version = installed_version("debin")?;
    let current_version = installed_version
        .clone()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    let output = command_output("apt-cache", &[OsStr::new("policy"), OsStr::new("debin")])?;
    if !output.status.success() {
        return Err(friendly_error(&output_text(&output), output.status.code()));
    }

    let candidate_version = parse_debin_repo_candidate(&String::from_utf8_lossy(&output.stdout));
    let update_available = match (&installed_version, &candidate_version) {
        (Some(installed), Some(candidate)) => {
            compare_debian_versions(candidate, installed)? == Ordering::Greater
        }
        _ => false,
    };

    Ok(DebinUpdateInfo {
        current_version,
        repository_available: candidate_version.is_some(),
        installed: installed_version.is_some(),
        update_available,
        candidate_version,
    })
}

fn parse_debin_repo_candidate(policy: &str) -> Option<String> {
    let candidate = policy.lines().find_map(|line| {
        line.trim()
            .strip_prefix("Candidate:")
            .map(str::trim)
            .filter(|version| !version.is_empty() && *version != "(none)")
    })?;

    let mut in_version_table = false;
    let mut current_version: Option<&str> = None;
    let mut candidate_is_from_debin_repo = false;
    for line in policy.lines() {
        if line.trim() == "Version table:" {
            in_version_table = true;
            continue;
        }
        if !in_version_table {
            continue;
        }
        if let Some(version) = apt_policy_version(line) {
            if current_version == Some(candidate) && candidate_is_from_debin_repo {
                return Some(candidate.to_owned());
            }
            current_version = Some(version);
            candidate_is_from_debin_repo = false;
        } else if current_version == Some(candidate)
            && line.split_whitespace().nth(1) == Some(DEBIN_APT_REPOSITORY)
        {
            candidate_is_from_debin_repo = true;
        }
    }

    (current_version == Some(candidate) && candidate_is_from_debin_repo)
        .then(|| candidate.to_owned())
}

fn apt_repository_candidate(package: &str) -> Result<Option<String>, String> {
    if !is_valid_package_name(package) {
        return Err("Nama paket tidak valid.".to_owned());
    }
    let output = command_output("apt-cache", &[OsStr::new("policy"), OsStr::new(package)])?;
    if !output.status.success() {
        return Err(friendly_error(&output_text(&output), output.status.code()));
    }
    Ok(parse_apt_repository_candidate(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

fn parse_apt_repository_candidate(policy: &str) -> Option<String> {
    let candidate = policy.lines().find_map(|line| {
        line.trim()
            .strip_prefix("Candidate:")
            .map(str::trim)
            .filter(|version| !version.is_empty() && *version != "(none)")
    })?;

    let mut in_version_table = false;
    let mut candidate_has_repository_source = false;
    let mut current_version = None;
    for line in policy.lines() {
        if line.trim() == "Version table:" {
            in_version_table = true;
            continue;
        }
        if !in_version_table {
            continue;
        }
        if let Some(version) = apt_policy_version(line) {
            if current_version == Some(candidate) && candidate_has_repository_source {
                return Some(candidate.to_owned());
            }
            current_version = Some(version);
            candidate_has_repository_source = false;
        } else if current_version == Some(candidate)
            && !line.contains("/var/lib/dpkg/status")
            && line.split_whitespace().next().is_some()
        {
            candidate_has_repository_source = true;
        }
    }
    (current_version == Some(candidate) && candidate_has_repository_source)
        .then(|| candidate.to_owned())
}

fn apt_policy_version(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let line = line.strip_prefix("***").unwrap_or(line).trim_start();
    let mut fields = line.split_whitespace();
    let version = fields.next()?;
    fields.next()?.parse::<i32>().ok()?;
    Some(version)
}

fn installed_launchers_for_packages(
    package_names: &[String],
) -> Result<Vec<InstalledLauncher>, String> {
    let mut launchers = Vec::new();
    for package_name in package_names {
        if !is_valid_package_name(package_name) {
            return Err("Nama paket tidak valid.".to_owned());
        }
        let output = command_output(
            "dpkg-query",
            &[OsStr::new("-L"), OsStr::new("--"), OsStr::new(package_name)],
        )?;
        if !output.status.success() {
            return Err(friendly_error(&output_text(&output), output.status.code()));
        }

        for path in String::from_utf8_lossy(&output.stdout).lines() {
            let desktop_path = Path::new(path);
            if !is_application_desktop_file(desktop_path) || !desktop_path.is_file() {
                continue;
            }
            let contents = fs::read_to_string(desktop_path)
                .map_err(|error| format!("Informasi launcher tidak dapat dibaca: {error}"))?;
            let Some(name) = desktop_entry_name(&contents) else {
                continue;
            };
            launchers.push(InstalledLauncher {
                package: package_name.clone(),
                name,
                desktop_file: path.to_owned(),
            });
        }
    }
    launchers.sort_by(|left, right| left.desktop_file.cmp(&right.desktop_file));
    launchers.dedup_by(|left, right| left.desktop_file == right.desktop_file);
    launchers.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(launchers)
}

fn is_application_desktop_file(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("desktop"))
        && (path.starts_with("/usr/share/applications")
            || path.starts_with("/usr/local/share/applications"))
}

pub(crate) fn desktop_entry_name(contents: &str) -> Option<String> {
    let mut in_desktop_entry = false;
    let mut is_application = false;
    let mut hidden = false;
    let mut name = None;
    for line in contents.lines() {
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
        } else if in_desktop_entry {
            if let Some(entry_type) = line.strip_prefix("Type=") {
                is_application = entry_type == "Application";
            } else if let Some(value) = line.strip_prefix("NoDisplay=") {
                hidden |= value == "true";
            } else if let Some(value) = line.strip_prefix("Hidden=") {
                hidden |= value == "true";
            } else if let Some(value) = line.strip_prefix("Name=") {
                name = Some(
                    value
                        .replace("\\s", " ")
                        .replace("\\n", "\n")
                        .replace("\\t", "\t")
                        .replace("\\r", "\r")
                        .replace("\\\\", "\\"),
                );
            }
        }
    }
    if !is_application || hidden {
        return None;
    }
    name.filter(|name| !name.trim().is_empty())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let output = command_output("sha256sum", &[path.as_os_str()])?;
    if !output.status.success() {
        return Err("Checksum SHA-256 file paket tidak dapat dihitung.".to_owned());
    }
    parse_sha256sum_output(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| "Checksum SHA-256 file paket tidak valid.".to_owned())
}

fn parse_sha256sum_output(output: &str) -> Option<String> {
    let hash = output.split_whitespace().next()?;
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(hash.to_ascii_lowercase())
}

fn os_release_value(contents: &str, key: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let value = line.strip_prefix(key)?.strip_prefix('=')?;
        Some(value.trim_matches('"').to_owned())
    })
}

fn redact_diagnostic_paths(report: &str, home: &str) -> String {
    let report = if home.is_empty() || home == "/" {
        report.to_owned()
    } else {
        report.replace(home, "~")
    };
    redact_url_credentials(&report)
}

fn redact_url_credentials(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(relative_scheme_end) = text[cursor..].find("://") {
        let scheme_end = cursor + relative_scheme_end + 3;
        output.push_str(&text[cursor..scheme_end]);
        let authority_end = text[scheme_end..]
            .find(|character: char| {
                character.is_whitespace() || matches!(character, '/' | '"' | '\'')
            })
            .map(|offset| scheme_end + offset)
            .unwrap_or(text.len());
        let authority = &text[scheme_end..authority_end];
        if let Some(at) = authority.rfind('@') {
            output.push_str("[redacted]@");
            output.push_str(&authority[at + 1..]);
        } else {
            output.push_str(authority);
        }
        cursor = authority_end;
    }
    output.push_str(&text[cursor..]);
    output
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
    expected_changes: Vec<PackageChange>,
) -> Result<InstallResult, String> {
    run_in_background(move || {
        let paths = canonical_deb_paths(&paths)?;
        let refreshed = simulate_install(
            paths
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
        )?;
        if !package_plans_match(&expected_changes, &refreshed.changes) {
            return Err(
                "Rencana APT berubah. Periksa ulang dampak pemasangan sebelum melanjutkan."
                    .to_owned(),
            );
        }
        let allow_removals = expected_changes
            .iter()
            .any(|change| matches!(change.action, PackageAction::Remove));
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
        if !allow_removals {
            arguments.push(OsStr::new("--no-remove"));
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

#[tauri::command]
pub async fn repair_broken_packages(window: tauri::Window) -> Result<InstallResult, String> {
    run_in_background(move || {
        let configure = run_privileged_command(
            window.clone(),
            "dpkg",
            &[OsStr::new("--configure"), OsStr::new("-a")],
            "repair-configure",
        )?;
        if !configure.success {
            return Ok(configure);
        }

        run_privileged_apt(
            window,
            &[
                OsStr::new("--fix-broken"),
                OsStr::new("install"),
                OsStr::new("--no-remove"),
                OsStr::new("-y"),
            ],
            "repair",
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
    run_privileged_command(window, "apt-get", arguments, operation)
}

fn run_privileged_command(
    window: tauri::Window,
    program: &str,
    arguments: &[&OsStr],
    operation: &str,
) -> Result<InstallResult, String> {
    let mut command = Command::new("pkexec");
    command
        .arg("env")
        .arg(format!("LC_ALL={LOCALE}"))
        .arg(format!("DEBIAN_FRONTEND={DEBIAN_FRONTEND}"))
        .arg(program);
    if program == "apt-get" {
        command.arg("-o").arg("APT::Status-Fd=1");
    }
    let mut child = command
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
        } else if operation == "update" {
            if event_error.is_some() {
                "Pembaruan Debin berhasil, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi."
            } else {
                "Debin berhasil diperbarui. Tutup lalu buka kembali aplikasi agar versi baru digunakan."
            }
        } else if operation == "repair" || operation == "repair-configure" {
            if event_error.is_some() {
                "Perbaikan paket selesai, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi."
            } else {
                "Perbaikan paket selesai."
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

fn package_plans_match(expected: &[PackageChange], actual: &[PackageChange]) -> bool {
    let mut expected = expected.iter().collect::<Vec<_>>();
    let mut actual = actual.iter().collect::<Vec<_>>();
    expected.sort_by(|left, right| left.package.cmp(&right.package));
    actual.sort_by(|left, right| left.package.cmp(&right.package));
    expected == actual
}

fn is_valid_package_name(package_name: &str) -> bool {
    let mut characters = package_name.chars();
    matches!(characters.next(), Some('a'..='z' | '0'..='9'))
        && characters.all(|character| matches!(character, 'a'..='z' | '0'..='9' | '+' | '.' | '-'))
}

fn is_valid_debian_version(version: &str) -> bool {
    version.len() <= 128
        && version
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
        && version.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '+' | '~' | ':' | '-')
        })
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
    if normalized.contains("no space left on device")
        || normalized.contains("not enough free disk space")
    {
        return "Ruang penyimpanan tidak cukup untuk menyelesaikan pemasangan. Kosongkan ruang lalu coba lagi."
            .to_owned();
    }
    if normalized.contains("unmet dependencies")
        || normalized.contains("held broken packages")
        || normalized.contains("unable to correct problems")
    {
        return "Dependensi paket tidak dapat dipenuhi. Perbarui daftar paket dan pastikan repositori distro menyediakan dependensi yang diperlukan."
            .to_owned();
    }
    if normalized.contains("trying to overwrite")
        || normalized.contains("conflicts with")
        || normalized.contains("breaks existing package")
    {
        return "Paket bertentangan dengan paket lain yang sudah terpasang. Periksa log sebelum mencoba lagi."
            .to_owned();
    }
    if normalized.contains("remove is disabled")
        || normalized.contains("packages need to be removed")
    {
        return "Rencana APT berubah. Periksa ulang dampak pemasangan sebelum melanjutkan."
            .to_owned();
    }
    if normalized.contains("no display name") || normalized.contains("no application is registered")
    {
        return "Aplikasi tidak dapat dibuka. Pastikan aplikasi desktopnya masih terpasang."
            .to_owned();
    }
    if normalized.contains("not a debian format archive")
        || normalized.contains("unexpected end of file")
    {
        return "File paket tidak valid atau rusak. Unduh ulang file .deb dari sumber resminya."
            .to_owned();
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
        desktop_entry_name, friendly_error, is_application_desktop_file, is_valid_debian_version,
        is_valid_package_name, normalize_description, os_release_value, package_plans_match,
        parse_apt_download_size, parse_apt_progress, parse_apt_repository_candidate,
        parse_debin_repo_candidate, parse_disk_space_change, parse_sha256sum_output,
        parse_simulated_change, redact_diagnostic_paths, PackageAction, PackageChange,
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
        assert_eq!(
            friendly_error("E: No space left on device", None),
            "Ruang penyimpanan tidak cukup untuk menyelesaikan pemasangan. Kosongkan ruang lalu coba lagi."
        );
        assert_eq!(
            friendly_error("E: Unmet dependencies. Try 'apt --fix-broken install'.", None),
            "Dependensi paket tidak dapat dipenuhi. Perbarui daftar paket dan pastikan repositori distro menyediakan dependensi yang diperlukan."
        );
        assert_eq!(
            friendly_error("dpkg: error: trying to overwrite a file", None),
            "Paket bertentangan dengan paket lain yang sudah terpasang. Periksa log sebelum mencoba lagi."
        );
    }

    #[test]
    fn detects_package_plan_changes_before_installing() {
        let expected = [PackageChange {
            package: "libexample".to_owned(),
            version: Some("2.0".to_owned()),
            installed_version: Some("1.0".to_owned()),
            action: PackageAction::Upgrade,
        }];
        let same_plan = [PackageChange {
            package: "libexample".to_owned(),
            version: Some("2.0".to_owned()),
            installed_version: Some("1.0".to_owned()),
            action: PackageAction::Upgrade,
        }];
        let changed_plan = [PackageChange {
            package: "libexample".to_owned(),
            version: Some("2.1".to_owned()),
            installed_version: Some("1.0".to_owned()),
            action: PackageAction::Upgrade,
        }];

        assert!(package_plans_match(&expected, &same_plan));
        assert!(!package_plans_match(&expected, &changed_plan));
        assert!(!package_plans_match(&expected, &[]));
    }

    #[test]
    fn parses_sha256sum_output_and_rejects_invalid_hashes() {
        let hash = "A".repeat(64);
        assert_eq!(
            parse_sha256sum_output(&format!("{hash}  package.deb")),
            Some("a".repeat(64))
        );
        assert_eq!(parse_sha256sum_output("not-a-hash  package.deb"), None);
    }

    #[test]
    fn finds_desktop_names_only_in_application_entries() {
        let contents = concat!(
            "[Desktop Entry]\n",
            "Type=Application\n",
            "Name=Example\\sApp\n",
            "[Desktop Action Open]\n",
            "Name=Wrong section\n",
        );
        assert_eq!(desktop_entry_name(contents).as_deref(), Some("Example App"));
        assert_eq!(
            desktop_entry_name("[Desktop Entry]\nType=Link\nName=Web site\n"),
            None
        );
        assert_eq!(
            desktop_entry_name("[Desktop Entry]\nType=Application\nHidden=true\nName=Hidden\n"),
            None
        );
        assert!(is_application_desktop_file(std::path::Path::new(
            "/usr/share/applications/example.desktop"
        )));
        assert!(!is_application_desktop_file(std::path::Path::new(
            "/usr/share/doc/example/example.desktop"
        )));
    }

    #[test]
    fn diagnostic_reports_redact_home_paths_and_url_credentials() {
        let report = redact_diagnostic_paths(
            "file: /home/alice/Downloads/app.deb\nURL: https://alice:secret@example.invalid/app",
            "/home/alice",
        );
        assert_eq!(
            report,
            "file: ~/Downloads/app.deb\nURL: https://[redacted]@example.invalid/app"
        );
        assert_eq!(
            redact_diagnostic_paths("root: /etc/os-release", "/"),
            "root: /etc/os-release"
        );
    }

    #[test]
    fn reads_distribution_values_from_os_release() {
        assert_eq!(
            os_release_value(
                "NAME=Debian\nPRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\n",
                "PRETTY_NAME"
            ),
            Some("Debian GNU/Linux 13 (trixie)".to_owned())
        );
        assert_eq!(os_release_value("NAME=Debian\n", "VERSION_ID"), None);
    }

    #[test]
    fn selects_only_the_candidate_from_debins_apt_repository() {
        let policy = concat!(
            "debin:\n",
            "  Installed: 1.0.0\n",
            "  Candidate: 1.1.0\n",
            "  Version table:\n",
            "     1.1.0 500\n",
            "        500 https://fahmi-azzuhri.github.io/debin stable/main amd64 Packages\n",
            "     1.0.0 100\n",
            "        100 /var/lib/dpkg/status\n",
        );
        assert_eq!(parse_debin_repo_candidate(policy).as_deref(), Some("1.1.0"));

        let stale_repository = concat!(
            "debin:\n",
            "  Installed: 1.0.0\n",
            "  Candidate: 1.0.0\n",
            "  Version table:\n",
            " *** 1.0.0 100\n",
            "        100 /var/lib/dpkg/status\n",
            "     0.9.0 500\n",
            "        500 https://fahmi-azzuhri.github.io/debin stable/main amd64 Packages\n",
        );
        assert_eq!(parse_debin_repo_candidate(stale_repository), None);
        assert_eq!(
            parse_debin_repo_candidate("debin:\n  Candidate: (none)\n"),
            None
        );
    }

    #[test]
    fn selects_newer_candidates_only_when_they_are_available_from_apt_repositories() {
        let policy = concat!(
            "example:\n",
            "  Installed: (none)\n",
            "  Candidate: 2.0\n",
            "  Version table:\n",
            "     2.0 500\n",
            "        500 https://packages.example.invalid stable/main amd64 Packages\n",
        );
        assert_eq!(
            parse_apt_repository_candidate(policy).as_deref(),
            Some("2.0")
        );

        let installed_only = concat!(
            "example:\n",
            "  Installed: 2.0\n",
            "  Candidate: 2.0\n",
            "  Version table:\n",
            " *** 2.0 100\n",
            "        100 /var/lib/dpkg/status\n",
        );
        assert_eq!(parse_apt_repository_candidate(installed_only), None);
        assert_eq!(
            parse_apt_repository_candidate("example:\n  Candidate: (none)\n"),
            None
        );
    }

    #[test]
    fn validates_debian_release_versions() {
        assert!(is_valid_debian_version("1.2.3"));
        assert!(is_valid_debian_version("1:2.3.4-1"));
        assert!(!is_valid_debian_version("v1.2.3"));
        assert!(!is_valid_debian_version("1.2.3; rm -rf /"));
        assert!(!is_valid_debian_version(&format!("1{}", "0".repeat(128))));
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
