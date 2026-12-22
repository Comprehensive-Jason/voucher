//! Voucher's one setting in this PC's Local Group Policy.
//!
//! Chrome, Brave, and Edge re-read their policy only when Group Policy says
//! it has refreshed (see `windows::announce_policy_change`), or every 15
//! minutes. When this PC's Local Group Policy is empty, as it is on most
//! home PCs, a refresh finds nothing to apply and says nothing, so a
//! blocklist the guard writes or clears waits up to those 15 minutes: an
//! open tab stays usable after an Unlock ends, even when reloaded.
//!
//! So the installer adds one setting of Voucher's own there, which does
//! nothing else, and the uninstaller takes it out again. Both go through
//! Windows' own Group Policy editor (`IGroupPolicyObject`), as the Local
//! Group Policy Editor does, so settings someone else made there stay.
//! The uninstaller also removes the files Windows made for it, when they
//! were missing before the install and name no settings now (`tidy`), so a
//! PC whose Local Group Policy was never used is as it was before Voucher.

use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use ::windows::Win32::{
    Foundation::HANDLE,
    Storage::FileSystem::{
        FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_INFO,
        FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS, FileDispositionInfo, FileDispositionInfoEx, SetFileInformationByHandle,
    },
    System::{
        Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
        GroupPolicy::{
            CLSID_GPESnapIn, CLSID_GroupPolicyObject, GPO_OPEN_LOAD_REGISTRY, GPO_SECTION_MACHINE,
            IGroupPolicyObject, REGISTRY_EXTENSION_GUID,
        },
        Registry::HKEY,
    },
};
use winreg::{
    RegKey,
    enums::{HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS},
};

/// The setting, in the machine half of Local Group Policy. Applied, it lands
/// in `HKLM\Software\Policies\Voucher`, which nothing reads.
const KEY: &str = "Software\\Policies\\Voucher";
const VALUE: &str = "BrowserPolicyNotices";

/// COM on this thread, until dropped.
struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the `CoInitializeEx` that made this.
        unsafe { CoUninitialize() };
    }
}

/// Adds Voucher's setting, or with `add` false removes it, and says whether
/// Local Group Policy changed. Run as an administrator.
pub fn set(add: bool) -> Result<bool, Box<dyn Error>> {
    // SAFETY: COM on this thread, as the Group Policy object requires (a
    // single-threaded apartment), held until the object is released; every
    // registry handle is closed before `Save`.
    unsafe {
        // Before opening the policy, which makes its `gpt.ini`. A file that
        // can't be looked at counts as there, so it's never deleted.
        let missing: Vec<&str> = policy_files()
            .iter()
            .filter(|(_, file)| matches!(file.try_exists(), Ok(false)))
            .map(|(name, _)| *name)
            .collect();
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _com = Com;
        let gpo: IGroupPolicyObject = CoCreateInstance(&CLSID_GroupPolicyObject, None, CLSCTX_INPROC_SERVER)?;
        gpo.OpenLocalMachineGPO(GPO_OPEN_LOAD_REGISTRY)?;
        let mut hive = HKEY::default();
        gpo.GetRegistryKey(GPO_SECTION_MACHINE, &mut hive)?;
        // The hive's root is an ordinary open key, which `RegKey` closes
        // when dropped (it leaves only HKLM and the like open).
        let root = RegKey::predef(hive.0);
        let changed = if add { put(&root) } else { take(&root) };
        let empty = root.query_info().is_ok_and(|info| info.sub_keys == 0 && info.values == 0);
        drop(root);
        if !changed? {
            return Ok(false);
        }
        // Registry settings stay listed in the policy while any are left,
        // whoever made them; with none left it's as it was before Voucher.
        // The note goes first: without it, the uninstall would leave files.
        if add {
            fs::write(made_for_voucher(), missing.join("\n"))?;
        }
        let (mut extension, mut editor) = (REGISTRY_EXTENSION_GUID, CLSID_GPESnapIn);
        if let Err(e) = gpo.Save(true, !empty, &mut extension, &mut editor) {
            if add {
                let _ = fs::remove_file(made_for_voucher());
            }
            return Err(e.into());
        }
        Ok(true)
    }
}

/// Sets the value; says whether it wasn't there already.
fn put(root: &RegKey) -> io::Result<bool> {
    if root.open_subkey(KEY).and_then(|key| key.get_value::<u32, _>(VALUE)).is_ok_and(|v| v == 1) {
        return Ok(false);
    }
    let (key, _) = root.create_subkey(KEY)?;
    key.set_value(VALUE, &1u32)?;
    Ok(true)
}

/// Deletes the value, then each key that leaves empty, as the Local Group
/// Policy Editor does when a setting is cleared; says whether it was there.
fn take(root: &RegKey) -> io::Result<bool> {
    let absent = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
    match root.open_subkey_with_flags(KEY, KEY_ALL_ACCESS).and_then(|key| key.delete_value(VALUE)) {
        Ok(()) => {}
        Err(e) if absent(&e) => return Ok(false),
        Err(e) => return Err(e),
    }
    let mut key = KEY;
    loop {
        let empty = root.open_subkey(key).and_then(|k| k.query_info()).is_ok_and(|i| i.sub_keys == 0 && i.values == 0);
        if !empty || root.delete_subkey(key).is_err() {
            break;
        }
        match key.rsplit_once('\\') {
            Some((parent, _)) => key = parent,
            None => break,
        }
    }
    Ok(true)
}

/// What a policy file with no settings in it holds: its header.
const NO_SETTINGS: &[u8] = b"PReg\x01\0\0\0";

/// Whether Local Group Policy's `gpt.ini` names no settings: only its
/// version and empty lists of what's set.
fn lists_nothing(gpt: &str) -> bool {
    gpt.lines().map(str::trim).filter(|line| !line.is_empty() && *line != "[General]").all(|line| {
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        let name = name.trim();
        name.eq_ignore_ascii_case("Version") || (name.ends_with("ExtensionNames") && value.trim().is_empty())
    })
}

/// The files Windows keeps for a Local Group Policy that has been used: its
/// settings (`Registry.pol`, machine and user), its list of what's set
/// (`gpt.ini`), and the record of machine policy applied (`ntuser.pol`),
/// each with the name the install's note uses for it.
fn policy_files() -> [(&'static str, PathBuf); 4] {
    let folder = PathBuf::from(env::var("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\GroupPolicy");
    let data = PathBuf::from(env::var("ProgramData").unwrap_or("C:\\ProgramData".into()));
    [
        ("machine", folder.join("Machine\\Registry.pol")),
        ("user", folder.join("User\\Registry.pol")),
        ("gpt", folder.join("gpt.ini")),
        ("record", data.join("ntuser.pol")),
    ]
}

/// Where the install notes which of `policy_files` weren't there before it,
/// so the uninstall removes only those.
fn made_for_voucher() -> PathBuf {
    crate::data_dir().join("group-policy-files.txt")
}

/// Whether a file's contents name no settings: an empty `gpt.ini`, or a
/// policy file with only its header.
fn names_no_settings(file: &Path, bytes: &[u8]) -> bool {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
        std::str::from_utf8(bytes).is_ok_and(lists_nothing)
    } else {
        bytes == NO_SETTINGS
    }
}

/// What `delete_if_unused` did.
#[derive(Debug, PartialEq)]
enum Tidied {
    Deleted,
    /// It names settings, or isn't there.
    Kept,
    /// Someone has it open, such as Windows writing it.
    Busy,
}

/// Deletes `file` if it names no settings. It's held open, unshared, from
/// reading to deleting, so nobody can write it in between.
fn delete_if_unused(file: &Path) -> Tidied {
    use std::{
        io::Read,
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    };
    const READ_AND_DELETE: u32 = 0x8000_0000 | 0x0001_0000;
    const SHARING_VIOLATION: i32 = 32;
    let mut held = match fs::OpenOptions::new().access_mode(READ_AND_DELETE).share_mode(0).open(file) {
        Ok(held) => held,
        Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION) => return Tidied::Busy,
        Err(_) => return Tidied::Kept,
    };
    let mut bytes = Vec::new();
    if held.read_to_end(&mut bytes).is_err() || !names_no_settings(file, &bytes) {
        return Tidied::Kept;
    }
    // Windows marks `ntuser.pol` read-only. Windows before 10 (1809) can't
    // delete one of those by handle; there it stays.
    let handle = HANDLE(held.as_raw_handle());
    let delete = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0),
    };
    let old_delete = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: a handle this owns, and structs that outlive the calls.
    let deleted = unsafe {
        SetFileInformationByHandle(handle, FileDispositionInfoEx, (&raw const delete).cast(), size_of_val(&delete) as u32)
            .or_else(|_| {
                SetFileInformationByHandle(handle, FileDispositionInfo, (&raw const old_delete).cast(), size_of_val(&old_delete) as u32)
            })
    };
    deleted.map_or(Tidied::Kept, |()| Tidied::Deleted)
}

/// After `set(false)` removed Voucher's setting, deletes each of the files
/// Windows made for it, the ones the install found missing, if it names no
/// settings now, so a PC whose Local Group Policy was never used is as it
/// was. Windows rewrites `ntuser.pol` as the refresh the uninstall asked for
/// takes the setting out of the registry, so this waits for that, up to 30
/// seconds, and for any file still held open, and otherwise leaves them.
pub fn tidy() {
    let made = made_for_voucher();
    let Ok(listed) = fs::read_to_string(&made) else {
        return;
    };
    let _ = fs::remove_file(&made);
    let [.., (_, record)] = policy_files();
    let ours: Vec<u8> = VALUE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let still_applied = || match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(KEY).and_then(|k| k.get_value::<u32, _>(VALUE)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => match fs::read(&record) {
            Ok(bytes) => bytes.windows(ours.len()).any(|w| w == ours),
            // Windows may be writing it.
            Err(e) => e.kind() != io::ErrorKind::NotFound,
        },
        _ => true,
    };
    let mut left: Vec<PathBuf> =
        policy_files().into_iter().filter(|(name, _)| listed.lines().any(|line| line == *name)).map(|(_, file)| file).collect();
    let began = Instant::now();
    loop {
        if !still_applied() {
            left.retain(|file| delete_if_unused(file) == Tidied::Busy);
            if left.is_empty() {
                return;
            }
        }
        if began.elapsed() > Duration::from_secs(30) {
            return;
        }
        thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    use super::{KEY, NO_SETTINGS, Tidied, VALUE, delete_if_unused, lists_nothing, put, take};

    fn path(name: &str) -> String {
        format!("Software\\VoucherGuardTest-{}-{name}", std::process::id())
    }

    /// A scratch key standing in for the policy's hive.
    fn hive(name: &str) -> RegKey {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(path(name));
        hkcu.create_subkey(path(name)).unwrap().0
    }

    fn remove(name: &str) {
        RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(path(name)).unwrap();
    }

    fn empty(root: &RegKey) -> bool {
        root.query_info().is_ok_and(|i| i.sub_keys == 0 && i.values == 0)
    }

    #[test]
    fn the_setting_goes_in_once_and_comes_out_leaving_nothing() {
        let root = hive("alone");
        assert!(put(&root).unwrap());
        assert_eq!(root.open_subkey(KEY).unwrap().get_value::<u32, _>(VALUE).unwrap(), 1);
        // A second install changes nothing, so the policy isn't saved again.
        assert!(!put(&root).unwrap());
        assert!(take(&root).unwrap());
        assert!(empty(&root));
        assert!(!take(&root).unwrap());
        drop(root);
        remove("alone");
    }

    #[test]
    fn settings_someone_else_made_stay() {
        let root = hive("shared");
        let (theirs, _) = root.create_subkey("Software\\Policies\\Theirs").unwrap();
        theirs.set_value("On", &1u32).unwrap();
        let (beside, _) = root.create_subkey(KEY).unwrap();
        beside.set_value("Other", &2u32).unwrap();
        assert!(put(&root).unwrap());
        assert!(take(&root).unwrap());
        assert_eq!(root.open_subkey(KEY).unwrap().get_value::<u32, _>("Other").unwrap(), 2);
        assert_eq!(theirs.get_value::<u32, _>("On").unwrap(), 1);
        assert!(!empty(&root));
        drop((root, theirs, beside));
        remove("shared");
    }

    #[test]
    fn only_a_gpt_ini_naming_no_settings_counts_as_empty() {
        assert!(lists_nothing("[General]\r\ngPCMachineExtensionNames= \r\nVersion=2\r\n"));
        assert!(lists_nothing("[General]\r\nVersion=0\r\n"));
        assert!(!lists_nothing(
            "[General]\r\ngPCMachineExtensionNames=[{35378EAC-683F-11D2-A89A-00C04FBBCFA2}{0F6B957D-509E-11D1-A7CC-0000F87571E3}]\r\nVersion=3\r\n"
        ));
        assert!(!lists_nothing("[General]\r\nVersion=2\r\ngPCUserExtensionNames=[{35378EAC-683F-11D2-A89A-00C04FBBCFA2}]\r\n"));
        // Anything else in it might be someone's, so it stays.
        assert!(!lists_nothing("[General]\r\nVersion=2\r\ndisplayName=Kept\r\n"));
    }

    #[test]
    fn only_files_naming_no_settings_are_deleted() {
        let folder = std::env::temp_dir().join(format!("voucher-guard-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let empty = file("Registry.pol", NO_SETTINGS);
        assert_eq!(delete_if_unused(&empty), Tidied::Deleted);
        assert!(!empty.exists());
        let record = file("ntuser.pol", NO_SETTINGS);
        // Windows marks its record read-only.
        let mut permissions = std::fs::metadata(&record).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&record, permissions).unwrap();
        assert_eq!(delete_if_unused(&record), Tidied::Deleted);
        let set = file("Machine.pol", &[NO_SETTINGS, b"[".as_slice()].concat());
        assert_eq!(delete_if_unused(&set), Tidied::Kept);
        assert!(set.exists());
        let gpt = file("gpt.ini", b"[General]\r\ngPCMachineExtensionNames= \r\nVersion=2\r\n");
        // Someone else has it open, as an editor saving would.
        let open = std::fs::File::open(&gpt).unwrap();
        assert_eq!(delete_if_unused(&gpt), Tidied::Busy);
        drop(open);
        assert_eq!(delete_if_unused(&gpt), Tidied::Deleted);
        assert_eq!(delete_if_unused(&folder.join("missing.pol")), Tidied::Kept);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
