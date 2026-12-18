// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's card-memory (VRAM) and RAM choices for the versions from V2.2 (bogdy engine),
//! handed to the version's start through `REZ_LAUNCHER_SWITCHES`:
//! - Current card target uses `VRAM_TARGET_PCT`, matching the in-game readout.
//! - Legacy VRAM target (% of the card's memory) -> switch `CARD_BUDGET_MB` -> the start's
//!   `REZ_CARD_BUDGET_MB` -> engine `--card-budget <MB>`. (The engine V2.2 does not read
//!   `REZ_VRAM_TARGET_PCT` / `REZ_AMD_VRAM_PCT`.) "Auto" sends nothing (the start's own budget); the page shows a recommendation by the card.
//!   Above [`SAFE_VRAM_PCT`] the page warns: V2.2 test 2 hung the card (TDR) at 85 % used.
//! - Kept finer texture levels -> environment `REZ_KEPT_MIPS_MB` (MiB; the start keeps it).
//! - Stream budget -> switch `STREAM_BUDGET_MB` -> `REZ_STREAM_BUDGET_MB` -> `--stream-budget`.
//! - Streaming RAM -> environment `REZ_INFLATE_CACHE_MB` (engine caps at 2048), only when
//!   the start's keep list carries it.
//!
//! Zero means "the engine's/start's own" for the last three: nothing is sent.

use serde::Serialize;

pub const MIN_VRAM_PCT: u32 = 50;
/// The engine's top (it takes 50-95).
pub const MAX_VRAM_PCT: u32 = 95;
/// At or below this, no warning; the V2.1/V2.2 start's own "VRAM saving" target.
pub const SAFE_VRAM_PCT: u32 = 88;

pub const KEPT_MIPS_RANGE: (u32, u32) = (256, 4096);
pub const STREAM_BUDGET_RANGE: (u32, u32) = (1000, 16000);
/// The engine caps it at 2048 MB itself.
pub const INFLATE_CACHE_RANGE: (u32, u32) = (128, 2048);

/// The recommended target for a card of `vram_mb` MiB: smaller cards leave more room to Windows
/// and the driver. Never 80, which the start reads as "the launcher's untouched default".
pub fn auto_vram_pct(vram_mb: u64) -> u32 {
    match vram_mb {
        0 => 85,
        1..=6656 => 78,
        6657..=8704 => 84,
        _ => SAFE_VRAM_PCT,
    }
}

/// Whether a target risks a card hang (shown as a warning; still allowed up to the top).
#[cfg_attr(not(test), allow(dead_code))] // the page shows the same rule from safe_pct.
pub fn vram_risky(pct: u32) -> bool {
    pct > SAFE_VRAM_PCT
}

/// A value of an optional MB choice: 0 (the engine's own) or within `range`; else an error.
pub fn check_mb(name: &str, value: u32, range: (u32, u32)) -> Result<u32, String> {
    if value == 0 || (range.0..=range.1).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{name}: {value} MB is outside {}-{} MB (0 = automatic)", range.0, range.1))
    }
}

/// The target a start sends: None on Auto (nothing changes), else the player's, within the engine's range.
pub fn manual_vram_pct(manual: bool, chosen: u32) -> Option<u32> {
    manual.then(|| chosen.clamp(MIN_VRAM_PCT, MAX_VRAM_PCT))
}

/// What the version's start script hands on to the engine (read from its text), so the page
/// never offers a choice that would be lost on the way.
#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Reach {
    /// Exact percentage readout used by the current in-game menu.
    pub card_target: bool,
    /// `CARD_BUDGET_MB` switch -> `REZ_CARD_BUDGET_MB` -> `--card-budget`.
    pub card_budget: bool,
    /// `STREAM_BUDGET_MB` switch -> `REZ_STREAM_BUDGET_MB` -> `--stream-budget`.
    pub stream_budget: bool,
    /// `REZ_KEPT_MIPS_MB` kept through the start's clean-up of `REZ_*`.
    pub kept_mips: bool,
    /// `REZ_INFLATE_CACHE_MB` kept through the start's clean-up of `REZ_*`.
    pub inflate_cache: bool,
}

pub fn reach(script: &str) -> Reach {
    // A REZ_* variable survives the start only when the script's keep list names it, quoted.
    let kept = |name: &str| script.contains("$v22Keep") && script.contains(&format!("'{name}'"));
    Reach {
        card_target: script.contains("'VRAM_TARGET_PCT'") && script.contains("REZ_VRAM_TARGET_PCT"),
        card_budget: script.contains("'CARD_BUDGET_MB'") && script.contains("--card-budget"),
        stream_budget: script.contains("'STREAM_BUDGET_MB'") && script.contains("--stream-budget"),
        kept_mips: kept("REZ_KEPT_MIPS_MB") || script.contains("$k -eq 'KEPT_MIPS_MB'"),
        inflate_cache: kept("REZ_INFLATE_CACHE_MB") || script.contains("$k -eq 'INFLATE_CACHE_MB'"),
    }
}

/// The card budget for a VRAM target: `pct` % of the card's memory, MB; `None` when the card's
/// memory is unknown or the result is below what the start takes (1024 MB).
pub fn card_budget_mb(vram_mb: u64, pct: u32) -> Option<u64> {
    let mb = vram_mb * u64::from(pct.clamp(MIN_VRAM_PCT, MAX_VRAM_PCT)) / 100;
    (mb >= 1024).then_some(mb)
}

/// A V2.2 start's memory choices: the `KEY=value` switches for `REZ_LAUNCHER_SWITCHES` and
/// the `REZ_*` variables for its environment, only those the start hands on (`reach`).
pub fn plan(reach: Reach, vram_mb: u64, vram_pct: Option<u32>, kept_mips_mb: u32, stream_budget_mb: u32, inflate_cache_mb: u32) -> (Vec<String>, Vec<(&'static str, String)>) {
    let mut switches = Vec::new();
    let mut env = Vec::new();
    // Auto (`None`): nothing sent, the start and engine keep their own budget.
    if let (true, Some(pct)) = (reach.card_target, vram_pct) {
        switches.push(format!("VRAM_TARGET_PCT={}", pct.clamp(MIN_VRAM_PCT, MAX_VRAM_PCT)));
    } else if let (true, Some(pct)) = (reach.card_budget, vram_pct) {
        if let Some(mb) = card_budget_mb(vram_mb, pct) {
            switches.push(format!("CARD_BUDGET_MB={mb}"));
        }
    }
    if reach.stream_budget && stream_budget_mb > 0 {
        switches.push(format!("STREAM_BUDGET_MB={stream_budget_mb}"));
    }
    if reach.kept_mips && kept_mips_mb > 0 {
        env.push(("REZ_KEPT_MIPS_MB", kept_mips_mb.to_string()));
    }
    if reach.inflate_cache && inflate_cache_mb > 0 {
        env.push(("REZ_INFLATE_CACHE_MB", inflate_cache_mb.to_string()));
    }
    (switches, env)
}
/// What the settings page shows: the card found and the ranges.
#[derive(Serialize)]
pub struct Advice {
    pub vram_mb: u64,
    pub auto_pct: u32,
    pub safe_pct: u32,
    pub min_pct: u32,
    pub max_pct: u32,
    pub kept_mips: (u32, u32),
    pub stream_budget: (u32, u32),
    pub inflate_cache: (u32, u32),
    pub reach: Reach,
}

pub fn advice(vram_mb: u64, reach: Reach) -> Advice {
    Advice {
        vram_mb,
        auto_pct: auto_vram_pct(vram_mb),
        safe_pct: SAFE_VRAM_PCT,
        min_pct: MIN_VRAM_PCT,
        max_pct: MAX_VRAM_PCT,
        kept_mips: KEPT_MIPS_RANGE,
        stream_budget: STREAM_BUDGET_RANGE,
        inflate_cache: INFLATE_CACHE_RANGE,
        reach,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_recommend_less_room_on_smaller_cards_and_never_80() {
        assert_eq!(auto_vram_pct(6144), 78);
        assert_eq!(auto_vram_pct(8192), 84);
        assert_eq!(auto_vram_pct(16384), 88);
        assert_eq!(auto_vram_pct(0), 85);
        for mb in [0, 2048, 6656, 6657, 8704, 8705, 24576] {
            let p = auto_vram_pct(mb);
            assert!(p != 80 && !vram_risky(p) && (MIN_VRAM_PCT..=MAX_VRAM_PCT).contains(&p), "{mb}");
        }
    }

    #[test]
    fn should_warn_only_above_the_safe_target() {
        assert!(!vram_risky(88));
        assert!(vram_risky(89));
        assert!(vram_risky(95));
    }

    #[test]
    fn should_keep_the_players_target_within_the_engines_range() {
        assert_eq!(manual_vram_pct(true, 97), Some(95));
        assert_eq!(manual_vram_pct(true, 10), Some(50));
        assert_eq!(manual_vram_pct(true, 70), Some(70));
        assert_eq!(manual_vram_pct(false, 70), None, "Auto sends nothing");
    }

    #[test]
    fn should_accept_zero_or_values_in_range_only() {
        assert_eq!(check_mb("kept", 0, KEPT_MIPS_RANGE), Ok(0));
        assert_eq!(check_mb("kept", 1024, KEPT_MIPS_RANGE), Ok(1024));
        assert!(check_mb("kept", 100, KEPT_MIPS_RANGE).is_err());
        assert!(check_mb("kept", 5000, KEPT_MIPS_RANGE).is_err());
        assert!(check_mb("inflate", 4096, INFLATE_CACHE_RANGE).is_err());
        assert!(check_mb("stream", 999, STREAM_BUDGET_RANGE).is_err());
    }

    const ALL: Reach = Reach { card_target: false, card_budget: true, stream_budget: true, kept_mips: true, inflate_cache: true };

    #[test]
    fn should_turn_the_vram_target_into_the_engines_card_budget() {
        assert_eq!(card_budget_mb(16384, 88), Some(14417));
        assert_eq!(card_budget_mb(16384, 99), Some(15564), "clamped to 95 %");
        assert_eq!(card_budget_mb(0, 88), None, "unknown card: nothing sent");
        assert_eq!(card_budget_mb(1024, 50), None, "below the start's 1024 MB floor");
    }

    #[test]
    fn should_send_only_the_chosen_values_by_the_engines_names() {
        let (s, e) = plan(ALL, 8192, None, 0, 0, 0);
        assert!(s.is_empty() && e.is_empty(), "Auto changes nothing");
        let (s, _) = plan(ALL, 8192, Some(84), 0, 0, 0);
        assert_eq!(s, ["CARD_BUDGET_MB=6881"]);
        let (s, e) = plan(ALL, 16384, Some(88), 1024, 3000, 512);
        assert_eq!(s, ["CARD_BUDGET_MB=14417", "STREAM_BUDGET_MB=3000"]);
        assert_eq!(e, [("REZ_KEPT_MIPS_MB", "1024".to_string()), ("REZ_INFLATE_CACHE_MB", "512".to_string())]);
        // Every switch passes the start's own value check: KEY=digits.
        for sw in s {
            let (k, v) = sw.split_once('=').unwrap();
            assert!(k.chars().all(|c| c.is_ascii_uppercase() || c == '_') && v.chars().all(|c| c.is_ascii_digit()) && v.len() <= 6);
        }
    }

    #[test]
    fn should_send_nothing_a_start_would_drop() {
        let (s, e) = plan(Reach::default(), 16384, Some(88), 1024, 3000, 512);
        assert!(s.is_empty() && e.is_empty());
    }

    #[test]
    fn should_read_what_the_start_hands_on() {
        let v22 = include_str!("testdata/play_amd_v22_memory.ps1");
        assert_eq!(reach(v22), Reach { card_target: false, card_budget: true, stream_budget: true, kept_mips: true, inflate_cache: false });
        assert_eq!(reach(&v22.replace("'REZ_TITLE_COUNTERS'", "'REZ_TITLE_COUNTERS','REZ_INFLATE_CACHE_MB'")), ALL);
        assert_eq!(reach("param()"), Reach::default());
    }
    #[test]
    fn current_target_matches_menu_without_reducing_the_card_budget_again() {
        let current = Reach { card_target: true, ..ALL };
        for card in [0, 8192, 16384] {
            let (s, e) = plan(current, card, Some(88), 2048, 0, 0);
            assert_eq!(s, ["VRAM_TARGET_PCT=88"]);
            assert_eq!(e, [("REZ_KEPT_MIPS_MB", "2048".to_string())]);
        }
    }

}
