//! The Windows-only parts: running as a service, installing it, writing
//! browser policy to the registry, locking down the data folder, and
//! closing and starting the Voucher app in users' sessions around an update.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use sysinfo::{ProcessesToUpdate, System};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::{
        Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock},
        RemoteDesktop::{ProcessIdToSessionId, WTSQueryUserToken},
        Threading::{
            CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, PROCESS_INFORMATION, STARTUPINFOW,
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

use voucher_guard::Policy;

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
    let stop = Arc::new(Mutex::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle: Arc<OnceLock<ServiceStatusHandle>> = Arc::new(OnceLock::new());
    let stopping = Arc::clone(&handle);
    let handler = move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            *stop_flag.lock().unwrap() = true;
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
    crate::run(stop);
    let _ = status.set_service_status(report(
        ServiceState::Stopped,
        ServiceControlAccept::empty(),
        Duration::default(),
    ));
}

/// Registers the service to start at boot and to restart if it dies. An
/// update installs over a guard that's already registered, so that one is
/// kept and pointed at the new program instead.
pub fn install() {
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )
    .expect("run this as an administrator");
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
    let access = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START;
    let service = match manager.open_service(NAME, access) {
        Ok(service) => {
            service.change_config(&info).expect("update the service");
            service
        }
        Err(_) => manager
            .create_service(&info, access)
            .expect("create the service"),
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
    let _ = service.start::<&str>(&[]);
    println!("Voucher guard installed and started.");
}

/// Removes the service, clearing the policy it wrote.
pub fn uninstall() {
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
        sites: vec![],
    }) {
        write_policy(&policy);
    }
    println!("Voucher guard removed.");
}

/// Writes or clears each policy key, only touching the registry when it differs.
pub fn write_policies(policies: &[Policy]) {
    for policy in policies {
        write_policy(policy);
    }
}

fn write_policy(policy: &Policy) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if policy.values.is_empty() {
        let _ = hklm.delete_subkey_all(policy.key);
        return;
    }
    let current: Vec<(String, String)> = hklm
        .open_subkey(policy.key)
        .map(|key| {
            let mut values: Vec<(String, String)> = key
                .enum_values()
                .filter_map(Result::ok)
                .map(|(name, value)| (name, value.to_string()))
                .collect();
            values.sort_by_key(|(name, _)| name.parse::<u32>().unwrap_or(u32::MAX));
            values
        })
        .unwrap_or_default();
    if current == policy.values {
        return;
    }
    let _ = hklm.delete_subkey_all(policy.key);
    if let Ok((key, _)) = hklm.create_subkey(policy.key) {
        for (name, value) in &policy.values {
            let _ = key.set_value(name, value);
        }
    }
}

/// Only SYSTEM and administrators may change the guard's folder; everyone
/// else can read it (the app reads nothing from it, but it does no harm).
pub fn protect_data_dir(dir: &Path) {
    let _ = Command::new("icacls")
        .arg(dir)
        .args([
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "*S-1-5-32-544:(OI)(CI)F",
            "*S-1-5-32-545:(OI)(CI)RX",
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
