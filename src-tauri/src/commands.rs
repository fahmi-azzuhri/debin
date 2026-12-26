use serde::Serialize;
use std::{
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
pub fn get_cli_deb_path() -> Option<String> {
    std::env::args_os()
        .skip(1)
        .find(|argument| Path::new(argument).extension() == Some(OsStr::new("deb")))
        .map(|argument| argument.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn inspect_deb(path: String) -> Result<DebMetadata, String> {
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
        installed_version: installed_version(&package)?,
    })
}

#[tauri::command]
pub fn simulate_install(path: String) -> Result<SimulationResult, String> {
    let path = canonical_deb_path(&path)?;
    let target_package = deb_control_field(&path, "Package")?;
    let output = command_output(
        "apt-get",
        &[OsStr::new("-s"), OsStr::new("install"), path.as_os_str()],
    )?;

    if !output.status.success() {
        return Err(friendly_error(&output_text(&output), None));
    }

    let dependencies = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_simulated_package)
        .filter(|package| package.package != target_package)
        .collect::<Vec<_>>();

    Ok(SimulationResult {
        dependencies_satisfied: dependencies.is_empty(),
        dependencies,
    })
}

#[tauri::command]
pub async fn install_deb(window: tauri::Window, path: String) -> Result<InstallResult, String> {
    run_in_background(move || {
        let path = canonical_deb_path(&path)?;
        let package_name = deb_control_field(&path, "Package")?;
        let reinstall = installed_version(&package_name)?.is_some();
        let mut arguments = vec![OsStr::new("install")];
        if reinstall {
            arguments.push(OsStr::new("--reinstall"));
        }
        arguments.push(OsStr::new("-y"));
        arguments.push(path.as_os_str());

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

fn parse_simulated_package(line: &str) -> Option<SimulatedPackage> {
    let remainder = line.strip_prefix("Inst ")?;
    let package = remainder.split_whitespace().next()?.to_owned();
    let version = remainder
        .split_once('(')
        .and_then(|(_, details)| details.split_whitespace().next())
        .map(str::to_owned);
    Some(SimulatedPackage { package, version })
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
        friendly_error, is_valid_package_name, normalize_description, parse_apt_progress,
        parse_simulated_package,
    };

    #[test]
    fn parses_apt_simulation_install_lines() {
        let package = parse_simulated_package("Inst libexample (1.2.3 repo [amd64])")
            .expect("Inst line should be parsed");

        assert_eq!(package.package, "libexample");
        assert_eq!(package.version.as_deref(), Some("1.2.3"));
        assert!(parse_simulated_package("Conf libexample (1.2.3)").is_none());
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
