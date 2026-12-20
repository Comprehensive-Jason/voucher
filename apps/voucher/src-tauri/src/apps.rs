//! Every program's minutes per clock hour on Windows, for Distraction time's
//! All apps view (ADR 0022). Plain code, tested anywhere; reading the running
//! programs and their version resources stays in `desktop`, `icons`, and
//! `shell`.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde_json::{Map, Value, json};

use crate::sites::Timeline;

/// Voucher itself and Windows' own shell: closing them would break the
/// desktop, so All apps never offers to block them.
const PARTS: &[&str] = &[
    "voucher.exe",
    "voucher-app.exe",
    "explorer.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "applicationframehost.exe",
    "lockapp.exe",
    "textinputhost.exe",
    "systemsettings.exe",
    "taskmgr.exe",
    "consent.exe",
    "sechealthui.exe",
];

/// What Windows knows about one program: its display name and whether it
/// lives in a game launcher's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub label: String,
    pub game: bool,
}

/// The package name the Ledger and blocklists use for a tally entry:
/// `win:<lowercased file name>` for a program, or `pwa:<id>` for a web app.
pub fn package_of(program: &str) -> String {
    if program.starts_with("pwa:") {
        program.to_lowercase()
    } else {
        format!("win:{}", program.to_lowercase())
    }
}

/// Whether `program` (a lowercased file name) is Voucher or part of Windows' shell.
pub fn is_part(program: &str) -> bool {
    PARTS.contains(&program)
}

/// A program's display name and game flag from its `.exe` path and version
/// resource's FileDescription, or its file name when that is missing or blank.
/// Either way without ".exe", which Notepad's own description ends in.
pub fn describe_path(path: &str, description: Option<String>) -> Option<Info> {
    let name = description.filter(|s| !s.trim().is_empty()).or_else(|| Some(path.rsplit(['\\', '/']).next()?.into()))?;
    let name = name.trim();
    let label = match name.len().checked_sub(4).and_then(|i| name.split_at_checked(i)) {
        Some((stem, ext)) if ext.eq_ignore_ascii_case(".exe") => stem,
        _ => name,
    };
    (!label.is_empty()).then(|| Info { label: label.into(), game: voucher_protocol::is_game(path) })
}

/// Builds one Day's `POST /apps` body from the tally's seconds per program
/// and clock hour, without the exact times ([`timeline_of`]). `describe` resolves a tally entry to its display name and
/// game flag; None sends the package itself as the label so the Ledger keeps
/// whatever name it already knew. Returns None when no program has a rounded
/// minute yet.
pub fn build_report(
    device: &str,
    day: Date,
    hours: &BTreeMap<String, [f64; 24]>,
    mut describe: impl FnMut(&str) -> Option<Info>,
) -> Option<Value> {
    let mut minutes = Map::new();
    let mut apps = Map::new();
    for (program, seconds) in hours {
        let rounded: Vec<u32> = seconds
            .iter()
            .map(|&s| ((s.max(0.0) / 60.0).round() as u32).min(60))
            .collect();
        if rounded.iter().all(|&m| m == 0) {
            continue;
        }
        let package = package_of(program);
        let info = describe(program);
        let label = info.as_ref().map(|i| i.label.clone()).unwrap_or_else(|| package.clone());
        let mut app = Map::new();
        app.insert("label".into(), json!(label));
        if info.as_ref().is_some_and(|i| i.game) {
            app.insert("game".into(), json!(true));
        }
        if is_part(program) {
            app.insert("part".into(), json!(true));
        }
        minutes.insert(package.clone(), json!(rounded));
        apps.insert(package, Value::Object(app));
    }
    if minutes.is_empty() {
        return None;
    }
    Some(json!({
        "device": device,
        "day": day.to_string(),
        "minutes": minutes,
        "apps": apps,
        "from": { "name": device, "pc": true },
    }))
}

/// The report's `timeline`, with programs named as packages.
pub fn timeline_of(timeline: Timeline) -> Value {
    let front: Map<String, Value> = timeline.front.into_iter().map(|(p, spans)| (package_of(&p), json!(spans))).collect();
    json!({ "front": front, "touched": timeline.touched })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pairs: &[(usize, f64)]) -> [f64; 24] {
        let mut hours = [0.0; 24];
        for &(h, s) in pairs {
            hours[h] = s;
        }
        hours
    }

    #[test]
    fn builds_a_report_with_labels_games_parts_and_web_apps() {
        let day: Date = "2026-12-19".parse().unwrap();
        let mut hours = BTreeMap::new();
        hours.insert("chrome.exe".into(), at(&[(9, 900.0), (10, 4000.0)]));
        hours.insert("hades.exe".into(), at(&[(20, 1230.0)]));
        hours.insert("explorer.exe".into(), at(&[(9, 90.0)]));
        hours.insert("closed.exe".into(), at(&[(14, 180.0)]));
        hours.insert("brief.exe".into(), at(&[(11, 20.0)]));
        hours.insert("pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb".into(), at(&[(8, 600.0)]));

        let report = build_report("WORKSTATION", day, &hours, |program| match program {
            "chrome.exe" => describe_path(r"C:\Program Files\Google\Chrome\Application\chrome.exe", Some("Google Chrome".into())),
            "hades.exe" => describe_path(r"D:\SteamLibrary\steamapps\common\Hades\Hades.exe", None),
            "explorer.exe" => describe_path(r"C:\Windows\explorer.exe", Some("Windows Explorer".into())),
            "pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb" => Some(Info { label: "Readwise Reader".into(), game: false }),
            _ => None,
        })
        .expect("non-empty Day produces a report");

        assert_eq!(report["device"], "WORKSTATION");
        assert_eq!(report["day"], "2026-12-19");
        assert_eq!(report["from"], json!({ "name": "WORKSTATION", "pc": true }));

        // Rounded and capped at 60; programs whose hours all round to 0 are left out.
        assert_eq!(report["minutes"]["win:chrome.exe"][9], 15);
        assert_eq!(report["minutes"]["win:chrome.exe"][10], 60);
        assert!(report["minutes"].get("win:brief.exe").is_none());
        assert_eq!(report["minutes"]["win:explorer.exe"][9], 2);
        assert_eq!(report["minutes"]["pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb"][8], 10);

        assert_eq!(report["apps"]["win:chrome.exe"], json!({ "label": "Google Chrome" }));
        assert_eq!(report["apps"]["win:hades.exe"], json!({ "label": "Hades", "game": true }));
        assert_eq!(report["apps"]["win:explorer.exe"], json!({ "label": "Windows Explorer", "part": true }));
        // Path not found: package itself as label so the Ledger keeps an earlier name.
        assert_eq!(report["apps"]["win:closed.exe"], json!({ "label": "win:closed.exe" }));
        assert_eq!(
            report["apps"]["pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb"],
            json!({ "label": "Readwise Reader" })
        );
    }

    #[test]
    fn the_timeline_names_programs_as_packages() {
        let mut timeline = Timeline::default();
        timeline.front.insert("code.exe".into(), vec![(100, 160)]);
        timeline.front.insert("pwa:abc".into(), vec![(160, 170)]);
        timeline.touched = vec![(100, 130)];
        let expected = json!({ "front": { "win:code.exe": [[100, 160]], "pwa:abc": [[160, 170]] }, "touched": [[100, 130]] });
        assert_eq!(timeline_of(timeline), expected);
    }

    #[test]
    fn names_come_from_the_description_then_the_file_without_exe() {
        let info = describe_path(r"C:\Users\me\AppData\Local\Programs\Obsidian\Obsidian.exe", Some("   ".into())).unwrap();
        assert_eq!(info, Info { label: "Obsidian".into(), game: false });

        let notepad = describe_path(r"C:\Windows\notepad.exe", Some("Notepad.exe".into())).unwrap();
        assert_eq!(notepad.label, "Notepad");

        let upper = describe_path(r"C:\Games\MyTool.EXE", None).unwrap();
        assert_eq!(upper, Info { label: "MyTool".into(), game: false });
    }

    #[test]
    fn empty_or_all_zero_day_produces_no_report() {
        let day: Date = "2026-12-19".parse().unwrap();
        let mut hours = BTreeMap::new();
        hours.insert("brief.exe".into(), at(&[(9, 29.0)]));
        assert_eq!(build_report("PC", day, &hours, |_| None), None);
    }
}
