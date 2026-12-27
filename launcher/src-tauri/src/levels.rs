// SPDX-License-Identifier: GPL-3.0-or-later
//! Low / Medium / High for this PC (V2.4 on, where the game menu options work). A level is the
//! Play page's picture, ray tracing and a few game menu options; it is put only when the player
//! presses it, and it leaves every other choice as it is. A starting point by memory size, not a
//! measurement: only the project's own PC was played.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::advice::PcInfo;
use crate::f10::{self, Card};

pub const LEVELS: [&str; 4] = ["low", "performance", "medium", "high"];

/// The game menu options a level decides; applying one clears these first.
const MANAGED: [&str; 6] = ["upscaler_mode", "anisotropy", "texture_detail", "crowd_density", "traffic_density", "ray_tracing"];

#[derive(Debug, Serialize, PartialEq)]
pub struct Level {
    pub level: &'static str,
    pub recommended: bool,
    pub picture: &'static str,
    /// The ray tracing switch.
    pub ray_tracing: bool,
    pub options: Vec<(&'static str, &'static str)>,
}

/// The level by the card's and the PC's memory; an unknown card memory: the middle one.
pub fn recommended(pc: &PcInfo) -> &'static str {
    let gb = |mb: u64| (mb + 512) / 1024;
    match (gb(pc.vram_mb), gb(pc.ram_mb)) {
        (0, _) => "medium",
        (12.., 16..) => "high",
        (8.., 0 | 12..) => "medium",
        _ => "low",
    }
}

pub fn level(name: &str, pc: &PcInfo, card: Card) -> Option<Level> {
    let level = *LEVELS.iter().find(|l| **l == name)?;
    let little_vram = pc.vram_mb > 0 && pc.vram_mb < 7 * 1024;
    // The 1440p picture is for a screen that shows it.
    let (picture, ray_tracing, mut options): (_, _, Vec<(&str, &str)>) = match level {
        "low" => ("series-s-fsr", false, vec![("upscaler_mode", "performance"), ("anisotropy", "4x"), ("texture_detail", if little_vram { "1 level down" } else { "full" }), ("crowd_density", "75%"), ("traffic_density", "75%")]),
        "performance" => ("series-s-fsr", false, vec![("upscaler_mode", "balanced"), ("anisotropy", "8x"), ("texture_detail", "full"), ("crowd_density", "75%"), ("traffic_density", "75%")]),
        "medium" => ("series-s-fsr", true, vec![("anisotropy", "16x"), ("texture_detail", "full"), ("ray_tracing", "lite")]),
        _ => (if pc.height >= 1440 { "1080p-fsr" } else { "series-s-fsr" }, true, vec![("anisotropy", "16x"), ("texture_detail", "full"), ("ray_tracing", "full")]),
    };
    let rows = f10::rows(card);
    let works = |key: &str, value: &str| rows.iter().any(|r| r.key == key && r.values.contains(&value));
    options.retain(|(k, v)| works(k, v));
    // Without hardware ray tracing the switch stays off.
    let ray_tracing = ray_tracing && works("ray_tracing", "full");
    Some(Level { level, recommended: level == recommended(pc), picture, ray_tracing, options })
}

/// The game menu choices after `level`: the player's own for every row a level does not decide.
pub fn choices(before: &BTreeMap<String, String>, level: &Level) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = before.iter().filter(|(k, _)| !MANAGED.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    out.extend(level.options.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(vram_gb: u64, ram_gb: u64, height: u32) -> PcInfo {
        PcInfo { vram_mb: vram_gb * 1024, ram_mb: ram_gb * 1024, height, ..PcInfo::default() }
    }

    #[test]
    fn should_recommend_by_memory() {
        assert_eq!(recommended(&pc(16, 48, 1440)), "high");
        assert_eq!(recommended(&pc(16, 8, 1440)), "low");
        assert_eq!(recommended(&pc(8, 16, 1080)), "medium");
        assert_eq!(recommended(&pc(6, 32, 1080)), "low");
        assert_eq!(recommended(&pc(0, 32, 1080)), "medium");
    }

    #[test]
    fn should_only_set_what_works_on_the_card_and_keep_the_players_other_choices() {
        let rx = Card::of("AMD", Some("AMD Radeon RX 9060 XT"), "other");
        let old = Card::of("AMD", Some("Radeon RX 580 Series"), "other");
        for name in LEVELS {
            for card in [rx, old] {
                let l = level(name, &pc(8, 16, 1080), card).unwrap();
                assert!(l.options.iter().all(|(k, v)| f10::known(k, v) && MANAGED.contains(k)), "{name}: {l:?}");
                assert!(crate::known_picture(l.picture), "{name}");
            }
            assert!(!level(name, &pc(8, 16, 1080), old).unwrap().ray_tracing);
        }
        assert_eq!(level("high", &pc(16, 48, 1440), rx).unwrap().picture, "1080p-fsr");
        assert!(level("ultra", &pc(16, 48, 1440), rx).is_none());
        let before = BTreeMap::from([("motion_blur".to_string(), "off".to_string()), ("upscaler_mode".to_string(), "native".to_string())]);
        let after = choices(&before, &level("medium", &pc(8, 16, 1080), rx).unwrap());
        assert_eq!(after.get("motion_blur").map(String::as_str), Some("off"));
        assert!(!after.contains_key("upscaler_mode"));
        assert_eq!(after.get("ray_tracing").map(String::as_str), Some("lite"));
    }
}
