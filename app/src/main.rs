//! Desktop shell: starts the Host, opens its private URL in a native window.
//!
//! The interface stays a set of RTW packages — this binary only owns the process
//! and the window. It never renders World data itself, so a change in `web-ui`
//! needs no shell rebuild.

use std::sync::Mutex;

use rintawa_supervisor::{LaunchConfig, Running, start};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

/// Path to the `rintawa` executable: a sidecar next to the app by default.
fn host_binary() -> std::path::PathBuf {
    std::env::var_os("RINTAWA_BINARY").map_or_else(
        || {
            std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(|parent| parent.join("rintawa")))
                .unwrap_or_else(|| std::path::PathBuf::from("rintawa"))
        },
        std::path::PathBuf::from,
    )
}

/// Data directory the Host owns.
fn host_home() -> std::path::PathBuf {
    std::env::var_os("RINTAWA_HOME").map_or_else(
        || {
            std::env::var_os("HOME")
                .map(|home| std::path::PathBuf::from(home).join(".rintawa"))
                .unwrap_or_else(|| std::path::PathBuf::from("rintawa-home"))
        },
        std::path::PathBuf::from,
    )
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let running = start(&LaunchConfig::new(host_binary(), host_home()))?;
            let url: tauri::Url = running.url().parse()?;
            // The token in the URL is single use: one window, no reload.
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Rintawa")
                .inner_size(1280.0, 860.0)
                .build()?;
            // The event loop only hands out shared state, so the process is kept
            // behind a mutex and taken exactly once on exit.
            app.manage(Mutex::new(Some(running)));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the desktop shell starts")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(owner) = app.try_state::<Mutex<Option<Running>>>()
                && let Some(mut running) = owner.lock().expect("supervisor lock").take()
            {
                running.stop();
            }
        });
}
