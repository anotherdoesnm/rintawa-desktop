//! Behaviour of the desktop supervisor against a fake Host script.

use std::{
    fs,
    path::PathBuf,
    time::Duration,
};

use rintawa_supervisor::{Error, LaunchConfig, launch_url, start};

fn script(body: &str) -> PathBuf {
    // Each test needs its own script: tests run in parallel and a shared path
    // would let one test overwrite another's body.
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "rintawa-fake-{}-{unique}.sh",
        std::process::id()
    ));
    fs::write(&path, body).expect("script writes");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("chmod");
    }
    path
}

#[test]
fn parses_the_launch_url_from_the_host_line() {
    let line = "2026-12-05T11:15:29Z  INFO Rintawa browser launch (private; do not share): http://127.0.0.1:34933/shell/abc/index.html#token plugin=runtime";
    assert_eq!(
        launch_url(line).as_deref(),
        Some("http://127.0.0.1:34933/shell/abc/index.html#token")
    );
    assert_eq!(launch_url("INFO started"), None);
}

#[test]
fn starts_and_stops_a_host() {
    let binary = script(
        "#!/bin/sh\necho 'INFO starting'\necho 'INFO Rintawa browser launch (private; do not share): http://127.0.0.1:41000/shell/x/index.html#t plugin=runtime'\nsleep 30\n",
    );
    let home = std::env::temp_dir().join("rintawa-supervisor-home");
    let config = LaunchConfig::new(&binary, &home);
    let mut running = start(&config).expect("host starts");
    assert!(running.url().starts_with("http://127.0.0.1:41000/"));
    assert!(running.pid() > 0);
    assert!(running.is_alive());
    running.stop();
    assert!(!running.is_alive());
}

#[test]
fn reports_a_host_that_exits_immediately() {
    let binary = script("#!/bin/sh\nexit 0\n");
    let home = std::env::temp_dir().join("rintawa-supervisor-dead");
    let mut config = LaunchConfig::new(&binary, &home);
    config.timeout = Duration::from_secs(5);
    assert!(matches!(start(&config), Err(Error::Ended)));
}

#[test]
fn reports_a_host_that_never_reports_a_url() {
    let binary = script("#!/bin/sh\nsleep 30\n");
    let home = std::env::temp_dir().join("rintawa-supervisor-silent");
    let mut config = LaunchConfig::new(&binary, &home);
    config.timeout = Duration::from_millis(300);
    assert!(matches!(start(&config), Err(Error::Timeout(_))));
}
