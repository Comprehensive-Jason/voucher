//! The Windows-only parts: running as a service, installing it, writing
//! browser policy to the registry, locking down the data folder, and
//! closing and starting the Voucher app in users' sessions around an update.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::{Arc, OnceLock, mpsc},
    time::Duration,
};

use sysinfo::{ProcessesToUpdate, System};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, SE_DEBUG_NAME, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
    },
    System::{
        Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock},
        GroupPolicy::{RP_FORCE, RefreshPolicyEx},
        RemoteDesktop::{
            ProcessIdToSessionId, WTS_CURRENT_SERVER_HANDLE, WTS_SESSIONSTATE_LOCK, WTSActive,
            WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSQueryUserToken,
            WTSSessionInfoEx,
        },
        Threading::{
            CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, GetCurrentProcess, OpenMutexW,
            OpenProcessToken, PROCESS_INFORMATION, STARTUPINFOW, SYNCHRONIZATION_SYNCHRONIZE,
        },
    },
};

use windows_service::{
    define_windows_service,
    service::{
        ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept,
        ServiceErrorControl, ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod,
        ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
    },
    service_control_handler::{self, ServiceControlHandlerResult, ServiceStatusHandle},
    service_dispatcher,
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

use voucher_guard::{Policy, update::OpenApp};

const NAME: &str = "VoucherGuard";

define_windows_service!(ffi_service_main, service_entry);

pub fn service_main() {
    if let Err(e) = service_dispatcher::start(NAME, ffi_service_main) {
        eprintln!("voucher-guard: not started by Windows ({e})");
    }
}

fn report(state: ServiceState, accept: ServiceControlAccept, wait_hint: Duration) -> ServiceStatus {
    ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: accept,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint,
        process_id: None,
    }
}

fn service_entry(_arguments: Vec<OsString>) {
    let (stop, stopped) = mpsc::channel();
    let handle: Arc<OnceLock<ServiceStatusHandle>> = Arc::new(OnceLock::new());
    let stopping = Arc::clone(&handle);
    let handler = move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = stop.send(());
            // Say so at once, so whoever asked (an update, `net stop`) waits
            // for Stopped instead of taking the guard as still running.
            if let Some(status) = stopping.get() {
                let _ = status.set_service_status(report(
                    ServiceState::StopPending,
                    ServiceControlAccept::empty(),
                    Duration::from_secs(15),
                ));
            }
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let Ok(status) = service_control_handler::register(NAME, handler) else {
        return;
    };
    let _ = handle.set(status);
    let _ = status.set_service_status(report(
        ServiceState::Running,
        ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
        Duration::default(),
    ));
    crate::run(stopped);
    let _ = status.set_service_status(report(
        ServiceState::Stopped,
        ServiceControlAccept::empty(),
        Duration::default(),
    ));
}

/// Registers the service to start at boot and to restart if it dies. An
/// update installs over a guard that's already registered, so that one is
/// kept and pointed at the new program instead. An error means the guard
/// isn't running, so nothing is blocked; the installer says so.
pub fn install() -> Result<(), String> {
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )
    .map_err(|e| format!("run this as an administrator ({})", why(e)))?;
    let exe = std::env::current_exe().expect("own path");
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: "Voucher guard".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec!["service".into()],
        dependencies: vec![],
        account_name: None, // LocalSystem
        account_password: None,
    };
    let access = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS;
    let service = match manager.open_service(NAME, access) {
        Ok(service) => {
            service
                .change_config(&info)
                .map_err(|e| format!("couldn't update the service ({})", why(e)))?;
            service
        }
        Err(_) => manager
            .create_service(&info, access)
            .map_err(|e| format!("couldn't create the service ({})", why(e)))?,
    };
    let _ = service.set_description("Keeps Voucher's blocking in force: closes paused programs and writes browser policy unless an Unlock is running.");
    let restart = ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: Duration::from_secs(5),
    };
    let _ = service.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![restart.clone(), restart.clone(), restart]),
    });
    // Before the guard starts, so it finds 0.1.0's connection in place.
    let data = crate::data_dir();
    let _ = std::fs::create_dir_all(&data);
    protect_data_dir(&data);
    move_old_data(&data);
    match crate::group_policy::set(true) {
        // So the browsers hear of the guard's policy from now on.
        Ok(true) => announce_policy_change(),
        Ok(false) => {}
        Err(e) => eprintln!("voucher-guard: couldn't add Voucher's Local Group Policy setting ({e})"),
    }
    // Tried for up to 10 seconds: an older guard may still be stopping, which
    // refuses the first start. Once a start is accepted there is no second
    // one, since whoever stops the guard then means it. It counts as running
    // once the same process is seen running twice, half a second apart: a
    // guard that crashes at once says it's running first.
    let mut accepted = false;
    let mut refused = None;
    let mut seen = None;
    for look in 0..22 {
        let status = service.query_status().ok();
        let running = status.as_ref().filter(|s| s.current_state == ServiceState::Running).and_then(|s| s.process_id);
        if running.is_some() && running == seen {
            println!("Voucher guard installed and started.");
            return Ok(());
        }
        seen = running;
        if status.is_some_and(|s| s.current_state == ServiceState::Stopped) {
            if accepted {
                return Err("the service started, then stopped".into());
            }
            // Not on the last two looks, which are for the last start to show.
            if look < 20 {
                refused = service.start::<&str>(&[]).err().map(why);
                accepted = refused.is_none();
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(format!("the service didn't start ({})", refused.unwrap_or("Windows didn't say why".into())))
}

/// What Windows said went wrong, which the service library leaves out.
fn why(e: windows_service::Error) -> String {
    match e {
        windows_service::Error::Winapi(e) => e.to_string(),
        e => e.to_string(),
    }
}

/// Removes the service, clearing the policy it wrote and Voucher's Local
/// Group Policy setting. With `purge`, also removes everything else Voucher
/// kept on this PC (see `purge`).
pub fn uninstall(purge: bool) {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .expect("run this as an administrator");
    if let Ok(service) = manager.open_service(
        NAME,
        ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS,
    ) {
        // Wait for the guard to actually stop before deleting it: a running
        // service lingers after deletion and keeps its program file locked,
        // which the uninstaller then can't remove.
        let _ = service.stop();
        for _ in 0..30 {
            match service.query_status() {
                Ok(status) if status.current_state != ServiceState::Stopped => {
                    std::thread::sleep(std::time::Duration::from_millis(500))
                }
                _ => break,
            }
        }
        let _ = service.delete();
    }
    for policy in voucher_guard::policies(&voucher_guard::Decision {
        allowed: true,
        curfew: false,
        released: true,
        unlock_ends_at: None,
        programs: vec![],
        labels: vec![],
        games: false,
        web_apps: vec![],
        sites: vec![],
        allowed_sites: vec![],
    }) {
        write_policy(&policy);
        remove_empty_parents(policy.key);
    }
    let removed = crate::group_policy::set(false).unwrap_or_else(|e| {
        eprintln!("voucher-guard: couldn't remove Voucher's Local Group Policy setting ({e})");
        false
    });
    announce_policy_change();
    if removed {
        crate::group_policy::tidy();
    }
    if purge {
        self::purge();
    }
    println!("Voucher guard removed.");
}

/// Writing a policy creates its parent keys too (`Policies\Google\Chrome`);
/// once the policy is gone, removes each one left empty, up to `Policies`.
fn remove_empty_parents(key: &str) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut key = key;
    while let Some((parent, _)) = key.rsplit_once('\\') {
        if parent.eq_ignore_ascii_case("SOFTWARE\\Policies") {
            break;
        }
        let empty = hklm
            .open_subkey(parent)
            .and_then(|k| k.query_info())
            .is_ok_and(|info| info.sub_keys == 0 && info.values == 0);
        if empty {
            let _ = hklm.delete_subkey(parent);
        }
        key = parent;
    }
}

/// The folders, below each user's profile, where Voucher keeps that user's
/// data: the current one and 0.1.0's two.
const USER_FOLDERS: &[&str] = &[
    "AppData\\Local\\Voucher",
    "AppData\\Local\\io.github.comprehensivejason.voucher",
    "AppData\\Roaming\\io.github.comprehensivejason.voucher",
];

/// The app's note on the programs it muted (`covers.rs`), below a profile.
const MUTED_NOTE: &str = "AppData\\Roaming\\io.github.comprehensivejason.voucher\\muted.json";

/// Removes everything Voucher kept: the guard's folder (the Ledger
/// connection, the last status, downloaded updates), 0.1.0's copy of it in
/// ProgramData, and every user's Voucher folder. Run on a real uninstall,
/// not when an update or a reinstall replaces Voucher.
fn purge() {
    // The app holds its folder open (WebView2), so close it everywhere
    // first, including other accounts' copies, which an administrator can
    // only open with the debug privilege switched on.
    enable_debug_privilege();
    // Windows remembers a mute, so first have the app unmute the programs it
    // muted: it does within about a second once its note on them is gone.
    let mut recalled = false;
    for profile in profiles() {
        recalled |= remove_user_file(&profile, MUTED_NOTE);
    }
    if recalled {
        std::thread::sleep(Duration::from_secs(3));
    }
    if !close_app().is_empty() {
        std::thread::sleep(Duration::from_secs(3));
    }
    for profile in profiles() {
        for folder in USER_FOLDERS {
            remove_user_folder(&profile, folder);
        }
    }
    let _ = std::fs::remove_dir_all(crate::data_dir());
    let _ = std::fs::remove_dir_all(old_data_dir());
}

/// Every user profile on this PC, from the registry.
fn profiles() -> Vec<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(list) = hklm.open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList")
    else {
        return vec![];
    };
    let drive = std::env::var("SystemDrive").unwrap_or("C:".into());
    list.enum_keys()
        .filter_map(Result::ok)
        // Local, domain, and Microsoft Entra accounts; not SYSTEM or the
        // service accounts.
        .filter(|sid| sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-"))
        .filter_map(|sid| {
            list.open_subkey(sid)
                .ok()?
                .get_value::<String, _>("ProfileImagePath")
                .ok()
        })
        .map(|path| PathBuf::from(path.replace("%SystemDrive%", &drive)))
        .collect()
}

const REPARSE_POINT: u32 = 0x400;

/// Finds something in a user's profile without following links, to delete it.
/// A user can replace any folder in their profile with a link to somewhere
/// else, and this runs as an administrator, so deleting through one could
/// delete anything. The profile and each folder down to the last must be real
/// folders, and they are held open, unshared for deleting, so none can be
/// renamed or swapped for a link until the returned handles are dropped.
fn hold_parents(profile: &Path, relative: &str) -> Option<(Vec<std::fs::File>, PathBuf)> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    // Listing, not just attributes: Windows only enforces a handle's
    // sharing rules when it was opened for data access.
    const LIST_AND_READ_ATTRIBUTES: u32 = 0x1 | 0x80;
    const SHARE_READ_AND_WRITE: u32 = 0x1 | 0x2;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let parts: Vec<&str> = relative.split('\\').collect();
    let (leaf, parents) = parts.split_last().expect("a folder");
    let mut held = Vec::new();
    let mut path = profile.to_path_buf();
    for part in std::iter::once(None).chain(parents.iter().map(Some)) {
        if let Some(part) = part {
            path.push(part);
        }
        let folder = std::fs::OpenOptions::new()
            .access_mode(LIST_AND_READ_ATTRIBUTES)
            .share_mode(SHARE_READ_AND_WRITE)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
            .open(&path)
            .ok()?;
        let meta = folder.metadata().ok()?;
        if !meta.is_dir() || meta.file_attributes() & REPARSE_POINT != 0 {
            return None;
        }
        held.push(folder);
    }
    path.push(leaf);
    Some((held, path))
}

/// Deletes one file in a user's profile (or the link in its place), and says
/// whether it was there.
fn remove_user_file(profile: &Path, relative: &str) -> bool {
    hold_parents(profile, relative).is_some_and(|(_held, path)| std::fs::remove_file(path).is_ok())
}

/// Deletes one user's folder. If it is itself a link, only the link goes.
fn remove_user_folder(profile: &Path, relative: &str) {
    use std::os::windows::fs::MetadataExt;
    let Some((held, path)) = hold_parents(profile, relative) else {
        return;
    };
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return;
    };
    if meta.file_attributes() & REPARSE_POINT != 0 {
        let _ = std::fs::remove_dir(&path).or_else(|_| std::fs::remove_file(&path));
        return;
    }
    if !meta.is_dir() {
        return;
    }
    // WebView2's helpers can hold files for a moment after the app closes.
    // A link swapped in for the folder itself meanwhile is removed as a
    // link: `remove_dir_all` never follows one.
    for _ in 0..10 {
        if std::fs::remove_dir_all(&path).is_ok() || !path.exists() {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    drop(held);
}

/// Switches on the debug privilege, which an elevated administrator holds
/// but has off, so this process can see and close other accounts' programs.
fn enable_debug_privilege() {
    // SAFETY: plain calls on this process's own token, closed once.
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token) == 0 {
            return;
        }
        let mut privileges: TOKEN_PRIVILEGES = std::mem::zeroed();
        privileges.PrivilegeCount = 1;
        privileges.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        if LookupPrivilegeValueW(null(), SE_DEBUG_NAME, &mut privileges.Privileges[0].Luid) != 0 {
            AdjustTokenPrivileges(token, 0, &privileges, 0, null_mut(), null_mut());
        }
        CloseHandle(token);
    }
}

/// Where 0.1.0 kept the guard's folder.
fn old_data_dir() -> PathBuf {
    PathBuf::from(std::env::var("ProgramData").unwrap_or("C:\\ProgramData".into())).join("Voucher")
}

/// Whether SYSTEM or the Administrators group owns `path`. A file or folder
/// an account makes is owned by that account; one made by an administrator
/// is owned by Administrators.
fn owned_by_administrators(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{ERROR_SUCCESS, LocalFree},
        Security::{
            Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT},
            IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
            WinBuiltinAdministratorsSid, WinLocalSystemSid,
        },
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut owner: PSID = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    let found = unsafe {
        GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    } == ERROR_SUCCESS;
    let trusted = found
        && !owner.is_null()
        && unsafe {
            IsWellKnownSid(owner, WinLocalSystemSid) != 0
                || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0
        };
    if !descriptor.is_null() {
        unsafe { LocalFree(descriptor) };
    }
    trusted
}

/// Copies 0.1.0's connection and last status from ProgramData into the
/// guard's folder, then removes the old folder. Copied, not moved, so the
/// files take the new folder's permissions. Runs when the installer
/// registers the guard, not at every start, and only from a folder and files
/// SYSTEM or administrators own: a standard user can create a folder there.
/// Only plain files are copied, and the old folder stays if any copy fails,
/// so nothing is lost.
fn move_old_data(data: &Path) {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    let plain = |path: &Path, dir: bool| {
        std::fs::symlink_metadata(path).is_ok_and(|m| {
            m.file_attributes() & REPARSE_POINT == 0 && if dir { m.is_dir() } else { m.is_file() }
        })
    };
    let old = old_data_dir();
    // 0.1.0's guard, running as SYSTEM, made the folder. One a standard
    // account made itself, to hand the guard a Ledger of its own, is ignored.
    if !plain(&old, true) || old == data || !owned_by_administrators(&old) {
        return;
    }
    let mut copied = true;
    if !data.join("connection.json").exists() {
        for name in ["connection.json", "status.json"] {
            let from = old.join(name);
            if plain(&from, false) && owned_by_administrators(&from) {
                copied &= std::fs::copy(&from, data.join(name)).is_ok();
            }
        }
    }
    if copied {
        let _ = std::fs::remove_dir_all(&old);
    }
}

/// Writes or clears each policy key, only touching the registry when it
/// differs, and tells the browsers when anything changed. Returns the
/// browsers with a key it couldn't change; the next pass tries those again.
pub fn write_policies(policies: &[Policy]) -> Vec<&'static str> {
    let mut changed = false;
    let mut unwritten = Vec::new();
    for policy in policies {
        match write_policy(policy) {
            Some(wrote) => changed |= wrote,
            None if !unwritten.contains(&policy.browser()) => unwritten.push(policy.browser()),
            None => {}
        }
    }
    if changed {
        announce_policy_change();
    }
    unwritten
}

/// Asks Windows for a machine policy refresh, as `gpupdate` does, so Chrome,
/// Brave, and Edge re-read their policy now (see `group_policy`). It returns
/// at once; the refresh runs in the Group Policy service. Firefox reads its
/// policy only at startup.
fn announce_policy_change() {
    // SAFETY: plain values in, nothing borrowed.
    unsafe { RefreshPolicyEx(1, RP_FORCE) };
}

/// Makes one policy key match; says whether the registry changed, or None
/// when the key still doesn't match, whatever kept it from being written.
fn write_policy(policy: &Policy) -> Option<bool> {
    if in_force(policy) {
        return Some(false);
    }
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let _ = hklm.delete_subkey_all(policy.key);
    if !policy.values.is_empty()
        && let Ok((key, _)) = hklm.create_subkey(policy.key)
    {
        for (name, value) in &policy.values {
            let _ = key.set_value(name, value);
        }
    }
    in_force(policy).then_some(true)
}

/// Whether the registry holds exactly this policy: its values in order, or no
/// key at all for one without any.
fn in_force(policy: &Policy) -> bool {
    let key = match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(policy.key) {
        Ok(key) => key,
        Err(e) => return policy.values.is_empty() && e.kind() == std::io::ErrorKind::NotFound,
    };
    if policy.values.is_empty() {
        return false;
    }
    let mut values: Vec<(String, String)> = key
        .enum_values()
        .filter_map(Result::ok)
        .map(|(name, value)| (name, value.to_string()))
        .collect();
    values.sort_by_key(|(name, _)| name.parse::<u32>().unwrap_or(u32::MAX));
    values == policy.values
}

/// Only SYSTEM and administrators may read or change the guard's folder:
/// it holds the Ledger's access code, and the app reads nothing from it.
pub fn protect_data_dir(dir: &Path) {
    let _ = Command::new("icacls")
        .arg(dir)
        .args([
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "*S-1-5-32-544:(OI)(CI)F",
        ])
        .output();
}

/// The Voucher app, installed beside the guard.
fn app_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("own path");
    exe.with_file_name("Voucher.exe")
}

/// Running copies of the Voucher app: each one's process and session.
fn app_processes(system: &mut System) -> Vec<(&sysinfo::Process, u32)> {
    let app = app_exe().to_string_lossy().to_lowercase();
    system.refresh_processes(ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .filter(|p| {
            p.exe()
                .is_some_and(|exe| exe.to_string_lossy().to_lowercase() == app)
        })
        .filter_map(|p| {
            let mut session = 0;
            // SAFETY: a plain out-parameter call.
            let ok = unsafe { ProcessIdToSessionId(p.pid().as_u32(), &mut session) } != 0;
            ok.then_some((p, session))
        })
        .collect()
}

/// How each running copy of the Voucher app is being used. A service can't
/// see windows on a user's desktop. But a copy that has had no window yet has
/// no WebView2 process of its own, and one whose windows were all dismissed
/// says it is only in the tray (`resting`).
pub fn open_apps() -> Vec<OpenApp> {
    let mut system = System::new();
    let copies: Vec<_> = app_processes(&mut system)
        .into_iter()
        .map(|(process, session)| (process.pid(), session))
        .collect();
    let has_window = |pid| {
        system.processes().values().any(|p| {
            p.parent() == Some(pid) && p.name().eq_ignore_ascii_case("msedgewebview2.exe")
        })
    };
    copies
        .into_iter()
        .map(|(pid, session)| OpenApp {
            session,
            window: has_window(pid) && !resting(session),
            nobody_there: nobody_there(session),
        })
        .collect()
}

/// Whether the app in this session says that it is only in the tray.
fn resting(session: u32) -> bool {
    let name: Vec<u16> = voucher_protocol::resting_mark(session).encode_utf16().chain([0]).collect();
    // SAFETY: `name` ends in a zero, and the handle is closed once.
    unsafe {
        let mark = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        !mark.is_null() && CloseHandle(mark) != 0
    }
}

/// Whether a session is locked or not the one in front. False when Windows
/// can't say.
fn nobody_there(session: u32) -> bool {
    let mut buffer = null_mut();
    let mut bytes = 0;
    // SAFETY: Windows fills `buffer`, which is read only when it holds a
    // whole WTSINFOEXW of level 1, and released once.
    unsafe {
        if WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session, WTSSessionInfoEx, &mut buffer, &mut bytes) == 0 {
            return false;
        }
        let info = buffer.cast::<WTSINFOEXW>();
        let nobody = !info.is_null() && bytes as usize >= size_of::<WTSINFOEXW>() && (*info).Level == 1 && {
            let session = (*info).Data.WTSInfoExLevel1;
            session.SessionState != WTSActive || session.SessionFlags == WTS_SESSIONSTATE_LOCK as i32
        };
        WTSFreeMemory(buffer.cast());
        nobody
    }
}

/// Closes the Voucher app everywhere, so an update can replace it; returns
/// the sessions it was open in, to open it there again afterwards.
pub fn close_app() -> Vec<u32> {
    let mut system = System::new();
    let mut sessions: Vec<u32> = app_processes(&mut system)
        .into_iter()
        .map(|(process, session)| {
            process.kill();
            session
        })
        .collect();
    sessions.sort_unstable();
    sessions.dedup();
    sessions
}

/// Opens the Voucher app in its tray in each of these sessions that is
/// still signed in and doesn't have it open, as the user signed in there.
pub fn open_app(sessions: &[u32]) {
    let mut system = System::new();
    let open: Vec<u32> = app_processes(&mut system)
        .into_iter()
        .map(|(_, session)| session)
        .collect();
    for session in sessions.iter().filter(|s| !open.contains(s)) {
        start_app_as_user(*session);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Starts `Voucher.exe --tray` with the token of whoever is signed in to
/// `session`, on their desktop and with their environment. Only SYSTEM may
/// ask Windows for that token; with nobody signed in there, nothing starts.
fn start_app_as_user(session: u32) -> bool {
    let app = app_exe();
    let mut command = wide(&format!("\"{}\" --tray", app.display()));
    let folder = wide(&app.parent().expect("a folder").to_string_lossy());
    let mut desktop = wide("winsta0\\default");
    // SAFETY: every pointer passed lives until the calls return, and each
    // handle and block Windows hands back is released once.
    unsafe {
        let mut token: HANDLE = null_mut();
        if WTSQueryUserToken(session, &mut token) == 0 {
            return false;
        }
        let mut environment = null_mut();
        let have_environment = CreateEnvironmentBlock(&mut environment, token, 0) != 0;
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = size_of::<STARTUPINFOW>() as u32;
        startup.lpDesktop = desktop.as_mut_ptr();
        let mut process: PROCESS_INFORMATION = std::mem::zeroed();
        let started = CreateProcessAsUserW(
            token,
            null(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_UNICODE_ENVIRONMENT,
            if have_environment {
                environment
            } else {
                null_mut()
            },
            folder.as_ptr(),
            &startup,
            &mut process,
        ) != 0;
        if have_environment {
            DestroyEnvironmentBlock(environment);
        }
        if started {
            CloseHandle(process.hProcess);
            CloseHandle(process.hThread);
        }
        CloseHandle(token);
        started
    }
}
