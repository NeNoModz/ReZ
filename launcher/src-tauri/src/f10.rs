// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the game's own menu (F10, `settings.ini`) the Play page can set for a start
//! (engine V2.4 on). Every option starts as "as in the game menu": nothing is sent, and the
//! game keeps what its menu says. A chosen one goes to the engine as `REZ_F10_START`
//! (`key=value;...`, the menu's own keys and values): it is the start value of that row, the
//! row stays the player's to change and `settings.ini` is not written. The output size is the
//! exception: it goes as the start script's `RESOLUTION` switch.
//!
//! The keys and values are the engine's (`crates/rez-game/src/settings.rs`); its test
//! `should_know_every_option_and_value_the_launcher_offers` holds the same list.

use std::collections::BTreeMap;

use serde::Serialize;

/// The card a row works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Any,
    /// Hardware ray tracing: a Radeon from RDNA 2 on, or a GeForce RTX.
    RayTracing,
    /// A Radeon.
    Radeon,
    /// A Radeon from RDNA 1 (RX 5000) on: Anti-Lag 2.
    Rdna,
    /// A GeForce.
    GeForce,
    /// A GeForce RTX: DLSS.
    Rtx,
}

/// The card a start runs on, as far as the rows care.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Card {
    pub radeon: bool,
    /// A Radeon older than RDNA 1 (RX 400/500, Vega, R7/R9, HD).
    pub before_rdna: bool,
    /// A Radeon older than RDNA 2: no hardware ray tracing.
    pub before_rdna2: bool,
    /// RX 9000: FSR 4.
    pub rdna4: bool,
    pub geforce: bool,
    pub rtx: bool,
}

impl Card {
    /// The card of `vendor` ("AMD" or "NVIDIA", what the start asks for) with this adapter
    /// name; no adapter of that vendor (`None`): neither, so only the rows for every card.
    pub fn of(vendor: &str, name: Option<&str>, nv_generation: &str) -> Card {
        let Some(name) = name else { return Card::default() };
        if vendor == "NVIDIA" {
            let rtx = nv_generation != "other";
            return Card { geforce: true, rtx, ..Card::default() };
        }
        let upper = name.to_ascii_uppercase();
        let series = upper.find("RX ").and_then(|at| {
            let digits: String = upper[at + 3..].chars().take_while(char::is_ascii_digit).collect();
            (digits.len() >= 3).then_some(digits)
        });
        let four = series.as_deref().filter(|d| d.len() == 4).and_then(|d| d.chars().next());
        let old_name = upper.contains("VEGA") || upper.contains("RADEON VII") || upper.contains("RADEON HD")
            || upper.contains(" R7 ") || upper.contains(" R9 ");
        // "Radeon RX Vega 8 Graphics" has no series number; a three digit one is Polaris.
        let before_rdna = old_name || series.as_deref().is_some_and(|d| d.len() == 3 && (d.starts_with('4') || d.starts_with('5')));
        let before_rdna2 = before_rdna || four == Some('5');
        Card { radeon: true, before_rdna, before_rdna2, rdna4: four == Some('9'), ..Card::default() }
    }

    fn has(self, need: Need) -> bool {
        match need {
            Need::Any => true,
            Need::RayTracing => (self.radeon && !self.before_rdna2) || self.rtx,
            Need::Radeon => self.radeon,
            Need::Rdna => self.radeon && !self.before_rdna,
            Need::GeForce => self.geforce,
            Need::Rtx => self.rtx,
        }
    }
}

pub struct Option10 {
    pub key: &'static str,
    /// The heading it is listed under.
    pub group: &'static str,
    pub need: Need,
    pub values: &'static [&'static str],
}

const fn row(group: &'static str, key: &'static str, need: Need, values: &'static [&'static str]) -> Option10 {
    Option10 { key, group, need, values }
}

const OFF_ON: &[&str] = &["off", "on"];
const DENSITY: &[&str] = &["25%", "50%", "75%", "100%", "125%", "150%"];
const DETAIL: &[&str] = &["0.5", "0.75", "1", "1.5", "2", "4"];
const LEVELS: &[&str] = &["low", "medium", "high", "ultra"];
const STRENGTH: &[&str] = &["strong", "medium", "weak", "off"];

pub const RESOLUTION: &str = "resolution";

pub const F10_OPTIONS: &[Option10] = &[
    row("picture", RESOLUTION, Need::Any, &["1280x720", "1920x1080", "1920x1200", "2560x1080", "2560x1440", "2560x1600", "3200x1800", "3440x1440", "3840x1600", "3840x2160", "3840x2400", "5120x1440"]),
    row("picture", "display_mode", Need::Any, &["borderless", "windowed"]),
    row("picture", "vsync", Need::Any, OFF_ON),
    row("picture", "frame_rate", Need::Any, &["20", "30", "40", "60", "120", "unlimited"]),
    row("picture", "exposure", Need::Any, &["-1.0", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+1.0"]),
    row("picture", "gamma", Need::Any, &["9", "11", "13", "15", "17", "19", "21"]),
    row("upscaling", "upscaler", Need::Any, &["off", "fsr", "xess", "dlss"]),
    row("upscaling", "upscaler_mode", Need::Any, &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"]),
    row("upscaling", "upscaler_sharpening", Need::Any, &["off", "0.2", "0.4", "0.6", "0.8", "1"]),
    row("upscaling", "fsr_version", Need::Radeon, &["4", "3.1"]),
    row("upscaling", "upscaler_sharpener", Need::Rtx, &["rcas", "cas"]),
    row("upscaling", "ray_reconstruction", Need::Rtx, OFF_ON),
    row("upscaling", "dlss_preset", Need::Rtx, &["J", "K", "L", "M"]),
    row("latency", "antilag2", Need::Rdna, OFF_ON),
    row("latency", "antilag2_max_fps", Need::Rdna, &["off", "30", "40", "60", "90", "120", "144"]),
    row("latency", "reflex", Need::GeForce, &["off", "on", "boost"]),
    row("performance", "fps_mode", Need::Any, &["off", "on", "max"]),
    row("performance", "crowd_density", Need::Any, DENSITY),
    row("performance", "traffic_density", Need::Any, DENSITY),
    row("performance", "draw_scale", Need::Any, &["40%", "60%", "80%", "100%", "125%", "150%"]),
    row("detail", "texture_detail", Need::Any, &["full", "1 level down", "2 levels down"]),
    row("detail", "anisotropy", Need::Any, &["2x", "4x", "8x", "16x"]),
    row("detail", "lighting_vrs", Need::Any, &["off", "balanced", "performance"]),
    row("detail", "upscaler_mip_bias", Need::Any, &["off", "auto-soft", "-0.5", "-1"]),
    row("detail", "lod_scale", Need::Any, DETAIL),
    row("rt", "ray_tracing", Need::RayTracing, &["off", "lite", "full"]),
    row("rt", "global_illumination_quality", Need::RayTracing, LEVELS),
    row("rt", "rt_directional_shadows", Need::RayTracing, LEVELS),
    row("rt", "rt_local_shadows", Need::RayTracing, LEVELS),
    row("effects", "motion_blur", Need::Any, OFF_ON),
    row("effects", "depth_of_field", Need::Any, OFF_ON),
    row("effects", "vignette", Need::Any, OFF_ON),
    row("effects", "aim_vignette", Need::Any, OFF_ON),
    row("effects", "dark_edges", Need::Any, OFF_ON),
    row("effects", "heat_haze", Need::Any, OFF_ON),
    row("game", "first_person", Need::Any, OFF_ON),
    row("game", "first_person_fov", Need::Any, &["80", "90", "100", "110", "120"]),
    row("game", "weather_fix", Need::Any, OFF_ON),
    row("other", "discord_presence", Need::Any, OFF_ON),
    row("other", "panel_scale", Need::Any, &["75%", "100%", "125%", "150%", "200%"]),
    row("controller", "ds_triggers", Need::Any, &["on", "off", "auto"]),
    row("controller", "ds_haptics", Need::Any, &["auto", "on", "off"]),
    row("controller", "ds_lightbar", Need::Any, &["blue", "red", "amber", "magenta", "white", "off"]),
    row("controller", "ds_strength_left", Need::Any, STRENGTH),
    row("controller", "ds_strength_right", Need::Any, STRENGTH),
];

/// Choices only some cards take within a row every card has, and FSR 4 (RX 9000).
fn value_works(key: &str, value: &str, card: Card) -> bool {
    match (key, value) {
        ("upscaler", "dlss") => card.rtx,
        ("fsr_version", "4") => card.rdna4,
        _ => true,
    }
}

/// One row as the page lists it on this card.
#[derive(Debug, Serialize, PartialEq)]
pub struct Row {
    pub key: &'static str,
    pub group: &'static str,
    pub values: Vec<&'static str>,
}

/// The rows and values that work on `card`.
pub fn rows(card: Card) -> Vec<Row> {
    F10_OPTIONS
        .iter()
        .filter(|o| card.has(o.need))
        .map(|o| Row { key: o.key, group: o.group, values: o.values.iter().copied().filter(|v| value_works(o.key, v, card)).collect() })
        .filter(|r| !r.values.is_empty())
        .collect()
}

/// Whether a save may hold this choice (on some card).
pub fn known(key: &str, value: &str) -> bool {
    F10_OPTIONS.iter().any(|o| o.key == key && o.values.contains(&value))
}

/// What a start sends of the saved choices: those that work on `card`, in the table's order,
/// without the ray tracing rows when the player turned ray tracing off. First the output size
/// (the `RESOLUTION` switch), then `REZ_F10_START` (`None`: nothing chosen).
pub fn plan(chosen: &BTreeMap<String, String>, card: Card, rt_off: bool) -> (Option<String>, Option<String>) {
    let mut size = None;
    let mut pairs = Vec::new();
    for o in F10_OPTIONS.iter().filter(|o| card.has(o.need) && !(rt_off && o.group == "rt")) {
        let Some(value) = chosen.get(o.key).filter(|v| o.values.contains(&v.as_str()) && value_works(o.key, v, card)) else { continue };
        if o.key == RESOLUTION {
            size = Some(value.clone());
        } else {
            pairs.push(format!("{}={value}", o.key));
        }
    }
    (size, (!pairs.is_empty()).then(|| pairs.join(";")))
}

/// The pairs of a `REZ_F10_START` that change what a preparation makes (the screen effects
/// are part of the translated shaders); the others change nothing it builds.
pub fn prepared_part(start: &str) -> String {
    const SHADERS: [&str; 4] = ["depth_of_field", "vignette", "dark_edges", "heat_haze"];
    start.split(';').filter(|p| p.split_once('=').is_some_and(|(k, _)| SHADERS.contains(&k))).collect::<Vec<_>>().join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect()
    }

    fn radeon(name: &str) -> Card {
        Card::of("AMD", Some(name), "other")
    }

    fn has(card: Card, key: &str, value: &str) -> bool {
        rows(card).iter().any(|r| r.key == key && r.values.contains(&value))
    }

    #[test]
    fn should_offer_each_card_only_what_works_on_it() {
        let rx9 = radeon("AMD Radeon RX 9060 XT");
        assert!(has(rx9, "fsr_version", "4") && has(rx9, "antilag2", "on") && has(rx9, "ray_tracing", "full"));
        assert!(!has(rx9, "upscaler", "dlss") && !has(rx9, "reflex", "on") && !has(rx9, "dlss_preset", "K"));
        let rx7 = radeon("AMD Radeon RX 7800 XT");
        assert!(!has(rx7, "fsr_version", "4") && has(rx7, "fsr_version", "3.1"));
        let rx5 = radeon("AMD Radeon RX 5700 XT");
        assert!(has(rx5, "antilag2", "on") && !has(rx5, "ray_tracing", "full"));
        for old in ["Radeon RX 580 Series", "AMD Radeon RX Vega 64", "AMD Radeon(TM) Vega 8 Graphics", "AMD Radeon R9 200 Series"] {
            assert!(!has(radeon(old), "antilag2", "on") && !has(radeon(old), "ray_tracing", "off"), "{old}");
        }
        assert!(has(radeon("AMD Radeon(TM) 780M"), "ray_tracing", "lite"));
        let rtx = Card::of("NVIDIA", Some("NVIDIA GeForce RTX 4070"), "rtx40");
        assert!(has(rtx, "upscaler", "dlss") && has(rtx, "reflex", "boost") && has(rtx, "ray_reconstruction", "on"));
        assert!(!has(rtx, "antilag2", "on") && !has(rtx, "fsr_version", "3.1"));
        let gtx = Card::of("NVIDIA", Some("NVIDIA GeForce GTX 1660"), "other");
        assert!(has(gtx, "reflex", "on") && !has(gtx, "upscaler", "dlss") && !has(gtx, "ray_tracing", "full"));
        let none = Card::of("AMD", None, "other");
        assert!(has(none, "motion_blur", "off") && !has(none, "antilag2", "on") && !has(none, "reflex", "on"));
    }

    #[test]
    fn should_send_only_what_was_chosen_and_works_here() {
        let card = radeon("AMD Radeon RX 9060 XT");
        assert_eq!(plan(&chosen(&[]), card, false), (None, None), "as in the game menu: nothing");
        let picks = chosen(&[("resolution", "3440x1440"), ("upscaler_mode", "ultra quality"), ("upscaler", "xess"), ("reflex", "boost"), ("ray_tracing", "lite"), ("gamma", "99"), ("unknown", "1")]);
        assert_eq!(plan(&picks, card, false), (Some("3440x1440".into()), Some("upscaler=xess;upscaler_mode=ultra quality;ray_tracing=lite".into())));
        assert_eq!(plan(&picks, card, true).1.as_deref(), Some("upscaler=xess;upscaler_mode=ultra quality"), "ray tracing off");
        assert_eq!(plan(&chosen(&[("upscaler", "dlss")]), card, false), (None, None));
    }

    #[test]
    fn should_keep_only_the_screen_effects_for_the_preparation() {
        assert_eq!(prepared_part("upscaler=xess;vignette=off;motion_blur=off;heat_haze=off"), "vignette=off;heat_haze=off");
        assert_eq!(prepared_part("motion_blur=off"), "");
    }

    #[test]
    fn should_have_one_english_label_for_every_row() {
        let ui = include_str!("../../ui/app.js");
        for o in F10_OPTIONS {
            let label = format!("'f10.k.{}':", o.key);
            assert_eq!(ui.matches(&label).count(), 1, "{label}");
            assert_eq!(ui.matches(&format!("'f10.g.{}':", o.group)).count(), 1, "{}", o.group);
        }
    }
}
