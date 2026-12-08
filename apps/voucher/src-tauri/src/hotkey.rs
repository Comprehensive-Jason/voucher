//! The optional shortcut that opens Voucher from anywhere on the PC (Extras >
//! Keyboard shortcuts). Off until turned on; the keys and whether it's on are
//! saved in the app's data folder, so a restart registers it again.
//!
//! Keys are written as modifiers then one key code, joined by `+`, such as
//! `Ctrl+Alt+Shift+KeyV`: the form the interface records and the global
//! shortcut plugin reads.

use std::{fs, path::PathBuf, str::FromStr, sync::Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Suggested when first turned on. Ctrl+Alt+V alone is Paste Special in
/// Office, so Shift joins it.
const SUGGESTED: &str = "Ctrl+Alt+Shift+KeyV";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OpenShortcut {
    pub keys: String,
    pub on: bool,
}

impl Default for OpenShortcut {
    fn default() -> Self {
        Self { keys: SUGGESTED.into(), on: false }
    }
}

/// The shortcut registered now, and why the saved one couldn't be at start.
static REGISTERED: Mutex<Option<Shortcut>> = Mutex::new(None);
static START_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn file(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_data_dir().ok()?.join("shortcuts.json"))
}

fn load(app: &AppHandle) -> OpenShortcut {
    file(app)
        .and_then(|f| fs::read_to_string(f).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, saved: &OpenShortcut) -> Result<(), String> {
    let path = file(app).ok_or("no app data folder")?;
    fs::create_dir_all(path.parent().expect("a file has a folder")).map_err(|e| e.to_string())?;
    fs::write(path, serde_json::to_string(saved).expect("serializes")).map_err(|e| e.to_string())
}

/// Reads `keys`, which must hold Ctrl or Alt: a shortcut of Shift and a
/// letter alone would take that capital letter from every program.
pub fn parse(keys: &str) -> Result<Shortcut, String> {
    let shortcut = Shortcut::from_str(keys).map_err(|_| "Voucher can't use those keys.".to_string())?;
    let mods = shortcut.mods;
    use tauri_plugin_global_shortcut::Modifiers;
    if !mods.intersects(Modifiers::CONTROL | Modifiers::ALT) {
        return Err("Use Ctrl or Alt with it, so it doesn't take a key from other programs.".into());
    }
    Ok(shortcut)
}

/// The plugin, which opens the main window when the shortcut is pressed.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                crate::desktop::show_main(app, None);
            }
        })
        .build()
}

/// Registers the saved shortcut, if it's on. Runs off the main thread: the
/// plugin registers on the event loop and waits for it, which isn't running
/// yet during setup.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let saved = load(&app);
        if !saved.on {
            return;
        }
        if let Err(e) = register(&app, &saved.keys) {
            *START_ERROR.lock().unwrap() = Some(e);
        }
    });
}

/// Swaps the registered shortcut for `keys`.
fn register(app: &AppHandle, keys: &str) -> Result<(), String> {
    let shortcut = parse(keys)?;
    let mut registered = REGISTERED.lock().unwrap();
    if *registered == Some(shortcut) {
        return Ok(());
    }
    unregister(app, &mut registered);
    app.global_shortcut().register(shortcut).map_err(|_| "Another program already uses those keys.".to_string())?;
    *registered = Some(shortcut);
    Ok(())
}

fn unregister(app: &AppHandle, registered: &mut Option<Shortcut>) {
    if let Some(old) = registered.take() {
        let _ = app.global_shortcut().unregister(old);
    }
}

/// The interface's view: the keys, whether it's on, and what went wrong at start.
pub fn state(app: &AppHandle) -> Value {
    let saved = load(app);
    json!({ "keys": saved.keys, "on": saved.on, "error": START_ERROR.lock().unwrap().clone() })
}

/// Turns it on or off with `keys`. Saved only once it works, so a failure
/// leaves the shortcut as it was (registered again, if it was on).
pub fn set(app: &AppHandle, keys: &str, on: bool) -> Result<Value, String> {
    let before = load(app);
    let next = OpenShortcut { keys: keys.to_string(), on };
    if on {
        if let Err(e) = register(app, keys) {
            if before.on {
                let _ = register(app, &before.keys);
            }
            return Err(e);
        }
    } else {
        parse(keys)?;
        unregister(app, &mut REGISTERED.lock().unwrap());
    }
    *START_ERROR.lock().unwrap() = None;
    save(app, &next)?;
    Ok(state(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_keys_the_interface_records() {
        let shortcut = parse(SUGGESTED).unwrap();
        assert_eq!(shortcut, Shortcut::from_str("control+alt+shift+KeyV").unwrap());
        assert!(parse("Ctrl+Digit1").is_ok());
        assert!(parse("Alt+F5").is_ok());
    }

    #[test]
    fn needs_ctrl_or_alt() {
        assert!(parse("Shift+KeyV").is_err());
        assert!(parse("KeyV").is_err());
        assert!(parse("Ctrl+").is_err());
    }

    #[test]
    fn starts_off_with_a_suggestion() {
        let saved: OpenShortcut = serde_json::from_str(r#"{"keys":"Ctrl+Alt+KeyO","on":true}"#).unwrap();
        assert_eq!(saved, OpenShortcut { keys: "Ctrl+Alt+KeyO".into(), on: true });
        assert_eq!(OpenShortcut::default(), OpenShortcut { keys: SUGGESTED.into(), on: false });
    }
}
