// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe start after a crash: whether the last run ended in one, and the gentler values of one
//! run. They go only as game menu options of that start (`!key=value` of `REZ_F10_START`,
//! which win over a fixed row), so nothing of the player's is written and no switch that shapes
//! the prepared pipelines changes.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The engine leaves out those the card does not have.
const SAFE: [(&str, &str); 10] = [
    ("frame_generation", "off"),
    ("frame_generator", "fsr"),
    ("upscaler", "fsr"),
    ("fsr_version", "3.1"),
    ("upscaler_mode", "performance"),
    ("ray_tracing", "off"),
    ("ray_reconstruction", "off"),
    ("texture_detail", "1 level down"),
    ("antilag2", "off"),
    ("reflex", "off"),
];

/// Log lines that make an exit with a plain error code a crash or a hang.
const MARKS: [&str; 4] = ["panicked", "DXGI_ERROR_DEVICE_HUNG", "host GPU device removed", "stall: no frame begun"];
const TAIL: u64 = 256 << 10;
/// Ctrl+C or the console closed: the player ended it.
const CLOSED_BY_PLAYER: u32 = 0xC000_013A;

/// The newest run's log name, when `PLAY_AMD.ps1`'s exit note beside it says it crashed.
pub fn last_crash(logs: &Path) -> Option<String> {
    let (_, name) = std::fs::read_dir(logs)
        .ok()?
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().into_string().ok()?)))
        .filter(|(_, n)| n.ends_with("-runtime.log"))
        .max()?;
    let note = std::fs::read(logs.join(format!("{name}.exit.json"))).ok()?;
    let note: serde_json::Value = serde_json::from_slice(note.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&note)).ok()?;
    let code = note.get("ExitCode")?.as_i64()? as u32;
    let crashed = match code {
        0 | CLOSED_BY_PLAYER => false,
        // A Windows exception, or Rust's panic.
        0x8000_0000.. | 101 => true,
        _ => hung(&logs.join(&name)),
    };
    crashed.then_some(name)
}

fn hung(log: &Path) -> bool {
    let Ok(mut f) = std::fs::File::open(log) else { return false };
    let len = f.metadata().map_or(0, |m| m.len());
    let mut bytes = Vec::new();
    if f.seek(SeekFrom::Start(len.saturating_sub(TAIL))).is_err() || f.take(TAIL).read_to_end(&mut bytes).is_err() {
        return false;
    }
    let text = String::from_utf8_lossy(&bytes);
    MARKS.iter().any(|m| text.contains(m))
}

/// Turns a start's environment (`engine_env`) into the safe one.
pub fn make_safe(env: &mut Vec<(String, String)>) {
    // Intel's frame generator has its own variable, which only says how the run presents.
    env.retain(|(k, _)| k != "REZ_XESS_FG");
    for (_, switches) in env.iter_mut().filter(|(k, _)| k == "REZ_LAUNCHER_SWITCHES") {
        *switches = switches.split(';').filter(|p| !p.starts_with("XESS_FG=")).collect::<Vec<_>>().join(";");
    }
    let chosen = env.iter().position(|(k, _)| k == "REZ_F10_START").map(|i| env.remove(i).1).unwrap_or_default();
    let mut pairs: Vec<String> = chosen
        .split(';')
        .filter(|p| p.split_once('=').is_some_and(|(k, _)| !SAFE.iter().any(|(s, _)| *s == k)))
        .map(str::to_string)
        .collect();
    pairs.extend(SAFE.iter().map(|(k, v)| format!("!{k}={v}")));
    env.push(("REZ_F10_START".into(), pairs.join(";")));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("byrez-safe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn should_tell_a_crash_from_a_normal_or_closed_run() {
        let dir = scratch("crash");
        assert_eq!(last_crash(&dir), None);
        std::fs::write(dir.join("a-runtime.log"), "all well").unwrap();
        assert_eq!(last_crash(&dir), None, "no exit note: not known");
        let note = |code: i64| std::fs::write(dir.join("a-runtime.log.exit.json"), format!("\u{feff}{{\"ExitCode\": {code}}}")).unwrap();
        for (code, crashed) in [(0, false), (1, false), (-1073741510, false), (-1073741819, true), (101, true)] {
            note(code);
            assert_eq!(last_crash(&dir).is_some(), crashed, "{code}");
        }
        std::fs::write(dir.join("a-runtime.log"), "ERROR host GPU device removed").unwrap();
        note(1);
        assert_eq!(last_crash(&dir).as_deref(), Some("a-runtime.log"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn should_only_ask_for_values_the_game_menu_has() {
        // The two frame generation rows are the launcher's own choice, not in its options table
        // (the engine's rows: frame_generation off/2x/3x/4x/6x, frame_generator dlss/fsr/xess).
        for (k, v) in SAFE {
            let own = matches!((k, v), ("frame_generation", "off") | ("frame_generator", "fsr"));
            assert!(own || crate::f10::known(k, v), "{k}={v}");
        }
    }

    #[test]
    fn should_change_only_runtime_values_and_keep_the_other_choices() {
        let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
        let start = vec![
            pair("REZ_LAUNCHER_SWITCHES", "XESS_FG=2;FRAME_GENERATOR=xess;FRAME_GENERATION=2x"),
            pair("REZ_XESS_FG", "2"),
            pair("REZ_FRAME_GENERATION", "2x"),
            pair("REZ_F10_START", "upscaler=xess;motion_blur=off"),
        ];
        let mut safe = start.clone();
        make_safe(&mut safe);
        assert_eq!(safe[0], pair("REZ_LAUNCHER_SWITCHES", "FRAME_GENERATOR=xess;FRAME_GENERATION=2x"));
        assert_eq!(safe[1], start[2], "the switches the preparation was made with stay");
        let f10 = &safe[2].1;
        assert!(f10.starts_with("motion_blur=off;!frame_generation=off;") && f10.contains("!upscaler=fsr") && !f10.contains("xess"), "{f10}");
    }
}
