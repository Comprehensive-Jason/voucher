//! The guard ships inside the Voucher installer, so its version is the app's:
//! it reads it from the app's Tauri config, the one place a release sets it.
//! The guard compares it with the latest release to find updates.

fn main() {
    let config = "../../apps/voucher/src-tauri/tauri.conf.json";
    println!("cargo:rerun-if-changed={config}");
    let text = std::fs::read_to_string(config).expect("the app's tauri.conf.json");
    let json: serde_json::Value = serde_json::from_str(&text).expect("tauri.conf.json is JSON");
    let version = json["version"]
        .as_str()
        .expect("tauri.conf.json has a version");
    println!("cargo:rustc-env=VOUCHER_VERSION={version}");
}
