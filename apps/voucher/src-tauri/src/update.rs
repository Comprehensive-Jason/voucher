//! Updates on Windows. Voucher looks for a newer installer on its GitHub
//! release when it starts and every six hours after, and the tray pop-up
//! offers it. The installer must carry a signature from Voucher's own update
//! key, and that signature names its version, so neither GitHub nor anyone
//! between can hand over a different or older build. Installing hands over to
//! the installer, which asks for an administrator (it replaces the guard
//! service), so this process exits; the installer starts Voucher again.

use std::{sync::Mutex, thread, time::Duration};

use serde_json::{Value, json};
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

static AVAILABLE: Mutex<Option<String>> = Mutex::new(None);

const EVERY: Duration = Duration::from_secs(6 * 3600);

pub fn start(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        loop {
            if let Ok(found) = check(&app) {
                *AVAILABLE.lock().unwrap() = found;
            }
            thread::sleep(EVERY);
        }
    });
}

fn check(app: &AppHandle) -> Result<Option<String>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = tauri::async_runtime::block_on(updater.check()).map_err(|e| e.to_string())?;
    Ok(update.map(|u| u.version))
}

/// The newer version the last check found, if any.
pub fn available() -> Value {
    match AVAILABLE.lock().unwrap().as_deref() {
        Some(version) => json!({ "version": version }),
        None => Value::Null,
    }
}

/// Downloads the newer installer and starts it. On success this never
/// returns: the process exits so the installer can replace it.
pub fn install(app: &AppHandle) -> Result<Value, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    tauri::async_runtime::block_on(async {
        let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
            *AVAILABLE.lock().unwrap() = None;
            return Ok(Value::Null);
        };
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(|e| format!("The update didn't install: {e}"))?;
        Ok(Value::Null)
    })
}
