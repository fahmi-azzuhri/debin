use std::{
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};

pub struct StreamOutput {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub logs: Vec<String>,
}

pub fn apt(args: &[&str], on_line: impl FnMut(&str, &str)) -> Result<StreamOutput, String> {
    let mut command = Command::new("pkexec");
    command
        .arg("env")
        .arg("LC_ALL=C")
        .arg("DEBIAN_FRONTEND=noninteractive")
        .arg("apt-get")
        .args(args);
    run_with_logs(command, on_line)
}

pub fn flatpak(args: &[&str], on_line: impl FnMut(&str, &str)) -> Result<StreamOutput, String> {
    let mut command = Command::new("flatpak");
    command.args(args);
    run_with_logs(command, on_line)
}

fn run_with_logs(
    mut command: Command,
    mut on_line: impl FnMut(&str, &str),
) -> Result<StreamOutput, String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Unable to start uninstall command: {error}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Uninstall stdout was not captured".to_owned())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Uninstall stderr was not captured".to_owned())?;
    let (sender, receiver) = mpsc::channel();
    let stdout_reader = spawn_reader(stdout, "stdout", sender.clone());
    let stderr_reader = spawn_reader(stderr, "stderr", sender.clone());
    drop(sender);

    let mut logs = Vec::new();
    for (stream, line) in receiver {
        on_line(stream, &line);
        logs.push(format!("{stream}: {line}"));
    }
    stdout_reader
        .join()
        .map_err(|_| "Uninstall stdout reader stopped unexpectedly".to_owned())?;
    stderr_reader
        .join()
        .map_err(|_| "Uninstall stderr reader stopped unexpectedly".to_owned())?;
    let status = child.wait().map_err(|error| error.to_string())?;
    Ok(StreamOutput {
        success: status.success(),
        exit_code: status.code(),
        logs,
    })
}

fn spawn_reader<R: Read + Send + 'static>(
    reader: R,
    stream: &'static str,
    sender: mpsc::Sender<(&'static str, String)>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            match line {
                Ok(line) => {
                    if sender.send((stream, line)).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    let _ = sender.send((stream, format!("Output read failed: {error}")));
                    break;
                }
            }
        }
    })
}
