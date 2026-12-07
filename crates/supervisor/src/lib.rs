//! Process supervision for a desktop Rintawa shell.
//!
//! Rintawa itself is a native Host that serves its browser interface on loopback
//! and prints one private launch URL. A desktop shell therefore needs exactly two
//! capabilities: start the Host with a chosen home, learn that URL, and stop the
//! Host when the window closes. This crate provides those, without any UI toolkit,
//! so the behaviour is testable on a headless machine.

#![forbid(unsafe_code)]
#![warn(missing_docs, rustdoc::broken_intra_doc_links)]

use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

/// Prefix the Host prints before its private launch URL.
const LAUNCH_MARKER: &str = "Rintawa browser launch";

/// Default time we wait for a Host to become reachable.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(90);

/// How one Host process is started.
#[derive(Debug, Clone)]
pub struct LaunchConfig {
    /// Path to the `rintawa` executable.
    pub binary: PathBuf,
    /// Data directory the Host owns; created by the Host when missing.
    pub home: PathBuf,
    /// Extra arguments appended after `--home <HOME> run`.
    pub arguments: Vec<String>,
    /// How long to wait for the launch URL.
    pub timeout: Duration,
}

impl LaunchConfig {
    /// Creates a configuration for one binary and data directory.
    pub fn new(binary: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
            home: home.into(),
            arguments: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// Why starting or running the Host failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The executable could not be started.
    #[error("cannot start the Rintawa host: {0}")]
    Spawn(#[source] std::io::Error),
    /// The Host exited before it printed a launch URL.
    #[error("the Rintawa host stopped before it became reachable")]
    Ended,
    /// No launch URL arrived within the configured timeout.
    #[error("the Rintawa host did not report a launch URL within {0:?}")]
    Timeout(Duration),
}

/// A running Host and the interface URL it serves.
#[derive(Debug)]
pub struct Running {
    child: Child,
    url: String,
}

impl Running {
    /// Returns the private loopback URL of the interface.
    ///
    /// The URL embeds a single-use session token: open it once and do not log it.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the operating-system process identifier.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Returns whether the Host process is still alive.
    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Stops the Host and waits for it to exit.
    ///
    /// Closing the interface is the only shutdown signal the Host needs; it stops
    /// its composition, retires owned resources and leaves committed World data
    /// intact.
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Extracts the launch URL from one log line.
///
/// The Host prints `Rintawa browser launch (private; do not share): <url>
/// plugin=runtime`, so the URL is the first whitespace-delimited token that looks
/// like an HTTP URL.
pub fn launch_url(line: &str) -> Option<String> {
    if !line.contains(LAUNCH_MARKER) {
        return None;
    }
    line.split_whitespace()
        .find(|token| token.starts_with("http://") || token.starts_with("https://"))
        .map(str::to_owned)
}

/// Starts one Host and waits for its launch URL.
///
/// # Errors
///
/// Returns [`Error::Spawn`] when the executable cannot start, [`Error::Ended`]
/// when it exits first, and [`Error::Timeout`] when no URL arrives in time.
pub fn start(config: &LaunchConfig) -> Result<Running, Error> {
    let mut command = Command::new(&config.binary);
    command
        .arg("--home")
        .arg(&config.home)
        .arg("run")
        .args(&config.arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(Error::Spawn)?;

    let stdout = child.stdout.take();
    let (sender, receiver) = mpsc::channel();
    if let Some(stdout) = stdout {
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
    }

    match wait_for_url(&receiver, config.timeout) {
        Some(url) => Ok(Running { child, url }),
        None => {
            // Ask before killing: after `wait` the process always looks exited.
            let exited = matches!(child.try_wait(), Ok(Some(_)));
            let _ = child.kill();
            let _ = child.wait();
            Err(if exited {
                Error::Ended
            } else {
                Error::Timeout(config.timeout)
            })
        }
    }
}

/// Waits for the first line that carries a launch URL.
fn wait_for_url(receiver: &Receiver<String>, timeout: Duration) -> Option<String> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let left = deadline.checked_duration_since(std::time::Instant::now())?;
        match receiver.recv_timeout(left) {
            Ok(line) => {
                if let Some(url) = launch_url(&line) {
                    return Some(url);
                }
            }
            Err(_) => return None,
        }
    }
}

/// Returns whether one path looks like a Rintawa executable.
pub fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
}
