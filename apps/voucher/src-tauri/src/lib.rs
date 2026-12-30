//! The Voucher app's Rust side: the bridge between the interface and the Ledger.
//!
//! The interface calls three commands. `today` fetches everything the Today
//! screen shows; `tear` Redeems Vouchers; `ledger` passes any other request
//! (a Day's log, history, settings changes) straight through. Every Unlock the Ledger hands back is
//! checked against the Ledger's public key before the app trusts it, the same
//! rule every Enforcer follows (ADR 0001).

#[cfg(desktop)]
mod apps;
mod connection;
#[cfg(desktop)]
mod covers;
#[cfg(desktop)]
mod desktop;
#[cfg(desktop)]
mod hotkey;
#[cfg(desktop)]
mod icons;
mod ledger;
#[cfg(desktop)]
mod obsidian;
#[cfg(desktop)]
mod relock;
#[cfg(desktop)]
mod screens;
#[cfg(desktop)]
mod shell;
#[cfg(desktop)]
mod sites;
#[cfg(desktop)]
mod stretches;
#[cfg(desktop)]
mod webapps;

use serde::Serialize;

/// A development build's Ledger, set when the app is built
/// (`VOUCHER_LEDGER_URL`, `VOUCHER_LEDGER_PUBLIC_KEY`) so no address is
/// committed. Setup saves each device's own connection, which wins.
pub(crate) const LEDGER_URL: &str = match option_env!("VOUCHER_LEDGER_URL") {
    Some(url) => url,
    None => "",
};
pub(crate) const LEDGER_PUBLIC_KEY: &str = match option_env!("VOUCHER_LEDGER_PUBLIC_KEY") {
    Some(key) => key,
    None => "",
};

/// Everything the Today screen draws, in one payload.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub bank: u32,
    pub bank_limit: u32,
    pub unlock_minutes: u32,
    /// The running Unlock's end, in Unix seconds, if its signature checks out.
    pub unlock_ends_at: Option<i64>,
    pub curfew_active: bool,
    pub curfew_start: String,
    pub curfew_end: String,
    /// The current Day, "2026-10-07"; it starts when Curfew ends.
    pub day: String,
    /// Vouchers earned this Day, toward the Daily goal.
    pub goal_done: u32,
    pub goal_target: u32,
    pub streak_days: u32,
    /// Each source's progress toward its next Voucher, as the Ledger sends it.
    pub sources: serde_json::Value,
    /// Today's log, newest first, as the Ledger sends it.
    pub log: serde_json::Value,
    /// When the running Unlock's Vouchers began, and how many were torn.
    pub unlock_started_at: Option<i64>,
    pub unlock_vouchers: u32,
    /// The reason its last tear kept from the one before, until one is given.
    pub kept_reason: Option<String>,
    /// Minutes a tear could still add before Curfew; none from older Ledgers.
    pub curfew_room_minutes: Option<u32>,
    /// The most Vouchers a sick Day tears; none from older Ledgers.
    pub sick_most: Option<u32>,
    /// How many of those today still has; none unless today is a sick Day.
    pub sick_left: Option<u32>,
    /// Names of the switched-on blocklists.
    pub blocklists: Vec<String>,
    /// Differs once anything has changed; none from older Ledgers.
    pub revision: Option<String>,
}

fn client(app: &tauri::AppHandle) -> Result<ledger::Client, String> {
    let c = connection::load(app).ok_or("Not connected to a Ledger yet.")?;
    ledger::Client::new(&c.url, &c.key, c.code.as_deref())
}

/// Runs blocking Ledger work off the interface's thread.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// Today, or with the `revision` last seen, Today once it changes (see `Client::today`).
#[tauri::command]
async fn today(app: tauri::AppHandle, revision: Option<String>) -> Result<Today, String> {
    blocking(move || client(&app)?.today(revision.as_deref())).await
}

/// Redeems `count` Vouchers at once; together they extend the Unlock. None
/// when the tear went through but the Ledger didn't answer the read after it.
#[tauri::command]
async fn tear(app: tauri::AppHandle, count: u32) -> Result<Option<Today>, String> {
    // On Android the tile, the notification, and the watch tear through
    // Kotlin, so the app does too: one memory of a tear whose answer never
    // came, so tearing again elsewhere can't spend a second Voucher.
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let plugin = app.state::<Device>().0.clone();
        blocking(move || {
            let reply: serde_json::Value = plugin
                .run_mobile_plugin("redeem", serde_json::json!({ "count": count }))
                .map_err(|e| e.to_string())?;
            match reply.get("value").and_then(serde_json::Value::as_bool) {
                // It went through: a failed read after it mustn't say otherwise.
                Some(true) => Ok(client(&app).ok().and_then(|c| c.today(None).ok())),
                Some(false) => Err("Refused by the Ledger".to_string()),
                None => Err("Can't reach the Ledger".to_string()),
            }
        })
        .await
    }
    #[cfg(not(target_os = "android"))]
    blocking(move || client(&app)?.tear(count)).await
}

/// Any other Ledger request: a Day's log, the history, a settings change.
#[tauri::command]
async fn ledger(app: tauri::AppHandle, method: String, path: String, body: Option<String>) -> Result<serde_json::Value, String> {
    blocking(move || client(&app)?.call(&method, &path, body.as_deref())).await
}

/// The Ledger this device uses, if any.
#[tauri::command]
fn connection(app: tauri::AppHandle) -> Option<String> {
    connection::load(&app).map(|c| c.url)
}

/// The access code this device connects with, so Extras can show it for
/// setting up another device. Only read when asked, never sent anywhere; None
/// before setup or when the Ledger has no code.
#[tauri::command]
fn access_code(app: tauri::AppHandle) -> Option<String> {
    connection::load(&app).and_then(|c| c.code)
}

/// Connects to a Ledger: fetches its public key, checks the access code by
/// reading its status, and saves all three on this device. Returns the key's
/// first characters so they can be compared with the Ledger's `public.key`.
#[tauri::command]
async fn connect(app: tauri::AppHandle, url: String, code: Option<String>) -> Result<String, String> {
    blocking(move || {
        let url = url.trim().trim_end_matches('/').to_string();
        let key = ledger::Client::fetch_key(&url)?;
        let mut tried = codes_to_try(code).into_iter();
        let code = loop {
            let Some(code) = tried.next() else {
                return Err("That access code isn't right.".to_string());
            };
            match ledger::Client::new(&url, &key, code.as_deref())?.call("GET", "/status", None) {
                Ok(_) => break code,
                Err(e) if e.contains("access code") => continue,
                Err(e) => return Err(e),
            }
        };
        connection::save(&app, &connection::Connection { url: url.clone(), key: key.clone(), code: code.clone() })?;
        // On Windows the guard service gets the same Ledger, if an
        // administrator approves. Without one, setup still finishes, and
        // Protection offers to connect the guard again.
        #[cfg(desktop)]
        let _ = desktop::connect_guard(&app, &url, &key, code.as_deref());
        Ok(key.chars().take(8).collect())
    })
    .await
}

/// The access codes `connect` tries, in order: as typed (trimmed), then in
/// capitals if that differs. The Ledger compares codes exactly; the codes it
/// makes are all capitals, so one typed in lowercase still connects, and a
/// hand-written code with lowercase letters is tried as written first.
fn codes_to_try(code: Option<String>) -> Vec<Option<String>> {
    let Some(code) = code.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()) else {
        return vec![None];
    };
    let upper = code.to_uppercase();
    if upper == code { vec![Some(code)] } else { vec![Some(code), Some(upper)] }
}

/// Anything the phone itself must do, forwarded to the Kotlin `VoucherPlugin`:
/// protection status, usage, opening settings, the blocked-app screen's
/// actions. Only exists on Android.
#[tauri::command]
async fn device(app: tauri::AppHandle, command: String, args: Option<serde_json::Value>) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let plugin = app.state::<Device>().0.clone();
        let args = args.unwrap_or(serde_json::json!({}));
        blocking(move || {
            let reply: serde_json::Value = plugin.run_mobile_plugin(&command, args).map_err(|e| e.to_string())?;
            // Plain values come back wrapped as {"value": ...}.
            Ok(match reply.get("value") {
                Some(value) if reply.as_object().is_some_and(|o| o.len() == 1) => value.clone(),
                _ => reply,
            })
        })
        .await
    }
    #[cfg(desktop)]
    {
        let args = args.unwrap_or(serde_json::json!({}));
        blocking(move || desktop::device(&app, &command, &args)).await
    }
}

#[cfg(target_os = "android")]
struct Device(tauri::plugin::PluginHandle<tauri::Wry>);

/// Registers the Kotlin side under the plugin name "voucher".
fn device_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("voucher")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle = _api.register_android_plugin("io.github.comprehensivejason.voucher", "VoucherPlugin")?;
                _app.manage(Device(handle));
            }
            Ok(())
        })
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    desktop::move_old_data();
    let builder = tauri::Builder::default();
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    // Windows are made when asked for (screens.rs).
    #[cfg(desktop)]
    for window in &mut context.config_mut().app.windows {
        window.create = false;
    }
    // Opening Voucher while it runs (in the tray, say) shows that one instead
    // of starting a second. Registered first, so a second one quits before
    // it sets anything up. The sign-in start (`--tray`) stays in the tray.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|_app, args, _cwd| {
        if !args.iter().any(|a| a == "--tray") {
            screens::show_main(None);
        }
    }));
    // The optional shortcut that opens Voucher from anywhere (hotkey.rs).
    #[cfg(desktop)]
    let builder = builder.plugin(hotkey::plugin());
    builder
        .plugin(device_plugin())
        .setup(|app| {
            // The Android Enforcer reads the connection from the saved file, so a
            // development build's built-in Ledger is written there too.
            if let Some(c) = connection::load(app.handle()) {
                let _ = connection::save(app.handle(), &c);
            }
            #[cfg(desktop)]
            desktop::setup(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![today, tear, ledger, connection, access_code, connect, device])
        .build(context)
        .expect("error while starting the Voucher app")
        .run(|_app, _event| {
            // In the tray Voucher has no windows, and keeps running.
            #[cfg(desktop)]
            match _event {
                tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
                // Closing for good: give covered programs their sound back.
                tauri::RunEvent::Exit => covers::stop(),
                _ => {}
            }
        });
}

#[cfg(test)]
mod tests {
    use super::codes_to_try;

    #[test]
    fn a_code_is_tried_as_typed_then_in_capitals() {
        let some = |c: &str| Some(c.to_string());
        assert_eq!(codes_to_try(None), vec![None]);
        assert_eq!(codes_to_try(some("  ")), vec![None]);
        assert_eq!(codes_to_try(some(" VCHR-7K2M-QX9P ")), vec![some("VCHR-7K2M-QX9P")]);
        assert_eq!(codes_to_try(some("vchr-7k2m-qx9p")), vec![some("vchr-7k2m-qx9p"), some("VCHR-7K2M-QX9P")]);
    }
}
