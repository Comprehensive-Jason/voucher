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
//! When Voucher's was the last one, the uninstaller also removes the empty
//! files Windows keeps for a Local Group Policy that has been used (`tidy`),
//! so the PC is as it was before Voucher.

use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use ::windows::Win32::System::{
    Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
    GroupPolicy::{
        CLSID_GPESnapIn, CLSID_GroupPolicyObject, GPO_OPEN_LOAD_REGISTRY, GPO_SECTION_MACHINE,
        IGroupPolicyObject, REGISTRY_EXTENSION_GUID,
    },
    Registry::HKEY,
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
        let (mut extension, mut editor) = (REGISTRY_EXTENSION_GUID, CLSID_GPESnapIn);
        gpo.Save(true, !empty, &mut extension, &mut editor)?;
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

/// Whether a policy file holds no settings, or isn't there.
fn unused(file: &Path) -> bool {
    fs::read(file).map_or_else(|e| e.kind() == io::ErrorKind::NotFound, |bytes| bytes == NO_SETTINGS)
}

/// Whether Local Group Policy's `gpt.ini` names no settings: only its
/// version and empty lists of what's set.
fn lists_nothing(gpt: &str) -> bool {
    gpt.lines().map(str::trim).filter(|line| !line.is_empty() && *line != "[General]").all(|line| {
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        let name = name.trim();
        name.eq_ignore_ascii_case("Version") || (name.ends_with("ExtensionNames") && value.trim().is_empty())
    })
}

/// After `set(false)` removed Voucher's setting, and only if no other is
/// left, removes the files Windows keeps for a Local Group Policy that has
/// been used, now empty: its `Registry.pol` and `gpt.ini`, and the record of
/// applied policy, `ntuser.pol` in ProgramData. Windows rewrites that record
/// as the refresh the uninstall asked for takes the setting out of the
/// registry, so this waits for that, up to 30 seconds, and otherwise leaves
/// everything as it is.
pub fn tidy() {
    let folder = PathBuf::from(env::var("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\GroupPolicy");
    let (machine, user, gpt) = (folder.join("Machine\\Registry.pol"), folder.join("User\\Registry.pol"), folder.join("gpt.ini"));
    let record = PathBuf::from(env::var("ProgramData").unwrap_or("C:\\ProgramData".into())).join("ntuser.pol");
    let empty_gpt = || fs::read_to_string(&gpt).is_ok_and(|text| lists_nothing(&text));
    if !(unused(&machine) && unused(&user) && empty_gpt()) {
        return;
    }
    let ours: Vec<u8> = VALUE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let still_applied = || {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(KEY).is_ok()
            || fs::read(&record).is_ok_and(|bytes| bytes.windows(ours.len()).any(|w| w == ours))
    };
    let began = Instant::now();
    while still_applied() {
        if began.elapsed() > Duration::from_secs(30) {
            return;
        }
        thread::sleep(Duration::from_millis(500));
    }
    // Others' applied settings, as on a PC in a domain, keep the record.
    if unused(&record) {
        let _ = fs::remove_file(&record);
    }
    if unused(&machine) && unused(&user) && empty_gpt() {
        let _ = fs::remove_file(&machine);
        let _ = fs::remove_file(&user);
        let _ = fs::remove_file(&gpt);
    }
}

#[cfg(test)]
mod tests {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    use super::{KEY, VALUE, lists_nothing, put, take};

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
}
