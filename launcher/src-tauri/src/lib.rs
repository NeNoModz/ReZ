// SPDX-License-Identifier: GPL-3.0-or-later
//! ReZ launcher: lists the project's GTAHub releases, installs one
//! after checking its SHA-256 against GTAHub's own digest and its build
//! manifest, keeps the F1 menu's settings file, and starts the release's own
//! PowerShell launcher. It never ships or downloads game files.
//!
//! Linux (experimental): the same launcher starts the package's `linux/play.sh` under Proton; the
//! Windows-only pieces are behind `cfg(launcher_windows)` (see `build.rs`, `platform.rs`, `linux.rs`).
#![cfg_attr(not(launcher_windows), allow(dead_code))]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

mod advice;
mod memory;
mod mobile;
#[cfg(launcher_windows)]
mod pcinfo;
#[cfg(not(launcher_windows))]
#[path = "pcinfo_linux.rs"]
mod pcinfo;
mod linux;
mod platform;
mod perf;
mod prepare;
mod redact;
mod report;
mod providers;
mod safemode;
mod saves;
mod storage;
mod selfupdate;
mod settings;
mod session;
mod cachestate;
mod cachesize;
mod engineprep;
mod f10;
mod levels;
mod preplay;
mod menus;
mod nvidia;
mod webmods;
#[cfg(test)]
mod uiacl;

const REPO: &str = "NeNoModz/ReZ";
const UPSTREAM_DOWNLOADS: &str = "https://git.gtahub.st/ByBogdy/victory-bogdy";
const DISCORD: &str = "https://discord.gg/Q2qbVBvW9c";
const GTAHUB: &str = "https://github.com/NeNoModz/ReZ";
const USER_AGENT: &str = "ReZLauncher/0.1";
const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The F1 menu's keys and values, exactly as `scripts/PLAY_AMD.ps1` accepts them.
const MENU_ALLOWED: &[(&str, &[&str])] = &[
    ("REZ_MENU_PICTURE", &["series-s-fsr", "series-s", "1080p-to-1440p", "native-1440p", "series-x", "1080p-fsr"]),
    ("REZ_MENU_FSR_QUALITY", &["quality", "balanced", "performance"]),
    ("REZ_FSR_VERSION", &["", "3.1", "4"]),
    ("REZ_MENU_FRAMEGEN", &["0", "2"]),
    ("REZ_FPS_LINE", &["0", "1"]),
    ("REZ_PANEL", &["0", "1"]),
    ("REZ_AMBIENT_FLOOR", &["0", "low", "medium", "high"]),
    ("REZ_FULLSCREEN", &["", "1"]),
    ("REZ_MOUSE_CAPTURE", &["", "0", "1"]),
    ("REZ_FPS_CAP", &["", "20", "24", "30", "40", "50", "60", "90", "120", "144"]),
    ("REZ_IME_ENGLISH", &["", "1"]),
    ("REZ_DISCORD_PRESENCE", &["", "0"]),
    ("REZ_ANISOTROPY", &["", "16", "title"]),
    // Mouse camera, and which key or pad button is each face button (F1's own lines).
    ("REZ_MOUSE_SENSITIVITY", &["0.5", "1", "1.5", "2", "3"]),
    ("REZ_MOUSE_INVERT_Y", &["0", "1"]),
    ("REZ_KEY_A", &["", "32", "69", "70"]),
    ("REZ_KEY_B", &["", "27", "71", "81"]),
    ("REZ_KEY_X", &["", "82", "69", "70"]),
    ("REZ_KEY_Y", &["", "84", "81", "71"]),
    ("REZ_PAD_A", &["", "B", "X", "Y"]),
    ("REZ_PAD_B", &["", "A", "X", "Y"]),
    ("REZ_PAD_X", &["", "A", "B", "Y"]),
    ("REZ_PAD_Y", &["", "A", "B", "X"]),
];

/// The table of the chosen version's own `scripts/PLAY_AMD.ps1` (what that version applies at
/// a start), when it is installed and has one.
fn version_table() -> Option<settings::Table> {
    let tag = read_config().selected;
    if !valid_tag(&tag) {
        return None;
    }
    let script = std::fs::read_to_string(versions_dir().ok()?.join(&tag).join("scripts").join("PLAY_AMD.ps1")).ok()?;
    Some(settings::table_of_script(&script)).filter(|t| !t.is_empty())
}

/// What the settings page offers: the chosen version's table, else the launcher's own; nothing
/// for a version that keeps all of them in its F1 menu (its start never reads the settings file).
fn shown_table() -> settings::Table {
    if shown_facts(&read_config()).is_some_and(|f| f.settings_in_game) {
        return settings::Table::new();
    }
    version_table().unwrap_or_else(|| settings::table_of(MENU_ALLOWED))
}

/// What the start script of the version the Play page shows does with the launcher's choices.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct ScriptFacts {
    /// Self-contained (beta.23 on): see [`self_contained_by`].
    own: bool,
    /// It hands the Play page's frame generator, HDR and picture quality to the engine
    /// (`REZ_LAUNCHER_SWITCHES`, V1.8 on); earlier scripts clear them.
    launcher_switches: bool,
    /// Its settings (picture, FSR, mouse, keys...) live only in the game's F1 menu: a
    /// self-contained script without a `$menuAllowed` table never reads `amd-settings.txt`.
    settings_in_game: bool,
    /// The texture room / VRAM reserve arguments are only declared (accepted for the launcher's
    /// sake) and never used: their sliders would do nothing.
    texture_room_unused: bool,
    texture_reserve_unused: bool,
    /// It takes `GPU_VENDOR=AMD|NVIDIA` (engine V2.0 on): the Play page offers the AMD / NVIDIA
    /// choice and NVIDIA's options; with an earlier one the page stays as launcher 1.3.0's.
    gpu_vendor: bool,
    /// Its switch list takes `FRAME_GENERATOR` (FSR's generator asked for by name on NVIDIA).
    frame_generator_key: bool,
    /// Its switch list takes `MFG_UNLOCKER` (the RTX 20/30 frame generation unlock).
    mfg_unlocker: bool,
    vehicle_auto_center: bool,
    amd_nitidez: bool,
    /// V2.3 on: its engine and scripts take `REZ_PICTURE_MODE` (Xbox Series S / X with their
    /// picture); V2.2 reads only the console from it, so its picture list stays hidden.
    picture_modes: bool,
    /// V2.4 on: its start takes the Ultrawide On / Off (`ULTRAWIDE`), and a size picked in the
    /// F10 menu wins over the picture mode's.
    ultrawide: bool,
    /// V2.4 on: its start takes the game menu options ([`f10`]: `REZ_F10_START`, `RESOLUTION`).
    f10: bool,
}

/// Whether a script uses `$var` beyond declaring it (the `param` block names it once).
fn script_uses(script: &str, var: &str) -> bool {
    script.matches(var).count() > 1
}

/// The keys a start script lets through from `REZ_LAUNCHER_SWITCHES`: its
/// `$k -in @('XESS_FG', 'HDR', ...)` list; empty without one.
fn switch_keys(script: &str) -> Vec<String> {
    let Some(at) = script.find("$k -in @(") else { return Vec::new() };
    let list = &script[at + "$k -in @(".len()..];
    let Some(end) = list.find(')') else { return Vec::new() };
    list[..end]
        .split(',')
        .map(|s| s.trim().trim_matches('\'').trim_matches('"').to_string())
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .collect()
}

fn script_facts(own: bool, script: &str) -> ScriptFacts {
    let keys = switch_keys(script);
    let launcher_switches = script.contains("REZ_LAUNCHER_SWITCHES");
    ScriptFacts {
        own,
        launcher_switches,
        settings_in_game: own && !script.contains("$menuAllowed"),
        texture_room_unused: own && !script_uses(script, "$TextureRoomPercent"),
        // V2.2 on only names it to say it has no effect.
        texture_reserve_unused: own && (!script_uses(script, "$TextureTargetReserveMB") || script.contains("$noEffect.Add(\"-TextureTargetReserveMB")),
        gpu_vendor: launcher_switches && (keys.iter().any(|k| k == "GPU_VENDOR") || script.contains("$k -eq 'GPU_VENDOR'")),
        frame_generator_key: keys.iter().any(|k| k == "FRAME_GENERATOR"),
        mfg_unlocker: launcher_switches && (keys.iter().any(|k| k == "MFG_UNLOCKER") || script.contains("$k -eq 'MFG_UNLOCKER'")),
        vehicle_auto_center: launcher_switches
            && (keys.iter().any(|k| k == "VEHICLE_AUTO_CENTER") || script.contains("$k -eq 'VEHICLE_AUTO_CENTER'")),
        // Not where 'detail' reaches no texture setting (V2.2 on).
        amd_nitidez: launcher_switches && script.contains("$k -eq 'REVERB_BYPASS'") && script_uses(script, "$TextureProfile")
            && !script.contains("$noEffect.Add(\"-TextureProfile"),
        picture_modes: script.contains("REZ-PICTURE-MODES"),
        ultrawide: launcher_switches && script.contains("$k -eq 'ULTRAWIDE'"),
        f10: launcher_switches && script.contains("REZ_F10_START"),
    }
}

/// This PC's graphics adapters, read once.
fn gpu_adapters() -> &'static [nvidia::Adapter] {
    static ADAPTERS: std::sync::OnceLock<Vec<nvidia::Adapter>> = std::sync::OnceLock::new();
    ADAPTERS.get_or_init(pcinfo::adapters)
}

/// The vendor a start asks the engine for: the player's choice, else the card found
/// ([`nvidia::detected_vendor`]), else AMD (the engine's own default).
fn effective_vendor(choice: &str, detected: &str) -> &'static str {
    match (choice, detected) {
        ("NVIDIA", _) | ("", "NVIDIA") => "NVIDIA",
        _ => "AMD",
    }
}

/// The NVIDIA generation of this PC's NVIDIA card ("other" without one).
fn nv_generation_here(adapters: &[nvidia::Adapter]) -> &'static str {
    nvidia::nvidia_adapter(adapters).map_or("other", |a| nvidia::nv_generation(&a.name))
}

/// What a start adds to `REZ_LAUNCHER_SWITCHES` for the graphics card, after
/// [`launcher_switches`]: nothing for a script without `GPU_VENDOR` (launcher 1.3.0's start);
/// `GPU_VENDOR`, and on NVIDIA its frame generation and (where the script takes it and the
/// player placed its file) the RTX 20/30 unlock.
fn vendor_switches(facts: &ScriptFacts, vendor: &str, nv_fg: &str, generation: &str, unlocker: bool, unlocker_file: bool) -> Vec<String> {
    if !facts.gpu_vendor {
        return Vec::new();
    }
    let mut out = vec![format!("GPU_VENDOR={vendor}")];
    if vendor == "NVIDIA" {
        out.extend(nvidia::nv_fg_switches(nv_fg, generation, facts.frame_generator_key));
        if unlocker && unlocker_file && facts.mfg_unlocker && matches!(generation, "rtx20" | "rtx30") {
            out.push("MFG_UNLOCKER=1".into());
        }
    }
    out
}

impl ScriptFacts {
    /// A profile changes something only where the start reads the settings file or takes the
    /// Play page's switches: on V1.5-V1.7 its keys, texture room and ray tracing are all unused.
    fn profiles_useful(self) -> bool {
        !self.settings_in_game || self.launcher_switches
    }
}

/// [`script_facts`] of the version the Play page shows; `None` when none is installed.
fn shown_facts(config: &Config) -> Option<ScriptFacts> {
    let tag = shown_tag(config)?;
    start_script(&tag).ok().map(|(dir, script)| script_facts(self_contained(&tag, &dir, &script), &script))
}

/// What a save may hold: a value the launcher's table or the chosen version's takes.
fn saved_tables() -> Vec<settings::Table> {
    std::iter::once(settings::table_of(MENU_ALLOWED)).chain(version_table()).collect()
}

#[cfg(launcher_windows)]
fn local_app_data() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or_else(|| "LOCALAPPDATA is not set".into())
}
/// Linux: the XDG data folder (`~/.local/share`), under which the same `ReZ/...` layout is kept.
#[cfg(not(launcher_windows))]
fn local_app_data() -> Result<PathBuf, String> {
    platform::data_home(&|k| std::env::var(k).ok()).ok_or_else(|| "HOME is not set".into())
}
fn launcher_dir() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("ReZ").join("launcher"))
}
fn portable_versions(exe: &Path) -> Option<PathBuf> {
    let root = exe.parent()?;
    let versions = root.join("versions");
    let engine_beside_launcher = std::fs::read_dir(&versions).ok().is_some_and(|dirs| {
        dirs.flatten().any(|d| d.path().join("rez-engine.exe").is_file())
    });
    (root.join("REZ-PORTABLE.txt").is_file() || engine_beside_launcher).then_some(versions)
}
fn versions_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(portable_versions) {
        return Ok(dir);
    }
    Ok(launcher_dir()?.join("versions"))
}
fn settings_file() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("ReZ").join("amd-settings.txt"))
}
fn config_file() -> Result<PathBuf, String> {
    Ok(launcher_dir()?.join("config.json"))
}
fn default_tables() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("ReZ").join("providers").join("format-tables").join("bcpack-tables.bin"))
}

/// The first version whose program carries the BCPack tables inside it and makes its own
/// pipelines in the game at its first start: no table file, no preparation by the launcher.
const SELF_CONTAINED_FROM: &str = "v0.2.0-beta.23";

/// Whether a version is of that kind: by its number, or by what its folder holds (the
/// replacement shaders beside the program, or a start script that gives the program its own
/// data folder), so a test package under another name is told apart too.
fn self_contained_by(tag: &str, has_shader_replace: bool, script: &str) -> bool {
    // REZ_DATA_DIR: the engine's switches since its rename; LARP_DATA_DIR: the first beta.23 packages.
    version_key(tag) >= version_key(SELF_CONTAINED_FROM) || has_shader_replace || script.contains("REZ_DATA_DIR") || script.contains("LARP_DATA_DIR")
}

fn self_contained(tag: &str, dir: &Path, script: &str) -> bool {
    self_contained_by(tag, dir.join("shader-replace").is_dir(), script)
}

/// The pipeline cache of the versions that make their pipelines in the game (see
/// [`cachesize::engine_cache_in`]).
fn engine_cache_dir() -> Result<PathBuf, String> {
    Ok(cachesize::engine_cache_in(&local_app_data()?.join("ReZ")))
}

/// The launcher's preparation mark for `mode`: the mode plus the Play page's choices that change
/// the engine's warm pipeline manifest identity (HDR, render scale, frame generator, card/RAM
/// budgets), so changing one of them asks for a new preparation instead of a cold first game.
/// The exact engine environment PREPARE and PLAY share (sorted) and the graphics driver installed
/// are part of it too: a driver update or any switch the start would send differently asks again.
fn engine_mark(config: &Config, mode: &str, env: &[(String, String)], driver: &str) -> String {
    use sha2::Digest;
    // Ultrawide only patches the title's picture shape: the engine leaves it out of the identity.
    let without_ultrawide = |v: &str| v.split(';').filter(|p| !p.starts_with("ULTRAWIDE=")).collect::<Vec<_>>().join(";");
    let mut env: Vec<String> = env
        .iter()
        // Ownership is not a renderer or pipeline identity setting.
        .filter(|(k, _)| k != "REZ_OWNED_ADDONS")
        // Of the game menu options only the screen effects are in what a preparation makes.
        .map(|(k, v)| (k, if k == "REZ_F10_START" { f10::prepared_part(v) } else { v.clone() }))
        .filter(|(k, v)| !(k.as_str() == "REZ_F10_START" && v.is_empty()))
        .map(|(k, v)| format!("{k}={}", if k == "REZ_LAUNCHER_SWITCHES" { without_ultrawide(&v) } else { v }))
        .collect();
    env.sort();
    let identity = format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|env:{}|driver:{driver}",
        config.hdr_off,
        config.quality,
        config.frame_generator,
        config.vram_manual,
        config.texture_room,
        config.kept_mips_mb,
        config.stream_budget_mb,
        config.inflate_cache_mb,
        env.join("\u{1f}")
    );
    format!("{mode}+{}", &hex::encode(sha2::Sha256::digest(identity.as_bytes()))[..12])
}

/// The environment a preparation of `dir` runs with now and the mark it earns when it ends well,
/// both from the same settings read, so the mark always names the environment really prepared.
fn prepare_identity(config: &Config, dir: &Path, mode: &str) -> (Vec<(String, String)>, String) {
    let tag = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let env = prepare_env(config, tag, dir);
    let mark = engine_mark(config, mode, &env, &pcinfo::driver_identity());
    (env, mark)
}

/// V2.2 prepares shaders even on a fresh install without a recorded list.
fn engine_prepare_needed(config: &Config, dir: &Path, mode: &str) -> bool {
    let required = dir.file_name().and_then(|n| n.to_str()).is_some_and(providers::is_v22_or_later);
    if !required && config.skip_preparation {
        return false;
    }
    let Ok(cache) = engine_cache_dir() else { return required };
    let has_script = engineprep::script_of(dir).is_some();
    let has_list = engineprep::has_list(&cache);
    let marked = || engineprep::sha256_of(&dir.join("rez-engine.exe")).is_some_and(|sha| engineprep::prepared_when(&cache, &sha, &prepare_identity(config, dir, mode).1).is_some());
    if required {
        // Once per program and choices: an older version's cache is not enough, as the program
        // would remake its whole list inside the game, far slower than the preparation does.
        // Only V2.2 wrote the inventory `imported` reads; after it that file is a leftover.
        let v22 = dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("v2.2"));
        return !has_script || (!marked() && !(v22 && dir.join("rez-engine.exe").is_file() && engineprep::imported(&cache)));
    }
    engineprep::needed(has_script, has_list, has_script && has_list && marked())
}

#[test]
fn should_ask_a_new_preparation_when_a_choice_in_the_manifest_identity_changes() {
    let a = Config::default();
    let b = Config { hdr_off: !a.hdr_off, ..Default::default() };
    let c = Config { quality: "quality".into(), ..Default::default() };
    let m = |c: &Config, mode: &str| engine_mark(c, mode, &[], "1002:7590=32.0.1.1");
    assert_eq!(m(&a, "normal"), m(&Config::default(), "normal"));
    assert!(m(&a, "normal").starts_with("normal+"));
    assert_ne!(m(&a, "normal"), m(&b, "normal"));
    assert_ne!(m(&a, "normal"), m(&c, "normal"));
    assert_ne!(m(&a, "normal"), m(&a, "cap-20"));
}

#[test]
fn should_ask_a_new_preparation_when_the_driver_or_the_engine_environment_changes() {
    let c = Config::default();
    let env = vec![("REZ_LAUNCHER_SWITCHES".to_string(), "UPSCALER_SCALE=0.667".to_string())];
    let base = engine_mark(&c, "normal", &env, "1002:7590=32.0.1.1");
    assert_ne!(base, engine_mark(&c, "normal", &env, "1002:7590=32.0.1.2"));
    assert_ne!(base, engine_mark(&c, "normal", &[("REZ_LAUNCHER_SWITCHES".into(), "HDR=0".into())], "1002:7590=32.0.1.1"));
    // The order the environment is built in does not matter.
    let two = [("A".to_string(), "1".to_string()), ("B".to_string(), "2".to_string())];
    let swapped = [two[1].clone(), two[0].clone()];
    assert_eq!(engine_mark(&c, "normal", &two, "d"), engine_mark(&c, "normal", &swapped, "d"));
}

#[test]
fn v22_cannot_skip_a_missing_preparation() {
    let config = Config { skip_preparation: true, ..Default::default() };
    assert!(engine_prepare_needed(&config, Path::new("v2.2.0-test2"), "normal"));
    assert!(!engine_prepare_needed(&config, Path::new("v2.1.0"), "normal"));
}

/// The version the Play page shows: the chosen one when it is installed, else the newest.
fn shown_tag(config: &Config) -> Option<String> {
    let installed = installed_tags();
    if installed.contains(&config.selected) {
        Some(config.selected.clone())
    } else {
        installed.last().cloned()
    }
}

/// Of the version the Play page shows: `Some(true)` when it is self-contained, `None` when
/// none is installed.
fn shown_self_contained(config: &Config) -> Option<bool> {
    shown_facts(config).map(|f| f.own)
}

/// A release tag such as `v0.2.0-beta.9`: digits, dots, one dash part of letters, digits and dots.
fn valid_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix('v') else { return false };
    let (core, pre) = match rest.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (rest, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && pre.is_none_or(|p| !p.is_empty() && p.len() <= 32 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
        && tag.len() <= 48
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Config {
    game_dir: String,
    /// Explicit default-off CPU experiments selected by the player.
    experimental: BTreeMap<String, bool>,
    /// Linux: the Proton folder to use (one with `proton` in it); empty: PROTONPATH, else the newest GE-Proton or Proton Experimental.
    #[serde(skip_serializing_if = "String::is_empty")]
    linux_proton: String,
    tables_path: String,
    selected: String,
    skip_preparation: bool,
    texture_room: u32,
    texture_reserve_mb: u32,
    /// A named comparison set of the version's own launcher script
    /// (`-Experiment`); empty: none.
    experiment: String,
    /// Ray tracing (experimental, off by default): the version's `rt-lite`
    /// set, over the test mode above.
    ray_tracing: bool,
    /// The player set the ray tracing switch himself (launcher 1.6.0). V2.2 on, only then is it
    /// sent: an inherited or default "off" leaves ray tracing to the game's own menu.
    rt_chosen: bool,
    /// Frame generation of the Play page: "" or "fsr" (AMD FSR 2X, the game's own menu decides), "xess" (Intel XeSS 2X, V1.8 on)
    /// or "off".
    frame_generator: String,
    /// HDR of the Play page (launcher 1.3.0): off only when the player turns it off; on, the engine
    /// outputs HDR10 while Windows shows the display in HDR (V1.8's auto).
    hdr_off: bool,
    /// Picture quality of the Play page (launcher 1.3.0): "" or "performance" (AMD FSR upscales, the
    /// F1 menu's own render size), "quality" (native render size, sharper, slower).
    quality: String,
    /// Ray tracing starts prepared so far, by version (kept by the launcher,
    /// not by the settings page).
    rt_prepared: BTreeMap<String, u32>,
    /// The player's own saved profiles, by name (kept by the launcher, not by the settings page).
    profiles: BTreeMap<String, Profile>,
    /// The build to install: "znver2", "generic", or empty for the one this processor is for.
    cpu_build: String,
    /// Which default picture was already given (kept by the launcher): [`DEFAULTS_ROUND`].
    defaults_round: u32,
    /// Skip the intro (versions from beta.23: `REZ_SKIP_INTRO=1`); off by default.
    skip_intro: bool,
    /// Explicit user declaration of legitimately owned Ultimate Edition content.
    /// This is not an account or store entitlement verification.
    owned_addons: bool,
    /// The picture the player chose for the versions from beta.23 (kept by the launcher);
    /// empty: not chosen, so [`OWN_DEFAULT_PICTURE`].
    own_picture: String,
    /// The graphics card vendor of the Play page (launcher 1.4.0, engine V2.0 on): "AMD" or
    /// "NVIDIA" as the player chose; empty: the card found ([`effective_vendor`]).
    gpu_vendor: String,
    /// NVIDIA's frame generation of the Play page: "" (the game's F1 menu decides), "off",
    /// "dlss" (DLSS Frame Generation 2x, RTX 40 on), "mfg" (multi-frame, RTX 50), "fsr" (FSR's 2x).
    nv_frame_generation: String,
    /// The RTX 20/30 frame generation unlock (experimental; its file placed by the player).
    mfg_unlocker: bool,
    vehicle_auto_center: String,
    /// Ultrawide (engine V2.4 on): "" Auto (on screens wider than 16:9, or what the game's F10
    /// menu says), "on", "off".
    ultrawide: String,
    /// HDR "always on" of the Play page (with `hdr_off` false); both false: as the game menu says.
    hdr_on: bool,
    /// Game menu options chosen on the Play page ([`f10`]); a row not here is "as in the game menu".
    f10: BTreeMap<String, String>,
    amd_profile: String,
    /// V2.2 on: the card memory target by the card found ([`memory::auto_vram_pct`]); off: `texture_room`.
    /// Stored inverted so a config of an older launcher starts on Auto.
    vram_manual: bool,
    /// V2.2 on: kept finer texture levels, MB (0: the start's own).
    kept_mips_mb: u32,
    /// V2.2 on: the title's stream budget, MB, lower only (0: the title's own).
    stream_budget_mb: u32,
    /// V2.2 on: RAM for decompressed streaming data, MB (0: the engine's own, by the PC's RAM).
    inflate_cache_mb: u32,
}

/// The switches of the versions from beta.23 a start hands on from the launcher's own
/// environment as they are: neither the launcher nor that version's script clears them.
const EXPERIMENTAL_SWITCHES: &[&str] = &[
    "REZ_CPU_RESOURCE_SET",
    "REZ_CPU_REFRESH_CACHE",
    "REZ_CPU_OWNER_INDEX",
    "REZ_CPU_FLIGHT_FILTER",
    "REZ_FLIGHT_METADATA",
    "REZ_JOURNAL_PRUNE",
    "REZ_DESCRIPTOR_BLOCKS",
    "REZ_FINALS_PRUNE",
    "REZ_GEOMETRY_INDEX",
    "REZ_PLANNER_INDEX",
    "REZ_RELAY_SPARSE",
    "REZ_GEOMETRY_OVERLAP",
    "REZ_FLIGHT_SNAPSHOTS",
    "REZ_DEPENDENCY_REVERSE",
    "REZ_BRACKET_SUBSET",
    "REZ_PLANNER_EARLY_EXIT",
    "REZ_JOURNAL_CLEAN_SUMMARY",
    "REZ_JOURNAL_MARKER_BATCH",
    "REZ_USER_DATA_PLAN",
    "REZ_ROOT_BIND_OPS",
    "REZ_UPLOAD_INDEX",
    "REZ_GEOMETRY_IDLE",
    "REZ_RESOURCE_METADATA",
    "REZ_COMMAND_PACK",
    "REZ_PAGER_WORDS",
    "REZ_RT_LOG_CACHE",
    "REZ_BOOKKEEPING_MATH",
];

fn experimental_env(selected: &BTreeMap<String, bool>) -> Vec<(String, String)> {
    std::iter::once(("REZ_CPU_EXPERIMENT".to_string(), "0".to_string()))
        .chain(EXPERIMENTAL_SWITCHES.iter().map(|key| (key.to_string(), if selected.get(*key).copied().unwrap_or(false) { "1" } else { "0" }.to_string())))
        .collect()
}

const PASSED_THROUGH: &[&str] = &[
    "REZ_SKIP_INTRO",
    "REZ_MIMALLOC",
    "REZ_TITLE_USED_MB",
    "REZ_TITLE_DEFAULTS",
    "REZ_RDNA4_CULL_SKIP",
    "REZ_BC_HISTORY_REUSE",
    "REZ_SAMPLER_IN_VIEWS",
    "REZ_ANTILAG2",
    "REZ_AUDIO_WORKER",
    "REZ_INTERIOR_LIGHT",
];

/// The environment a start of a version from beta.23 gets on top of the launcher's own: the
/// switches above as `parent` has them, and the intro skipped when the player asked for it
/// (that choice wins over the environment's).
fn own_start_env(skip_intro: bool, parent: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = PASSED_THROUGH
        .iter()
        .filter_map(|k| parent(k).filter(|v| !v.is_empty()).map(|v| (k.to_string(), v)))
        .filter(|(k, _)| !(skip_intro && k == "REZ_SKIP_INTRO"))
        .collect();
    if skip_intro {
        out.push(("REZ_SKIP_INTRO".into(), "1".into()));
    }
    out
}

/// The picture a player starts with: Series S + AMD FSR with 2X frame generation.
const DEFAULT_PICTURE: &str = "series-s-fsr";
const DEFAULT_FRAMEGEN: &str = "2";
/// Raised when the defaults change, to give them once to the players who have the old ones.
const DEFAULTS_ROUND: u32 = 1;
/// The picture the versions from beta.23 start with until the player chooses another for them:
/// the engine's own Series X, without PC FSR (what their PLAY_AMD.ps1 does by default too).
const OWN_DEFAULT_PICTURE: &str = "series-x";

/// The picture a start uses: for a version from beta.23 its own choice (or [`OWN_DEFAULT_PICTURE`]),
/// for the earlier ones the F1 menu's (or [`DEFAULT_PICTURE`]).
fn start_picture(own: bool, own_picture: &str, menu_picture: Option<&str>) -> String {
    if own {
        if own_picture.is_empty() { OWN_DEFAULT_PICTURE } else { own_picture }.to_string()
    } else {
        menu_picture.filter(|p| !p.is_empty()).unwrap_or(DEFAULT_PICTURE).to_string()
    }
}

/// Whether a picture is one the launcher knows (the F1 menu's list).
fn known_picture(picture: &str) -> bool {
    MENU_ALLOWED.iter().any(|(k, v)| *k == "REZ_MENU_PICTURE" && v.contains(&picture))
}

/// The picture mode a V2.3 start sends and its console: the player's choice; `None` while the
/// game's own menu decides (nothing chosen) or for a version without picture modes.
fn launcher_picture_mode<'a>(facts: &ScriptFacts, own_picture: &'a str) -> Option<(&'a str, &'static str)> {
    if !facts.picture_modes || !known_picture(own_picture) {
        return None;
    }
    Some((own_picture, if own_picture.starts_with("series-s") { "series-s" } else { "series-x" }))
}

/// Saves the picture chosen for the versions from beta.23 (the earlier ones keep the F1 menu's).
#[tauri::command]
fn set_own_picture(picture: String) -> Result<State, String> {
    // Empty: as the game's own menu says (V2.3).
    if !picture.is_empty() && !known_picture(&picture) {
        return Err("invalid picture".into());
    }
    let mut c = read_config();
    c.own_picture = picture;
    write_config(&c)?;
    Ok(get_state())
}

/// The settings with the default picture given once: to new players, to those on the old
/// default (1080p to 1440p) and, as 2X, to those whose picture has FSR. Another picture is
/// the player's own choice and stays. `None`: nothing to change.
fn with_default_picture(current: &BTreeMap<String, String>) -> Option<BTreeMap<String, String>> {
    let picture = current.get("REZ_MENU_PICTURE").map_or("", String::as_str);
    let new = match picture {
        "" | "1080p-to-1440p" => DEFAULT_PICTURE,
        p if providers::picture_has_fsr(p) => p,
        _ => return None,
    };
    let mut out = current.clone();
    out.insert("REZ_MENU_PICTURE".into(), new.into());
    out.insert("REZ_MENU_FRAMEGEN".into(), DEFAULT_FRAMEGEN.into());
    (out != *current).then_some(out)
}

/// Gives the default picture once; whether an existing player's settings changed (the page says so).
#[tauri::command]
fn give_default_picture() -> Result<bool, String> {
    let mut config = read_config();
    if config.defaults_round >= DEFAULTS_ROUND {
        return Ok(false);
    }
    let current = read_settings();
    let changed = with_default_picture(&current);
    if let Some(new) = &changed {
        write_settings(new)?;
    }
    config.defaults_round = DEFAULTS_ROUND;
    write_config(&config)?;
    Ok(changed.is_some() && !current.is_empty())
}

/// A saved set of choices: the picture keys of the F1 menu, texture room and ray tracing, and
/// (launcher 1.3.0) the Play page's picture quality, frame generator and HDR. Profiles saved by
/// earlier launchers have none of the last three: empty / `None` leaves the current choice.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Profile {
    settings: BTreeMap<String, String>,
    texture_room: u32,
    ray_tracing: bool,
    /// [`Config::rt_chosen`]; false in profiles saved by earlier launchers.
    rt_chosen: bool,
    quality: String,
    frame_generator: String,
    hdr_off: Option<bool>,
    hdr_on: bool,
    /// `None` (profiles saved by earlier launchers, and the built-in ones): the current choices stay.
    f10: Option<BTreeMap<String, String>>,
}

/// The F1 menu keys a profile holds (the picture and texture choices, not the game switches).
const PROFILE_KEYS: &[&str] = &["REZ_MENU_PICTURE", "REZ_MENU_FSR_QUALITY", "REZ_MENU_FRAMEGEN", "REZ_ANISOTROPY"];
const PROFILES_MAX: usize = 20;

/// The launcher's own profiles: "Calidad", "Rendimiento" and "RT bonito". On a version whose start
/// takes the Play page's choices (V1.8 on) the F1 keys do nothing, so each also sets the picture
/// quality: "Calidad" the native render size, the others AMD FSR's; AMD FSR's frame generator and
/// HDR as the game decides, in all three.
fn builtin_profiles() -> Vec<(&'static str, Profile)> {
    let p = |picture: &str, fsr: &str, aniso: &str, room: u32, rt: bool, quality: &str| Profile {
        settings: BTreeMap::from([
            ("REZ_MENU_PICTURE".to_string(), picture.to_string()),
            ("REZ_MENU_FSR_QUALITY".to_string(), fsr.to_string()),
            ("REZ_MENU_FRAMEGEN".to_string(), "2".to_string()),
            ("REZ_ANISOTROPY".to_string(), aniso.to_string()),
        ]),
        texture_room: room,
        ray_tracing: rt,
        // Only "on" counts as a choice: a profile never turns ray tracing off behind the player.
        rt_chosen: rt,
        quality: quality.to_string(),
        frame_generator: "fsr".to_string(),
        hdr_off: Some(false),
        hdr_on: false,
        f10: None,
    };
    vec![
        ("quality", p("1080p-fsr", "quality", "16", 85, false, "quality")),
        ("performance", p("series-s-fsr", "balanced", "", 80, false, "performance")),
        ("rt-pretty", p("series-s-fsr", "quality", "16", 80, true, "")),
    ]
}

/// Puts a profile's Play page choices over the config, only where the version's start takes them
/// (`switches`) and only those the profile holds (an older profile keeps the current ones).
fn apply_play_choices(c: &mut Config, profile: &Profile, switches: bool) {
    if !switches {
        return;
    }
    // config.json can be edited by hand: only the values save_config itself takes.
    if matches!(profile.quality.as_str(), "performance" | "quality") {
        c.quality = profile.quality.clone();
    }
    if matches!(profile.frame_generator.as_str(), "fsr" | "xess" | "off") {
        c.frame_generator = profile.frame_generator.clone();
    }
    if let Some(off) = profile.hdr_off {
        c.hdr_off = off;
        c.hdr_on = profile.hdr_on && !off;
    }
    if let Some(chosen) = &profile.f10 {
        c.f10 = chosen.iter().filter(|(k, v)| f10::known(k, v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    }
}

fn valid_profile_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n == name && n.chars().count() <= 32 && !n.chars().any(char::is_control) && !builtin_profiles().iter().any(|(id, _)| *id == n)
}

/// The comparison set the ray tracing option starts.
const RT_SET: &str = "rt-lite";
/// Ray tracing starts that prepare first, whatever "skip preparation" says:
/// the first prepares the set's shaders, the second the ray tracing
/// pipelines the first run recorded (a run without the set never makes them).
const RT_PREPARED_STARTS: u32 = 2;

/// The release script's arguments for a picture of the F1 menu (or the launcher).
fn picture_args(picture: &str, script_text: &str) -> Vec<String> {
    let mut args = picture_args_only(picture, script_text);
    // A script that can start without PC FSR when AMD's SDK is missing, instead of stopping.
    if script_text.contains("FsrFallback") && args.iter().any(|a| a == "-FsrFrameGeneration") {
        args.push("-FsrFallback".to_string());
    }
    args
}

fn picture_args_only(picture: &str, script_text: &str) -> Vec<String> {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    match picture {
        // The 1080p scene upscaled to 1440p by AMD FSR (frame generation as saved: REZ_MENU_FRAMEGEN).
        "1080p-fsr" if script_text.contains("'1080p-fsr'") => {
            v(&["-Console", "series-x", "-Picture", "1080p-fsr", "-FsrFrameGeneration", "-FrameGenerationStartOff"])
        }
        // An older script: the Series X default.
        "1080p-fsr" => v(&["-Console", "series-x"]),
        "1080p-to-1440p" | "native-1440p" if script_text.contains("'1080p-to-1440p'") => {
            v(&["-Console", "series-x", "-Picture", picture])
        }
        "series-x" | "1080p-to-1440p" | "native-1440p" => v(&["-Console", "series-x"]),
        "series-s" => v(&["-Console", "series-s"]),
        _ => v(&["-Console", "series-s", "-FsrFrameGeneration", "-FrameGenerationStartOff"]),
    }
}

/// The environment a start's frame generator choice adds (and the script arguments it takes away):
/// FSR (or nothing chosen) leaves the game's own menu in charge; Intel XeSS makes its own swap chain
/// (`REZ_XESS_FG`, the DLLs in the version's `xess` folder; the swap chain keeps FSR's generator from running), so the FSR generator's switches go; off
/// turns the game's frame generation off (the environment wins over the F1 menu's row).
/// `switches`: the version's start takes the Play page's choices (V1.8 on); an earlier one has no
/// XeSS, so taking FSR's switches away there would only turn frame generation off.
fn frame_generator_env(choice: &str, switches: bool, args: &mut Vec<String>) -> Vec<(&'static str, &'static str)> {
    match choice {
        "xess" if switches => {
            args.retain(|a| a != "-FsrFrameGeneration" && a != "-FrameGenerationStartOff");
            vec![("REZ_XESS_FG", "2")]
        }
        "off" => vec![("REZ_FRAME_GENERATION", "off")],
        _ => Vec::new(),
    }
}

/// The Play page's choices as the start script's `REZ_LAUNCHER_SWITCHES` (`KEY=value;...`,
/// V1.8 on): the start script clears inherited `REZ_*`, so only this list reaches the engine.
/// HDR is always sent: on is the engine's auto (`HDR=1`, HDR10 while Windows shows the display in
/// HDR), so the switch the launcher shows wins over an `hdr=off` saved in the F1 menu.
/// V2.2 on (`v22`): HDR is sent only when the player turned it off on the Play page (on leaves the
/// engine's menu in charge).
fn launcher_switches(frame_env: &[(&'static str, &'static str)], hdr_off: bool, quality: &str, v22: bool) -> String {
    let mut parts: Vec<String> =
        frame_env.iter().filter_map(|(k, v)| k.strip_prefix("REZ_").map(|k| format!("{k}={v}"))).collect();
    if hdr_off {
        parts.push("HDR=0".into());
    } else if !v22 {
        parts.push("HDR=1".into());
    }
    // V2.2 on the scale goes by its own variable ([`engine_env`]): a suggestion loses to settings.ini.
    if quality == "quality" && !v22 {
        parts.push("UPSCALER_SCALE=1".into());
    }
    parts.join(";")
}

fn v20_play_options(config: &Config, facts: &ScriptFacts, vendor: &str, args: &mut Vec<String>, switches: &mut String) {
    if facts.vehicle_auto_center && matches!(config.vehicle_auto_center.as_str(), "on" | "off" | "auto") {
        switches.push_str(";VEHICLE_AUTO_CENTER=");
        switches.push_str(&config.vehicle_auto_center);
    }
    // Auto sends nothing: the start script then goes by the F10 menu's value, auto by default.
    if facts.ultrawide && matches!(config.ultrawide.as_str(), "on" | "off") {
        switches.push_str(";ULTRAWIDE=");
        switches.push_str(&config.ultrawide);
    }
    if facts.amd_nitidez && vendor == "AMD" && config.amd_profile == "nitidez" {
        args.extend(["-TextureProfile".into(), "detail".into()]);
        switches.push_str(";REVERB_BYPASS=1");
    }
}

/// What a start adds after its picture: preparation and comparison set.
/// Returns the arguments and whether it is a ray tracing start that prepares.
fn mode_args(config: &Config, tag: &str, script_text: &str) -> (Vec<String>, bool) {
    let sets = experiments_of(script_text);
    let rt = config.ray_tracing && sets.iter().any(|s| s == RT_SET);
    // A script that prepares with the start's own set (PLAY_AMD.ps1 -> PREPARE_AMD.ps1 -RuntimeSwitches).
    let prepares_set = script_text.contains("RuntimeSwitches");
    let rt_prepare = rt && prepares_set && config.rt_prepared.get(tag).copied().unwrap_or(0) < RT_PREPARED_STARTS;
    let mut args = Vec::new();
    if config.skip_preparation && !rt_prepare {
        args.push("-SkipPreparation".to_string());
    }
    if rt {
        // Ray tracing wins over the test mode.
        args.extend(["-Experiment".to_string(), RT_SET.to_string()]);
    } else if !config.experiment.is_empty() && sets.contains(&config.experiment) {
        // Only a set this version's own script names: anything else is dropped.
        args.extend(["-Experiment".to_string(), config.experiment.clone()]);
    }
    (args, rt_prepare)
}

/// The `-Experiment` names a version's `scripts/PLAY_AMD.ps1` accepts (its
/// `ValidateSet`), without `none`; empty for versions that have none.
fn experiments_of(script: &str) -> Vec<String> {
    let Some(at) = script.find("[string]$Experiment") else { return Vec::new() };
    let head = &script[..at];
    let Some(set) = head.rfind("[ValidateSet(") else { return Vec::new() };
    let list = &head[set + "[ValidateSet(".len()..];
    let Some(end) = list.find(")]") else { return Vec::new() };
    list[..end]
        .split(',')
        .map(|s| s.trim().trim_matches('\'').to_string())
        .filter(|s| !s.is_empty() && s != "none" && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .collect()
}

#[tauri::command]
fn experiments(tag: String) -> Vec<String> {
    if !valid_tag(&tag) {
        return Vec::new();
    }
    versions_dir()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join(&tag).join("scripts").join("PLAY_AMD.ps1")).ok())
        .map(|s| experiments_of(&s))
        .unwrap_or_default()
}

/// The settings of a PC that has none yet. On AMD ray tracing starts on, as V2.2 was tested, and the
/// picture is the 1440p one with AMD FSR and its 2X frame generation (V2.4's tested setup); other
/// cards start with ray tracing off and everything else "as the game's menu says".
fn first_config(amd: bool) -> Config {
    if amd {
        return Config { ray_tracing: true, own_picture: "1080p-fsr".into(), frame_generator: "fsr".into(), ..Config::default() };
    }
    Config::default()
}

#[cfg(test)]
mod first_config_tests {
    use super::*;

    #[test]
    fn amd_starts_with_the_fsr_picture_and_frame_generation_others_with_the_game_menu() {
        let amd = first_config(true);
        assert_eq!((amd.own_picture.as_str(), amd.frame_generator.as_str(), amd.ray_tracing), ("1080p-fsr", "fsr", true));
        assert!(known_picture(&amd.own_picture));
        let other = first_config(false);
        assert!(other.own_picture.is_empty() && other.frame_generator.is_empty() && !other.ray_tracing);
    }
}

fn read_config() -> Config {
    let saved = config_file()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok());
    normalize_config(saved.unwrap_or_else(|| first_config(nvidia::detected_vendor(gpu_adapters()) == "AMD")))
}

fn normalize_config(mut c: Config) -> Config {
    // Language is no longer a selectable title option. Ignore an older saved override.
    c.f10.remove("language");
    c.experimental.retain(|key, _| EXPERIMENTAL_SWITCHES.contains(&key.as_str()));
    if c.texture_room == 0 {
        c.texture_room = advice::DEFAULT_TEXTURE_ROOM;
    }
    if c.texture_reserve_mb == 0 {
        c.texture_reserve_mb = 3072;
    }
    c
}

pub mod audit_start;

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn read_settings() -> BTreeMap<String, String> {
    let Ok(text) = settings_file().and_then(|p| std::fs::read_to_string(p).map_err(|e| e.to_string())) else {
        return BTreeMap::new();
    };
    let tables = saved_tables();
    settings::known(&text, &tables.iter().collect::<Vec<_>>())
}

#[derive(Serialize)]
pub struct State {
    launcher_version: &'static str,
    config: Config,
    settings: BTreeMap<String, String>,
    /// The keys and values the settings page offers ([`shown_table`]).
    allowed: BTreeMap<String, Vec<String>>,
    installed: Vec<String>,
    game_ok: bool,
    tables_ok: bool,
    /// The version the Play page shows needs the player's table file (versions before beta.23).
    tables_needed: bool,
    /// That version keeps its picture options in the game's own menu and makes its pipelines
    /// in the game (beta.23 on).
    self_contained: bool,
    /// Its start takes the Play page's frame generator, HDR and picture quality (V1.8 on);
    /// those controls are hidden for the others ([`ScriptFacts::launcher_switches`]).
    launcher_switches: bool,
    vehicle_auto_center_supported: bool,
    ultrawide_supported: bool,
    /// V2.4 on: the game menu options that work on this card ([`f10::rows`]); empty for an
    /// earlier version.
    f10: Vec<f10::Row>,
    /// Whether Windows HDR is on for a display (`None`: not known).
    windows_hdr: Option<bool>,
    /// V2.3 on: the Play page offers the Xbox Series S / X picture modes ([`ScriptFacts::picture_modes`]).
    picture_modes: bool,
    amd_nitidez_supported: bool,
    /// Its settings are only in the game's F1 menu: the settings page points there.
    settings_in_game: bool,
    /// Its start ignores the texture room / VRAM reserve: their sliders are hidden.
    texture_room_unused: bool,
    texture_reserve_unused: bool,
    /// A profile would change something for it ([`ScriptFacts::profiles_useful`]); else the
    /// Play page hides the profile choice.
    profiles_useful: bool,
    /// The graphics card side of the Play page (launcher 1.4.0): see [`GpuState`].
    gpu: GpuState,
    pwsh_ok: bool,
    /// "windows" or "linux" (experimental): the Play page names what runs a start.
    platform: &'static str,
    /// Linux: the Proton a start would use (its folder name; empty: none found) and whether it is older than advised.
    proton: String,
    proton_old: bool,
    discord: &'static str,
    gtahub: &'static str,
}

/// A tag's numbers in order (`v0.2.0-beta.8.1` → 0, 2, 0, 8, 1); a release
/// without a pre-release part sorts after its betas.
fn version_key(tag: &str) -> (Vec<u64>, bool, Vec<u64>) {
    let numbers = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
    };
    let (core, pre) = tag.split_once('-').map_or((tag, None), |(c, p)| (c, Some(p)));
    (numbers(core), pre.is_none(), pre.map(numbers).unwrap_or_default())
}

fn installed_tags() -> Vec<String> {
    let mut tags: Vec<String> = versions_dir()
        .ok()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|t| valid_tag(t))
        .filter(|t| versions_dir().map(|d| d.join(t).join("rez-engine.exe").is_file()).unwrap_or(false))
        .collect();
    // By version, not as text: v0.2.0-beta.9 comes before v0.2.0-beta.11.
    tags.sort_by_key(|t| version_key(t));
    tags
}

fn game_ok(dir: &str) -> bool {
    !dir.is_empty() && Path::new(dir).join("game_scarlett_master.exe").is_file()
}

fn tables_path(c: &Config) -> Option<PathBuf> {
    if !c.tables_path.is_empty() && Path::new(&c.tables_path).is_file() {
        return Some(PathBuf::from(&c.tables_path));
    }
    default_tables().ok().filter(|p| p.is_file())
}

/// The size of a BCPack table file the runtime accepts (victory-formats `TABLES_SIZE`):
/// 128 x 9 u16 model frequencies, the rank tables, 512 u16 BC7 control words and
/// 255 dictionary entries per format.
const TABLES_SIZE: u64 = (128 * 9 * 2 + 256 + 64 + 256 + 64 + 64 + 512 * 2 + 255 * (6 + 16 + 8 + 32 + 2 + 16 + 4 + 32 + 25 + 33 + 50 + 66)) as u64;

/// Whether `bytes` look like the runtime's table file: the exact size, and every
/// frequency model tiles 65536 with no empty bucket (the runtime's own first check).
fn tables_bytes_valid(bytes: &[u8]) -> bool {
    if bytes.len() as u64 != TABLES_SIZE {
        return false;
    }
    (0..128).all(|m| {
        let used = m / 16 + 2;
        let mut at = 0u32;
        for b in 0..used {
            let at_byte = (m * 9 + b) * 2;
            let f = u32::from(u16::from_le_bytes([bytes[at_byte], bytes[at_byte + 1]]));
            if f == 0 {
                return false;
            }
            at += f << b.saturating_sub(1);
        }
        at == 1 << 16
    })
}

fn tables_file_valid(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == TABLES_SIZE)
        && std::fs::read(path).is_ok_and(|b| tables_bytes_valid(&b))
}

/// Looks for the player's own table file where people usually leave it: the game
/// folder, Downloads, Desktop and Documents (and their OneDrive copies), two
/// folders deep. Only `.bin` files of the exact size are read; nothing is
/// downloaded and nothing leaves the PC.
fn find_own_tables(c: &Config) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if !c.game_dir.is_empty() {
        roots.push(PathBuf::from(&c.game_dir));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for d in ["Downloads", "Desktop", "Documents", "OneDrive/Desktop", "OneDrive/Documents", "OneDrive/Escritorio", "OneDrive/Documentos", "Escritorio", "Documentos", "Descargas"] {
            roots.push(home.join(d));
        }
    }
    let mut budget = 20_000usize;
    fn walk(dir: &Path, depth: u32, budget: &mut usize) -> Option<PathBuf> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut dirs = Vec::new();
        for e in entries.flatten() {
            if *budget == 0 {
                return None;
            }
            *budget -= 1;
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && !kind.is_symlink() {
                dirs.push(path);
            } else if kind.is_file()
                && path.extension().is_some_and(|x| x.eq_ignore_ascii_case("bin"))
                && e.metadata().is_ok_and(|m| m.len() == TABLES_SIZE)
                && tables_file_valid(&path)
            {
                return Some(path);
            }
        }
        if depth == 0 {
            return None;
        }
        dirs.into_iter().find_map(|d| walk(&d, depth - 1, budget))
    }
    roots.iter().filter(|r| r.is_dir()).find_map(|r| walk(r, 2, &mut budget))
}

#[derive(Serialize)]
pub struct TablesFound {
    /// "ok" (already in place), "copied" (found and put in place), "invalid" (the
    /// chosen file is not a table file), "missing" (none found).
    status: &'static str,
    path: String,
    state: State,
}

/// Puts the player's own tables in the launcher's place if they are anywhere usual.
#[tauri::command]
fn detect_tables() -> Result<TablesFound, String> {
    let mut c = read_config();
    if let Some(p) = tables_path(&c) {
        if tables_file_valid(&p) {
            return Ok(TablesFound { status: "ok", path: p.display().to_string(), state: get_state() });
        }
        if !c.tables_path.is_empty() {
            return Ok(TablesFound { status: "invalid", path: p.display().to_string(), state: get_state() });
        }
    }
    let Some(found) = find_own_tables(&c) else {
        return Ok(TablesFound { status: "missing", path: String::new(), state: get_state() });
    };
    let target = default_tables()?;
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::copy(&found, &target).map_err(|e| e.to_string())?;
    if !tables_file_valid(&target) {
        return Err("the copied table file does not read back".into());
    }
    c.tables_path = target.display().to_string();
    write_atomic(&config_file()?, serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(TablesFound { status: "copied", path: found.display().to_string(), state: get_state() })
}

/// What the Play page says is missing when nothing can run a start.
#[cfg(launcher_windows)]
const RUNNER_MISSING: &str = "PowerShell 7 is required";
#[cfg(not(launcher_windows))]
const RUNNER_MISSING: &str = "bash and umu-run (umu-launcher) are required";

/// Linux: the Proton a start would use ([`linux::find_proton`]); on Windows there is none.
fn proton_pick(config: &Config) -> Option<platform::ProtonPick> {
    if cfg!(launcher_windows) {
        return None;
    }
    linux::find_proton(&|k| std::env::var(k).ok(), &config.linux_proton)
}

#[cfg(launcher_windows)]
mod pwsh;

#[cfg(launcher_windows)]
fn pwsh() -> Option<PathBuf> {
    pwsh::find()
}

/// Linux: what runs a start where Windows has PowerShell 7 - `bash` (absolute, from PATH) and
/// `umu-run` (umu-launcher, which starts Proton).
#[cfg(not(launcher_windows))]
fn pwsh() -> Option<PathBuf> {
    let found = |name: &str| {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).filter(|d| d.is_absolute()).map(|d| d.join(name)).find(|p| p.is_file())
    };
    found("umu-run")?;
    found("bash")
}

/// The graphics card side of the Play page (launcher 1.4.0).
#[derive(Serialize, Default)]
pub struct GpuState {
    /// The version the page shows takes `GPU_VENDOR` (engine V2.0 on): the AMD / NVIDIA choice
    /// and NVIDIA's panel are shown; else the page is launcher 1.3.0's.
    supported: bool,
    /// "AMD" or "NVIDIA": what a start asks for.
    vendor: &'static str,
    /// The vendor of the card found ("" when neither).
    detected: &'static str,
    /// The vendors present ("AMD", "NVIDIA").
    present: Vec<&'static str>,
    /// The NVIDIA card's name and generation ([`nvidia::nv_generation`]).
    nvidia_name: String,
    nv_generation: &'static str,
    /// The frame generation choices that card offers ([`nvidia::nv_fg_choices`]).
    nv_fg_choices: &'static [&'static str],
    /// The start takes `FRAME_GENERATOR` / `MFG_UNLOCKER`.
    frame_generator_key: bool,
    mfg_unlocker_supported: bool,
    /// `<engine>\mfg\winmm.dll` is there (placed by the player).
    mfg_unlocker_file: bool,
    /// NVIDIA's DLSS files in the version's `dlss` folder: "ok", "partial" or "missing".
    dlss: &'static str,
    /// The version's program has `nv-profile` (driver shader heap).
    nv_profile: bool,
    /// The NVIDIA Streamline release the DLSS files come from.
    dlss_version: &'static str,
}

fn gpu_state(config: &Config, facts: &ScriptFacts) -> GpuState {
    let adapters = gpu_adapters();
    let detected = nvidia::detected_vendor(adapters);
    let generation = nv_generation_here(adapters);
    let dir = shown_tag(config).and_then(|t| versions_dir().ok().map(|d| d.join(t)));
    let vendor = effective_vendor(&config.gpu_vendor, detected);
    let nv = facts.gpu_vendor && vendor == "NVIDIA";
    GpuState {
        supported: facts.gpu_vendor,
        vendor,
        detected,
        present: nvidia::vendors_present(adapters),
        nvidia_name: nvidia::nvidia_adapter(adapters).map(|a| a.name.clone()).unwrap_or_default(),
        nv_generation: generation,
        nv_fg_choices: nvidia::nv_fg_choices(generation),
        frame_generator_key: facts.frame_generator_key,
        mfg_unlocker_supported: facts.mfg_unlocker,
        mfg_unlocker_file: dir.as_deref().is_some_and(|d| nvidia::mfg_unlocker_file(d).is_file()),
        dlss: dir.as_deref().map_or("missing", nvidia::dlss_status),
        // The program is read only for a start on NVIDIA.
        dlss_version: nvidia::STREAMLINE_TAG,
        nv_profile: nv && dir.as_deref().is_some_and(|d| nvidia::nv_profile_supported(&d.join("rez-engine.exe"))),
    }
}

/// Fetches NVIDIA's DLSS files into the version's `dlss` folder ([`nvidia::install_dlss`]),
/// reporting `dlss-progress`.
#[tauri::command]
async fn install_dlss(app: AppHandle, tag: String) -> Result<State, String> {
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    let dir = versions_dir()?.join(&tag);
    if !dir.join("rez-engine.exe").is_file() {
        return Err("this version is not installed".into());
    }
    refuse_while_game_runs().await?;
    #[derive(Serialize, Clone)]
    struct DlssProgress {
        stage: &'static str,
        done: u64,
        total: u64,
    }
    let report = move |stage: &'static str, done: u64, total: u64| {
        let _ = app.emit("dlss-progress", DlssProgress { stage, done, total });
    };
    nvidia::install_dlss(client()?, dir, &report, &game_blocks_versions).await?;
    Ok(get_state())
}

/// The engine's `nv-profile` as administrator: "install" (2048 MiB shader heap) or "remove".
#[tauri::command]
async fn nv_profile(tag: String, action: String) -> Result<(), String> {
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    let args = nvidia::nv_profile_args(&action).ok_or("unknown action")?;
    let exe = versions_dir()?.join(&tag).join("rez-engine.exe");
    if !nvidia::nv_profile_supported(&exe) {
        return Err("this version has no nv-profile".into());
    }
    tauri::async_runtime::spawn_blocking(move || nvidia::run_elevated(&exe, args)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_state() -> State {
    let config = read_config();
    let facts = shown_facts(&config);
    let own = facts.map(|f| f.own);
    let facts = facts.unwrap_or_default();
    State {
        gpu: gpu_state(&config, &facts),
        launcher_version: LAUNCHER_VERSION,
        game_ok: game_ok(&config.game_dir),
        tables_ok: tables_path(&config).is_some_and(|p| tables_file_valid(&p)),
        tables_needed: own == Some(false),
        self_contained: own == Some(true),
        launcher_switches: facts.launcher_switches,
        vehicle_auto_center_supported: facts.vehicle_auto_center,
        ultrawide_supported: facts.ultrawide,
        f10: if facts.f10 { f10::rows(f10_card(&config)) } else { Vec::new() },
        windows_hdr: pcinfo::windows_hdr(),
        picture_modes: facts.picture_modes,
        amd_nitidez_supported: facts.amd_nitidez,
        settings_in_game: facts.settings_in_game,
        texture_room_unused: facts.texture_room_unused,
        texture_reserve_unused: facts.texture_reserve_unused,
        profiles_useful: facts.profiles_useful(),
        pwsh_ok: pwsh().is_some(),
        platform: if cfg!(launcher_windows) { "windows" } else { "linux" },
        proton: proton_pick(&config).map(|p| p.name).unwrap_or_default(),
        proton_old: proton_pick(&config).is_some_and(|p| p.old),
        settings: read_settings(),
        allowed: shown_table().into_iter().collect(),
        installed: installed_tags(),
        config,
        discord: DISCORD,
        gtahub: GTAHUB,
    }
}

#[tauri::command]
fn save_config(config: Config) -> Result<State, String> {
    let mut c = config;
    c.experimental.retain(|key, _| EXPERIMENTAL_SWITCHES.contains(&key.as_str()));
    c.f10.remove("language");
    if !c.selected.is_empty() && !valid_tag(&c.selected) {
        return Err("invalid version".into());
    }
    if !matches!(c.frame_generator.as_str(), "" | "fsr" | "xess" | "off") {
        return Err("invalid frame generator".into());
    }
    if !matches!(c.quality.as_str(), "" | "performance" | "quality") {
        return Err("invalid quality".into());
    }
    if !matches!(c.gpu_vendor.as_str(), "" | "AMD" | "NVIDIA") {
        return Err("invalid graphics card".into());
    }
    if !matches!(c.nv_frame_generation.as_str(), "" | "off" | "dlss" | "mfg" | "fsr") {
        return Err("invalid frame generator".into());
    }
    if !matches!(c.vehicle_auto_center.as_str(), "" | "on" | "off" | "auto") {
        return Err("invalid vehicle camera setting".into());
    }
    if !matches!(c.ultrawide.as_str(), "" | "on" | "off") {
        return Err("invalid ultrawide setting".into());
    }
    if let Some((key, _)) = c.f10.iter().find(|(k, v)| !f10::known(k, v)) {
        return Err(format!("invalid game menu option: {key}"));
    }
    c.hdr_on &= !c.hdr_off;
    if !matches!(c.amd_profile.as_str(), "" | "nitidez") {
        return Err("invalid AMD profile".into());
    }
    if c.experiment.len() > 40 || !c.experiment.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
        return Err("invalid test mode".into());
    }
    if !["", "znver2", "generic"].contains(&c.cpu_build.as_str()) {
        return Err("invalid build".into());
    }
    c.texture_room = c.texture_room.clamp(50, 97);
    c.texture_reserve_mb = c.texture_reserve_mb.min(8192);
    memory::check_mb("kept textures", c.kept_mips_mb, memory::KEPT_MIPS_RANGE)?;
    memory::check_mb("stream budget", c.stream_budget_mb, memory::STREAM_BUDGET_RANGE)?;
    memory::check_mb("streaming RAM", c.inflate_cache_mb, memory::INFLATE_CACHE_RANGE)?;
    let saved = read_config();
    // The game folder: empty or an existing folder. Only a new value is checked, so a folder that
    // went away (an unplugged drive) does not stop every other choice from being saved.
    if !game_dir_acceptable(&c.game_dir, &saved.game_dir) {
        return Err("the game folder does not exist".into());
    }
    // The table file is handed to the program (REZ_BCPACK_TABLES): only a real one is taken.
    // As the game folder, only a new value is checked: the page sends the whole config on every
    // save, and a saved file on an unplugged drive must not be lost to an unrelated toggle. A new
    // file that is not valid keeps the one saved before.
    if c.tables_path != saved.tables_path && !c.tables_path.is_empty() && !tables_file_valid(Path::new(&c.tables_path)) {
        c.tables_path = saved.tables_path.clone();
    }
    // The launcher's own count, never the page's copy.
    c.rt_prepared = saved.rt_prepared;
    c.profiles = saved.profiles;
    c.defaults_round = saved.defaults_round;
    c.own_picture = saved.own_picture;
    write_config(&c)?;
    Ok(get_state())
}

/// The error for a change the chosen version only takes in its own F1 menu (translated by the page).
const IN_F1_ONLY: &str = "this version takes these settings only in the game's F1 menu";

fn game_dir_acceptable(dir: &str, saved: &str) -> bool {
    dir.is_empty() || dir == saved || Path::new(dir).is_dir()
}

fn write_config(c: &Config) -> Result<(), String> {
    write_atomic(&config_file()?, serde_json::to_string_pretty(c).map_err(|e| e.to_string())?.as_bytes())
}

/// Saves the settings given over the file's: the page sends the one it changed, so a choice
/// made in the F1 menu since the page was drawn is not written over.
#[tauri::command]
fn save_settings(settings: BTreeMap<String, String>) -> Result<State, String> {
    write_settings(&settings)?;
    Ok(get_state())
}

/// Puts `settings` over the file's lines; the others stay, also those this launcher does not
/// know ([`settings::merged`]). The file is read again here, as the F1 menu may have saved since.
fn write_settings(settings: &BTreeMap<String, String>) -> Result<(), String> {
    let path = settings_file()?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let tables = saved_tables();
    let new = settings::merged(&text, settings, &tables.iter().collect::<Vec<_>>())?;
    write_atomic(&path, new.as_bytes())
}

/// The current settings with a profile's keys put over them.
fn merged_with(current: &BTreeMap<String, String>, profile: &Profile) -> BTreeMap<String, String> {
    let mut out = current.clone();
    for k in PROFILE_KEYS {
        if let Some(v) = profile.settings.get(*k) {
            out.insert((*k).to_string(), v.clone());
        }
    }
    out
}

#[tauri::command]
fn apply_profile(id: String) -> Result<State, String> {
    let mut c = read_config();
    let profile = builtin_profiles()
        .into_iter()
        .find(|(b, _)| *b == id)
        .map(|(_, p)| p)
        .or_else(|| c.profiles.get(&id).cloned())
        .ok_or("unknown profile")?;
    let facts = shown_facts(&c).unwrap_or_default();
    // The page hides profiles then; a call anyway must not report as applied what changed nothing.
    if !facts.profiles_useful() {
        return Err(IN_F1_ONLY.into());
    }
    write_settings(&merged_with(&read_settings(), &profile))?;
    c.texture_room = profile.texture_room.clamp(50, 97);
    c.ray_tracing = profile.ray_tracing;
    c.rt_chosen = profile.rt_chosen;
    apply_play_choices(&mut c, &profile, facts.launcher_switches);
    write_config(&c)?;
    Ok(get_state())
}

#[tauri::command]
fn save_profile(name: String) -> Result<State, String> {
    if !valid_profile_name(&name) {
        return Err("invalid profile name".into());
    }
    let mut c = read_config();
    if !c.profiles.contains_key(&name) && c.profiles.len() >= PROFILES_MAX {
        return Err("too many profiles".into());
    }
    let current = read_settings();
    let settings = PROFILE_KEYS.iter().filter_map(|k| current.get(*k).map(|v| ((*k).to_string(), v.clone()))).collect();
    let profile = Profile {
        settings,
        texture_room: c.texture_room,
        ray_tracing: c.ray_tracing,
        rt_chosen: c.rt_chosen,
        quality: c.quality.clone(),
        frame_generator: c.frame_generator.clone(),
        hdr_off: Some(c.hdr_off),
        hdr_on: c.hdr_on,
        f10: Some(c.f10.clone()),
    };
    c.profiles.insert(name, profile);
    write_config(&c)?;
    Ok(get_state())
}

#[tauri::command]
fn delete_profile(name: String) -> Result<State, String> {
    let mut c = read_config();
    c.profiles.remove(&name);
    write_config(&c)?;
    Ok(get_state())
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}
#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    prerelease: bool,
    draft: bool,
    published_at: Option<String>,
    body: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Serialize, Clone)]
pub struct ReleaseInfo {
    tag: String,
    name: String,
    prerelease: bool,
    published: String,
    notes: String,
    url: String,
    zip_size: u64,
    installable: bool,
    installed: bool,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .https_only(true)
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())
}

const ENGINE: &str = "v2.4.0";
const ZIP_SHA: &str = "b02963f4b084e674087864ac97f774028cc7dbe97bbffaa8ea0151ea9048b840";
const ZIP_NAME: &str = "victory-bogdy-v2.4.0-windows-x64-x86-64-v3.zip";
const PARTS: [u64; 4] = [50331648, 50331648, 50331648, 7765748];

// The four immutable files are known at build time. An API outage must not block installation.
fn pinned_engine() -> Vec<GhRelease> {
    let assets = PARTS.iter().enumerate().map(|(i, &size)| {
        let name = format!("{ZIP_NAME}.{:03}", i+1);
        GhAsset { browser_download_url: format!("{UPSTREAM_DOWNLOADS}/releases/download/{ENGINE}/{name}"),
            name, size, digest: None }
    }).collect();
    vec![GhRelease { tag_name: ENGINE.into(), name: Some("Upstream Bogdy runtime dependencies".into()),
        prerelease: false, draft: false, published_at: None, body: None,
        html_url: format!("{GTAHUB}/releases/tag/{ENGINE}"), assets }]
}

#[test]
fn offline_engine_catalog_is_complete() {
    let list = pinned_engine();
    let parts = engine_parts(&list).unwrap();
    assert_eq!(parts.len(), 4);
    assert_eq!(parts.iter().map(|p| p.size).sum::<u64>(), 158760692);
}

fn project_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().user_agent(USER_AGENT).https_only(true)
        .connect_timeout(std::time::Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            let allowed = match url.host_str() {
                Some("git.gtahub.st") => url.path().starts_with("/ByBogdy/victory-bogdy/"),
                Some("lucia.st") => url.path().starts_with("/git/ByBogdy/victory-bogdy/"),
                _ => false,
            };
            if allowed && url.scheme() == "https" && attempt.previous().len() < 4 {
                attempt.follow()
            } else { attempt.error("unexpected GTAHub redirect") }
        })).timeout(std::time::Duration::from_secs(600)).build().map_err(|e| e.to_string())
}

async fn fetch_releases() -> Result<Vec<GhRelease>, String> {
    project_client()?.get(format!("https://api.github.com/repos/{REPO}/releases"))
        .send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?
        .json().await.map_err(|e| e.to_string())
}

fn engine_parts(list: &[GhRelease]) -> Result<Vec<&GhAsset>, String> {
    let release = list.iter().find(|r| r.tag_name == ENGINE && !r.draft && !r.prerelease)
        .ok_or("V2.4.0 unavailable on GTAHub")?;
    PARTS.iter().enumerate().map(|(i, size)| {
        let name = format!("{ZIP_NAME}.{:03}", i+1);
        let mut matches = release.assets.iter().filter(|a| a.name == name);
        let asset = matches.next().ok_or_else(|| format!("Missing {name}"))?;
        if matches.next().is_some() || asset.size != *size ||
            asset.browser_download_url != format!("{UPSTREAM_DOWNLOADS}/releases/download/{ENGINE}/{name}") {
            return Err(format!("Invalid GTAHub part {name}"));
        }
        Ok(asset)
    }).collect()
}

async fn download_engine(list: &[GhRelease], path: &Path, progress: impl Fn(u64,u64) + Send + Sync) -> Result<(), String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let parts = engine_parts(list)?;
    let http = project_client()?;
    let mut file = tokio::fs::File::create(path).await.map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let total = PARTS.iter().sum();
    for asset in parts {
        let mut attempts = 0;
        let response = loop {
            attempts += 1;
            match http.get(&asset.browser_download_url).send().await.and_then(|r| r.error_for_status()) {
                Ok(response) => break response,
                Err(e) if attempts < 3 && (e.is_timeout() || e.is_connect() || e.status().is_some_and(|s| s.is_server_error())) => {
                    tokio::time::sleep(std::time::Duration::from_millis(500 * attempts)).await;
                }
                Err(e) => return Err(format!("{}: {e}", asset.name)),
            }
        };
        let mut stream = response.bytes_stream();
        let mut received = 0u64;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            received += chunk.len() as u64;
            if received > asset.size { return Err(format!("Oversized {}", asset.name)); }
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            hasher.update(&chunk);
            done += chunk.len() as u64;
            progress(done, total);
        }
        if received != asset.size { return Err(format!("Incomplete {}",asset.name)); }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    if hex::encode(hasher.finalize()) != ZIP_SHA { return Err("V2.4.0 SHA-256 mismatch".into()); }
    Ok(())
}

#[test]
#[ignore = "Downloads the official V2.4.0 release into a temporary directory"]
fn gtahub_live_install() {
    tauri::async_runtime::block_on(async {
        let mut list = pinned_engine();
        let root = std::env::temp_dir().join(format!("victory-gtahub-test-{}",std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("v2.4.0.zip.part");
        download_engine(&list,&path,|_,_|{}).await.unwrap();
        let dir = install_checked_zip(ENGINE,&root,path,root.join("stage"),&|_|{}).await.unwrap();
        assert_eq!(sha256_file(&dir.join("rez-engine.exe")).unwrap(),"66268d7dfc09e19093f3befa908aad7b6cf305d33fcaf890a3e593bb47e63348");
        let cache = root.join(format!("{ZIP_SHA}.zip"));
        assert!(providers::file_ok(&cache, ZIP_SHA));
        for (name, _) in providers::v22_pins("AMD") {
            std::fs::write(dir.join(name), b"corrupt").unwrap();
        }
        std::fs::remove_file(dir.join("xess/libxess.dll")).unwrap();
        std::fs::write(dir.join("keep.ini"), b"keep").unwrap();
        providers::install_runtime(&client().unwrap(), ENGINE, &dir, "AMD").await.unwrap();
        assert!(!providers::runtime_repair_needed(ENGINE, &dir, "AMD"));
        std::fs::remove_file(cache).unwrap();
        std::fs::remove_file(dir.join("fsr/amd_fidelityfx_loader_dx12.dll")).unwrap();
        providers::install_runtime(&client().unwrap(), ENGINE, &dir, "AMD").await.unwrap();
        assert!(!providers::runtime_repair_needed(ENGINE, &dir, "AMD"));
        assert_eq!(std::fs::read(dir.join("keep.ini")).unwrap(), b"keep");
        std::fs::remove_dir_all(&root).unwrap();
        let r = list.iter_mut().find(|r|r.tag_name==ENGINE).unwrap();
        r.assets.reverse();
        assert!(engine_parts(&list).is_ok());
        let r = list.iter_mut().find(|r|r.tag_name==ENGINE).unwrap();
        r.assets.retain(|a| !a.name.ends_with(".003"));
        assert!(engine_parts(&list).is_err());
    });
}

/// Whether this processor is one the znver2 builds are made for: they hold SSE4a, which Intel
/// never had, and may hold what came with Zen 2 ([`zen2_marks`]).
fn runs_znver2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("sse4a")
            && std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("bmi2")
            && std::arch::is_x86_feature_detected!("fma")
            && has_zen2_marks()
    }
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// CLWB and RDPID in CPUID leaf 7's EBX and ECX: Zen 2 brought both. Zen and Zen+ have neither,
/// and the Ryzen 3 3200G and Ryzen 5 3400G are Zen+ whatever their number says.
fn zen2_marks(ebx: u32, ecx: u32) -> bool {
    ebx & (1 << 24) != 0 && ecx & (1 << 22) != 0
}

/// [`zen2_marks`] of this processor.
#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
fn has_zen2_marks() -> bool {
    // SAFETY: every x86-64 processor has CPUID; leaf 7 is read only where there is one.
    unsafe {
        if std::arch::x86_64::__cpuid(0).eax < 7 {
            return false;
        }
        let leaf = std::arch::x86_64::__cpuid_count(7, 0);
        zen2_marks(leaf.ebx, leaf.ecx)
    }
}

#[cfg(test)]
#[test]
fn should_take_a_processor_for_zen2_only_with_clwb_and_rdpid() {
    let (clwb, rdpid) = (1u32 << 24, 1u32 << 22);
    assert!(zen2_marks(clwb | 1 << 5, rdpid | 1));
    assert!(!zen2_marks(1 << 5, 0));
    assert!(!zen2_marks(clwb, 0));
    assert!(!zen2_marks(0, rdpid));
}

/// The ZIP for this processor: znver2 where it runs, else the generic one. A
/// release with only the other is still offered (`preflight` says what that means).
fn zip_asset(r: &GhRelease) -> Option<&GhAsset> {
    zip_asset_for(r, wants_znver2(&read_config().cpu_build, runs_znver2()))
}

/// The player's choice of build, else what the processor is for.
fn wants_znver2(choice: &str, runs: bool) -> bool {
    match choice {
        "znver2" => true,
        "generic" => false,
        _ => runs,
    }
}

/// What an installed version was built for ("znver2" or the generic target), as its manifest says.
fn built_for(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("build-info.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(v.get("cpuTarget")?.as_str()?.to_string())
}

#[cfg(test)]
#[test]
fn should_follow_the_players_build_before_the_processor() {
    assert!(wants_znver2("", true) && !wants_znver2("", false));
    assert!(wants_znver2("znver2", false) && !wants_znver2("generic", true));
}

fn zip_asset_for(r: &GhRelease, znver2: bool) -> Option<&GhAsset> {
    let head = format!("rez-{}-windows-x64-", r.tag_name);
    let zips = || {
        r.assets.iter().filter(|a| {
            a.name.starts_with(&head)
                && a.name.ends_with(".zip")
                && a.digest.as_deref().is_some_and(|d| d.starts_with("sha256:") && d.len() == 71)
        })
    };
    let wanted = format!("{head}{}.zip", if znver2 { "znver2" } else { "generic" });
    // Since V1.4 there is one build for x86-64-v3 (AVX2, BMI2, FMA, MOVBE): Ryzen and Intel Haswell on.
    let v3 = format!("{head}x86-64-v3.zip");
    zips().find(|a| a.name == wanted).or_else(|| zips().find(|a| a.name == v3)).or_else(|| zips().next())
}

#[cfg(test)]
#[test]
fn should_take_the_x86_64_v3_zip_when_the_release_has_only_that_one() {
    let asset = |name: &str| GhAsset { name: name.into(), size: 1, digest: Some(format!("sha256:{}", "0".repeat(64))), browser_download_url: String::new() };
    let release = |names: &[&str]| GhRelease {
        tag_name: "v1.5.0".into(),
        name: None,
        prerelease: false,
        draft: false,
        published_at: None,
        body: None,
        html_url: String::new(),
        assets: names.iter().map(|n| asset(n)).collect(),
    };
    let v3 = "rez-v1.5.0-windows-x64-x86-64-v3.zip";
    let only_v3 = release(&["rez-engine.exe", v3]);
    assert_eq!(zip_asset_for(&only_v3, true).unwrap().name, v3);
    assert_eq!(zip_asset_for(&only_v3, false).unwrap().name, v3);
    let all = release(&[v3, "rez-v1.5.0-windows-x64-generic.zip", "rez-v1.5.0-windows-x64-znver2.zip"]);
    assert_eq!(zip_asset_for(&all, true).unwrap().name, "rez-v1.5.0-windows-x64-znver2.zip");
    assert_eq!(zip_asset_for(&all, false).unwrap().name, "rez-v1.5.0-windows-x64-generic.zip");
}

/// The name PACKAGE_RELEASE_AMD.ps1 gives V2.2's ZIP (`rez-v<Version>-windows-x64-<cpuTarget>.zip`,
/// cpuTarget from build-info.json) is the one the launcher installs, on any processor; without
/// GTAHub's SHA-256 digest it is not offered.
#[cfg(test)]
#[test]
fn should_install_the_v220_zip_the_packaging_script_names() {
    let zip = "rez-v2.2.0-windows-x64-x86-64-v3.zip";
    let release = |digest: Option<String>| GhRelease {
        tag_name: "v2.2.0".into(),
        name: Some("V2.2".into()),
        prerelease: false,
        draft: false,
        published_at: None,
        body: None,
        html_url: String::new(),
        assets: vec![
            GhAsset { name: "SHA256SUMS.txt".into(), size: 1, digest: digest.clone(), browser_download_url: String::new() },
            GhAsset { name: zip.into(), size: 1, digest, browser_download_url: String::new() },
        ],
    };
    let r = release(Some(format!("sha256:{}", "a".repeat(64))));
    assert!(valid_tag(&r.tag_name));
    assert_eq!(zip_asset_for(&r, true).unwrap().name, zip);
    assert_eq!(zip_asset_for(&r, false).unwrap().name, zip);
    assert!(zip_asset_for(&release(None), false).is_none());
    assert!(version_key("v2.2.0") > version_key("v2.2.0-test2") && version_key("v2.2.0") > version_key("v2.1.0"));
}

/// Whether this processor runs x86-64-v3 builds (what Rust's `x86-64-v3` target asks for).
fn runs_x86_64_v3() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::is_x86_feature_detected as has;
        has!("avx2") && has!("bmi1") && has!("bmi2") && has!("fma") && has!("lzcnt") && has!("movbe") && has!("f16c") && has!("xsave")
    }
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// What would stop this version on this PC: "vcruntime" (Visual C++ runtime
/// missing), "cpu" (a znver2 build on a processor that does not run it), "d3d12"
/// (Windows 10 without shader model 6.6: Microsoft's runtime can be fetched); and what
/// would leave frame generation off without a word: "fsr" (AMD's SDK missing), "fgpic"
/// (2X with a picture without FSR).
#[tauri::command]
fn preflight(tag: String) -> Result<Vec<&'static str>, String> {
    let (dir, script) = start_script(&tag)?;
    let own = self_contained(&tag, &dir, &script);
    let mut out = Vec::new();
    if let Some(root) = std::env::var_os("SystemRoot").map(PathBuf::from) {
        let system = root.join("System32");
        if ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"].iter().any(|d| !system.join(d).is_file() && !dir.join(d).is_file()) {
            out.push("vcruntime");
        }
    }
    if built_for(&dir).as_deref() == Some("x86-64-v3") && !runs_x86_64_v3() {
        out.push("cpu3");
    }
    if built_for(&dir).as_deref() == Some("znver2") && !runs_znver2() {
        out.push("cpu");
    }
    if providers::needs_d3d12(pcinfo::windows_build(), pcinfo::shader_model_66(), &dir) {
        out.push("d3d12");
    }
    if own {
        // AMD's libraries come in the version's own `fsr` folder, and the picture options are
        // the game's own menu's: only a package that lost those libraries is said.
        if providers::fsr_missing(&dir.join("fsr")) {
            out.push("fsr");
        }
        return Ok(out);
    }
    let settings = read_settings();
    let get = |k: &str, or: &str| settings.get(k).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| or.into());
    let sdk_missing = local_app_data().is_ok_and(|l| providers::fsr_missing(&providers::fsr_dir(&l)));
    out.extend(providers::picture_warnings(&get("REZ_MENU_PICTURE", DEFAULT_PICTURE), &get("REZ_MENU_FRAMEGEN", DEFAULT_FRAMEGEN), sdk_missing));
    Ok(out)
}

/// Dedicated memory of the card a start runs on (the vendor's largest), MiB; 0 when unknown.
fn card_vram_mb(adapters: &[nvidia::Adapter], vendor: &str) -> u64 {
    adapters.iter().filter(|a| nvidia::vendor_name(a.vendor_id) == vendor).map(|a| a.vram_mb).max().unwrap_or(0)
}

/// The card the game menu options are for: the one a start runs on.
fn f10_card(config: &Config) -> f10::Card {
    let adapters = gpu_adapters();
    let vendor = effective_vendor(&config.gpu_vendor, nvidia::detected_vendor(adapters));
    let name = adapters.iter().filter(|a| nvidia::vendor_name(a.vendor_id) == vendor).max_by_key(|a| a.vram_mb).map(|a| a.name.as_str());
    f10::Card::of(vendor, name, nv_generation_here(adapters))
}

/// Replaces the value after `-TextureRoomPercent` (the start's VRAM target argument).
fn set_texture_room_arg(args: &mut [String], pct: u32) {
    if let Some(i) = args.iter().position(|a| a == "-TextureRoomPercent") {
        if let Some(v) = args.get_mut(i + 1) {
            *v = pct.to_string();
        }
    }
}

/// The settings page's card memory facts: the chosen card's memory, the recommended target, ranges.
#[tauri::command]
fn memory_advice() -> memory::Advice {
    let config = read_config();
    let adapters = gpu_adapters();
    let vendor = effective_vendor(&config.gpu_vendor, nvidia::detected_vendor(adapters));
    let script = shown_tag(&config).and_then(|tag| start_script(&tag).ok()).map(|(_, s)| s).unwrap_or_default();
    memory::advice(card_vram_mb(adapters, vendor), memory::reach(&script))
}

/// The card a runtime repair is for: the Play page's choice, else the card found.
fn repair_vendor() -> &'static str {
    effective_vendor(&read_config().gpu_vendor, nvidia::detected_vendor(gpu_adapters()))
}

/// Use a local PowerShell installation or provision the verified portable runtime.
#[tauri::command]
async fn ensure_pwsh() -> Result<bool, String> {
    #[cfg(launcher_windows)]
    if pwsh().is_none() {
        pwsh::ensure().await?;
        return pwsh().map(|_| true).ok_or_else(|| RUNNER_MISSING.to_owned());
    }
    Ok(false)
}

#[tauri::command]
async fn repair_runtime(tag: String) -> Result<bool, String> {
    let (dir, _) = start_script(&tag)?;
    ensure_pwsh().await?;
    let vendor = repair_vendor();
    if !providers::runtime_repair_needed(&tag, &dir, vendor) {
        return Ok(false);
    }
    providers::install_runtime(&client()?, &tag, &dir, vendor).await?;
    Ok(true)
}

/// Fetches what a start lacks, when the player says so: "fsr" (AMD's SDK, by the version's own
/// script) or "d3d12" (Microsoft's runtime, beside the version's program). See [`providers`].
#[tauri::command]
async fn install_provider(tag: String, which: String) -> Result<(), String> {
    let (dir, script) = start_script(&tag)?;
    match which.as_str() {
        "fsr" if providers::runtime_repair_for(&tag) => providers::install_runtime(&client()?, &tag, &dir, repair_vendor()).await,
        "fsr" if self_contained(&tag, &dir, &script) => {
            Err("AMD's FSR files are missing from this version's folder: uninstall it and install it again".into())
        }
        "fsr" => {
            let script = dir.join("scripts").join("INSTALL_AMD_FSR.ps1");
            if !script.is_file() {
                return Err("this version has no AMD SDK installer".into());
            }
            let shell = pwsh().ok_or("PowerShell 7 is required")?;
            tauri::async_runtime::spawn_blocking(move || providers::install_fsr(&shell, &script)).await.map_err(|e| e.to_string())??;
            if providers::fsr_missing(&providers::fsr_dir(&local_app_data()?)) {
                return Err("AMD's SDK is still missing after its installer".into());
            }
            Ok(())
        }
        "d3d12" => providers::install_d3d12(client()?, dir).await,
        _ => Err("unknown library".into()),
    }
}

#[tauri::command]
async fn list_releases() -> Result<Vec<ReleaseInfo>, String> {
    Ok(local_release_infos(&installed_tags()))
}

/// The explicit directory takes precedence, including when empty of releases.
/// Otherwise the portable launcher discovers packages beside its executable.
fn release_dir(explicit: Option<std::ffi::OsString>, exe: Option<&Path>) -> Option<PathBuf> {
    explicit.filter(|d| !d.is_empty()).map(PathBuf::from)
        .or_else(|| exe.and_then(Path::parent).map(|dir| dir.join("local-releases")))
}

/// Both catalogue discovery and installation use the very same directory.
fn local_release_dir() -> Option<PathBuf> {
    release_dir(std::env::var_os("REZ_LOCAL_RELEASE_DIR"), std::env::current_exe().ok().as_deref())
}

fn local_release_infos(installed: &[String]) -> Vec<ReleaseInfo> {
    let local = local_release_dir().map_or_else(Vec::new, |dir| local_release_infos_in(&dir, installed));
    merge_installed_releases(local, installed)
}

fn local_release_infos_in(dir: &Path, installed: &[String]) -> Vec<ReleaseInfo> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(tag) = name.strip_suffix(".zip") else { continue };
        if !valid_tag(tag) || !matches!(local_release_in(dir, tag), Ok(Some(_))) {
            continue;
        }
        out.push(ReleaseInfo {
            tag: tag.to_string(),
            name: format!("{tag} (local package)"),
            prerelease: tag.contains('-'),
            published: String::new(),
            notes: "Local ReZ package. Its SHA-256 is checked at installation.".into(),
            url: String::new(),
            zip_size: entry.metadata().map_or(0, |m| m.len()),
            installable: true,
            installed: installed.iter().any(|t| t == tag),
        });
    }
    out
}

/// An installed version remains visible even after its source ZIP is moved or
/// deleted. An installed-only row cannot be used to download or reinstall it.
fn merge_installed_releases(local: Vec<ReleaseInfo>, installed: &[String]) -> Vec<ReleaseInfo> {
    let mut by_tag: BTreeMap<String, ReleaseInfo> = local.into_iter().map(|r| (r.tag.clone(), r)).collect();
    for tag in installed.iter().filter(|tag| valid_tag(tag)) {
        by_tag.entry(tag.clone()).and_modify(|r| r.installed = true).or_insert_with(|| ReleaseInfo {
            tag: tag.clone(),
            name: format!("{tag} (installed)"),
            prerelease: tag.contains('-'),
            published: String::new(),
            notes: "Already installed. No local package is available to reinstall this version.".into(),
            url: String::new(),
            zip_size: 0,
            installable: false,
            installed: true,
        });
    }
    let mut out: Vec<_> = by_tag.into_values().collect();
    out.sort_by(|a, b| version_key(&b.tag).cmp(&version_key(&a.tag)).then_with(|| b.tag.cmp(&a.tag)));
    out
}

#[derive(Serialize, Clone)]
struct Progress {
    tag: String,
    stage: &'static str,
    done: u64,
    total: u64,
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[tauri::command]
async fn install_release(app: AppHandle, tag: String) -> Result<State, String> {
    if !valid_tag(&tag) { return Err("Invalid release tag".into()); }
    refuse_while_game_runs().await?;
    let Some((zip, sha)) = local_release_zip(&tag)? else { return Err("No verified ReZ package available yet".into()); };
    install_local_release(app, tag, zip, sha).await
}

/// A verified local install: the catalogue's own directory, a ZIP named
/// `<tag>.zip` and a `<tag>.zip.sha256` sidecar (first word: its SHA-256).
fn local_release_zip(tag: &str) -> Result<Option<(PathBuf, String)>, String> {
    let Some(dir) = local_release_dir() else { return Ok(None) };
    local_release_in(&dir, tag)
}

fn local_release_in(dir: &Path, tag: &str) -> Result<Option<(PathBuf, String)>, String> {
    let zip = dir.join(format!("{tag}.zip"));
    if !zip.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(dir.join(format!("{tag}.zip.sha256"))).map_err(|_| "the local test zip has no .sha256 file")?;
    let sha = text.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the local test zip's .sha256 file holds no SHA-256".into());
    }
    Ok(Some((zip, sha)))
}

/// A local test zip, copied and checked like a download, then installed the same way.
async fn install_local_release(app: AppHandle, tag: String, zip: PathBuf, expected: String) -> Result<State, String> {
    let root = versions_dir()?;
    tokio::fs::create_dir_all(&root).await.map_err(|e| e.to_string())?;
    let zip_path = root.join(format!("{tag}.zip.part"));
    let staging = root.join(format!("{tag}.staging"));
    let _leftovers = PartialInstall { zip: zip_path.clone(), staging: staging.clone() };
    tokio::fs::copy(&zip, &zip_path).await.map_err(|e| e.to_string())?;
    let total = std::fs::metadata(&zip_path).map_or(0, |m| m.len());
    let _ = app.emit("install-progress", Progress { tag: tag.clone(), stage: "download", done: total, total });
    if sha256_file(&zip_path)? != expected {
        let _ = std::fs::remove_file(&zip_path);
        return Err("the local test zip does not match its SHA-256: nothing was installed".into());
    }
    finish_install(app, tag, root, zip_path, staging).await
}

/// After a checked ZIP: extraction, the program against its manifest, the swap, the runtime, the F2
/// menu and the background preparation (the same for a download and a local test zip).
async fn finish_install(app: AppHandle, tag: String, root: PathBuf, zip_path: PathBuf, staging: PathBuf) -> Result<State, String> {
    let emit = |p: Progress| drop(app.emit("install-progress", p));
    let final_dir = install_checked_zip(&tag, &root, zip_path, staging, &emit).await?;
    // V2.2 on: the F2 menu (ReZ Menu: the zip the version brought, else its GTAHub release, SHA-256
    // checked) installed and chosen the first time, and updated when older than V2.2 needs (0.3.1).
    if providers::is_v22_or_later(&tag) && (menus::never_installed() || menus::rez_too_old_for(&tag)) {
        let kept = menus::choice_before_update();
        match menus::install(&client()?, "bogdy", std::slice::from_ref(&final_dir)).await {
            Ok(_) => {
                if let Some(choice) = kept {
                    let _ = menus::choose(&choice, std::slice::from_ref(&final_dir));
                }
            }
            // The game is installed; the Mods page offers the menu again.
            Err(e) => eprintln!("mod menu: {e}"),
        }
    }
    emit(Progress { tag: tag.clone(), stage: "done", done: 1, total: 1 });
    if !providers::is_v22_or_later(&tag) {
        start_background_prepare(app.clone(), tag.clone());
    }
    Ok(get_state())
}

/// A checked ZIP into `<root>\<tag>`: extraction, the program against its build manifest, the swap and
/// the runtime the version needs for the chosen card. The installed folder.
async fn install_checked_zip(tag: &str, root: &Path, zip_path: PathBuf, staging: PathBuf, emit: &(dyn Fn(Progress) + Send + Sync)) -> Result<PathBuf, String> {
    let tag = tag.to_string();
    let _leftovers = PartialInstall { zip: zip_path.clone(), staging: staging.clone() };
    emit(Progress { tag: tag.clone(), stage: "extract", done: 0, total: 1 });
    let final_dir = root.join(&tag);
    let zp = zip_path.clone();
    let st = staging.clone();
    tauri::async_runtime::spawn_blocking(move || extract(&zp, &st))
        .await
        .map_err(|e| e.to_string())??;
    // Keep a verified repair source outside the version, even when offline.
    if tag == ENGINE && providers::file_ok(&zip_path, ZIP_SHA) {
        let _ = std::fs::rename(&zip_path, root.join(format!("{ZIP_SHA}.zip")));
    }
    // The executable must be the one its build manifest names.
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(staging.join("build-info.json")).map_err(|_| "the release has no build manifest")?,
    )
    .map_err(|e| e.to_string())?;
    let want = manifest.get("sha256").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
    let got = sha256_file(&staging.join("rez-engine.exe"))?;
    if want.len() != 64 || got != want {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("the executable does not match its build manifest: nothing was installed".into());
    }
    // Asked again: the game may have been started during the download.
    refuse_while_game_runs().await?;
    if final_dir.exists() {
        std::fs::remove_dir_all(&final_dir).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&staging, &final_dir).map_err(|e| e.to_string())?;
    // V2.0's ZIP lacks AMD's FSR and Microsoft's D3D12Core: fetched now from their makers. A failure
    // here is not the install's: PLAY tries again and only then says what is missing.
    ensure_pwsh().await?;
    if providers::runtime_repair_needed(&tag, &final_dir, repair_vendor()) {
        emit(Progress { tag: tag.clone(), stage: "extract", done: 0, total: 1 });
        let result = providers::install_runtime(&client()?, &tag, &final_dir, repair_vendor()).await;
        if providers::is_v22_or_later(&tag) {
            result?;
        }
    }
    Ok(final_dir)
}

/// The leftovers of an install that did not finish, removed when the install returns.
struct PartialInstall {
    zip: PathBuf,
    staging: PathBuf,
}

impl Drop for PartialInstall {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.zip);
        let _ = std::fs::remove_dir_all(&self.staging);
    }
}

/// Installing or removing a version deletes its folder: with `rez-engine.exe` running (the game or
/// a preparation) Windows locks it and the delete stops halfway, leaving a broken version. The same
/// check as [`cleanup_delete`]'s.
fn game_blocks_versions() -> Result<(), String> {
    if prepare::running() || prepare::game_running() {
        return Err("close the game (or wait for the preparation) before installing or removing a version".into());
    }
    Ok(())
}

async fn refuse_while_game_runs() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(game_blocks_versions).await.map_err(|e| e.to_string())?
}

/// A preparation the launcher started on its own after a download (see [`start_background_prepare`]).
static BACKGROUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What a background preparation is for: a version that makes its own pipelines, with a list
/// from earlier starts (the previous version's) not yet made for this program in its start mode.
fn background_job(tag: &str) -> Option<(PathBuf, String)> {
    let (dir, script) = start_script(tag).ok()?;
    if !self_contained(tag, &dir, &script) {
        return None;
    }
    let config = read_config();
    let mode = start_mode(&config, &script);
    engine_prepare_needed(&config, &dir, &mode).then_some((dir, mode))
}

/// Right after a new version is downloaded: its pipelines made in the background from the list
/// earlier versions left ("bg-prepare-progress" events). Cancelled by Play ([`stop_background`]).
fn start_background_prepare(app: AppHandle, tag: String) {
    if prepare::running() || prepare::game_running() {
        return;
    }
    std::thread::spawn(move || {
        let Some((dir, mode)) = background_job(&tag) else { return };
        let Ok(logs) = runtime_logs_dir() else { return };
        if BACKGROUND.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let emit = |p| drop(app.emit("bg-prepare-progress", p));
        let (env, mark) = prepare_identity(&read_config(), &dir, &mode);
        let result = engineprep::run(&tag, &dir, &mode, &logs, &env, &emit);
        if result.is_ok() {
            if let (Ok(cache), Some(sha)) = (engine_cache_dir(), engineprep::sha256_of(&dir.join("rez-engine.exe"))) {
                let _ = engineprep::mark(&cache, &sha, &mark, now_secs());
            }
        }
        BACKGROUND.store(false, std::sync::atomic::Ordering::SeqCst);
        let _ = app.emit("bg-prepare-end", result.err().map(|f| f.why));
    });
}

/// Stops a background preparation and waits (up to 15 s) for it to leave, so a start is never held.
fn stop_background() {
    if !BACKGROUND.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    prepare::cancel();
    for _ in 0..60 {
        if !BACKGROUND.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

#[tauri::command]
async fn stop_background_prepare() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(stop_background).await.map_err(|e| e.to_string())
}

/// Extracts every entry under `to`; a name that would leave the folder is refused.
fn extract(zip_path: &Path, to: &Path) -> Result<(), String> {
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    // A V2.2 package has ~420 entries; 4096 keeps headroom and still refuses a zip bomb of names.
    if archive.len() > 4096 {
        return Err("unexpected archive".into());
    }
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            return Err("unsafe path in the archive".into());
        };
        let out = to.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut w).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn uninstall_release(tag: String) -> Result<State, String> {
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    game_blocks_versions()?;
    let dir = versions_dir()?.join(&tag);
    if dir.is_dir() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(get_state())
}

/// A start right after the launcher's own preparation does not prepare again
/// (a ray tracing start's second preparation comes at the next start, after a run recorded its pipelines).
fn prepared_by_launcher((mut args, rt_prepare): (Vec<String>, bool), prepared: bool) -> (Vec<String>, bool) {
    if !prepared {
        return (args, rt_prepare);
    }
    if !args.iter().any(|a| a == "-SkipPreparation") {
        args.insert(0, "-SkipPreparation".to_string());
    }
    (args, false)
}

/// The mode a start runs in, as the preparation markers and the history name it:
/// the comparison set it starts with, or "normal".
fn start_mode(config: &Config, script_text: &str) -> String {
    let sets = experiments_of(script_text);
    if config.ray_tracing && sets.iter().any(|s| s == RT_SET) {
        RT_SET.to_string()
    } else if !config.experiment.is_empty() && sets.contains(&config.experiment) {
        config.experiment.clone()
    } else {
        "normal".to_string()
    }
}

fn runtime_logs_dir() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("ReZ").join("amd-preload-v1").join("logs"))
}

fn history_file() -> Result<PathBuf, String> {
    Ok(launcher_dir()?.join("history.json"))
}

fn read_history() -> Vec<perf::Session> {
    history_file().ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The newest runtime log written since `since` (its tracing file or the stdout file next to it,
/// whichever holds more frame-time windows), summarized.
fn newest_summary(since: std::time::SystemTime) -> Option<perf::Summary> {
    Some(summary_of_log(&newest_log_since(&runtime_logs_dir().ok()?, since)?))
}

/// The newest runtime log of `logs` written since `since`.
fn newest_log_since(logs: &Path, since: std::time::SystemTime) -> Option<PathBuf> {
    std::fs::read_dir(logs)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with("-runtime.log"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(m, _)| *m >= since)
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

/// A start that ended with an error before it played: what the page shows (the console the
/// start had closes with it, and its words with it).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct StartFailure {
    tag: String,
    code: Option<i32>,
    /// "dll", "olddll", "cpu", "crash", "memory", "internal", "error" or "other" (the page words it).
    why: &'static str,
    /// The end of what the start wrote: its script's errors, the log, the console's copy.
    parts: Vec<TailPart>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TailPart {
    /// "script", "log" or "console".
    source: &'static str,
    lines: Vec<String>,
}

/// A start that ran for less than this and ended with an error code is shown as failed even
/// if it drew a few frames.
const EARLY_EXIT: std::time::Duration = std::time::Duration::from_secs(60);
/// Lines of each file shown, and how much of its end is read.
const TAIL_LINES: usize = 30;
const TAIL_BYTES: u64 = 64 << 10;

/// Whether a start that ended with `code` after `elapsed` failed before the game was played.
fn failed_early(code: Option<i32>, elapsed: std::time::Duration, played: bool) -> bool {
    code != Some(0) && (!played || elapsed < EARLY_EXIT)
}

/// What an exit code says, as a word the page translates.
fn exit_why(code: Option<i32>) -> &'static str {
    match code.map(|c| c as u32) {
        Some(0xC000_0135) => "dll",
        Some(0xC000_0139) => "olddll",
        Some(0xC000_001D) => "cpu",
        Some(0xC000_0005) => "crash",
        Some(0xC000_0017 | 0xC000_012D) => "memory",
        Some(0xC000_0409) => "internal",
        Some(1 | 101) => "error",
        _ => "other",
    }
}

/// The last `n` lines of `text` that say something, without the console's colour codes, each
/// at most 400 characters.
fn tail_lines(text: &str, n: usize) -> Vec<String> {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for x in chars.by_ref() {
                    if x.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' || (c.is_control() && c != '\n' && c != '\t') {
            continue;
        }
        plain.push(c);
    }
    let lines: Vec<String> = plain.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).map(|l| l.chars().take(400).collect()).collect();
    let skip = lines.len().saturating_sub(n);
    lines.into_iter().skip(skip).collect()
}

/// The end of a file (at most [`TAIL_BYTES`]), as lines.
fn file_tail(path: &Path) -> Vec<String> {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return Vec::new() };
    let len = f.metadata().map_or(0, |m| m.len());
    let from = len.saturating_sub(TAIL_BYTES);
    if f.seek(SeekFrom::Start(from)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if f.take(TAIL_BYTES).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    // A cut line at the start is dropped.
    let text = if from > 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { &text };
    tail_lines(text, TAIL_LINES)
}

/// What a failed start left: its script's error file and the newest runtime log since `since`
/// with its console copy, the files that hold anything.
fn failure_parts(script_err: Option<&Path>, logs: &Path, since: std::time::SystemTime) -> Vec<TailPart> {
    let mut parts = Vec::new();
    if let Some(p) = script_err {
        parts.push(TailPart { source: "script", lines: file_tail(p) });
    }
    if let Some(log) = newest_log_since(logs, since) {
        let mut console = log.clone().into_os_string();
        console.push(".stdout.log");
        parts.push(TailPart { source: "log", lines: file_tail(&log) });
        parts.push(TailPart { source: "console", lines: file_tail(Path::new(&console)) });
    }
    parts.retain(|p| !p.lines.is_empty());
    parts
}

/// A runtime log summarized, streamed: its tracing file or the console's copy next to it
/// (`<log>.stdout.log`), whichever holds more frame-time windows.
fn summary_of_log(log: &Path) -> perf::Summary {
    let mut stdout = log.to_path_buf().into_os_string();
    stdout.push(".stdout.log");
    [log.to_path_buf(), PathBuf::from(stdout)].iter().filter_map(|p| perf::summarize_file(p).ok()).max_by_key(|s| s.windows).unwrap_or_default()
}

/// One run of the game, as its runtime log tells it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RunInfo {
    /// When the log was last written (seconds since 1970): the end of the run.
    when: u64,
    bytes: u64,
    /// The picture and the comparison set it started with (the start's own note beside the log); empty: not known.
    picture: String,
    mode: String,
    summary: perf::Summary,
}

/// The newest run and the one to compare it with.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct LastRun {
    last: Option<RunInfo>,
    /// The newest earlier run that was played at all (starts that never drew the game are passed over).
    previous: Option<RunInfo>,
    delta: Option<perf::Delta>,
    /// Both ran with the same picture and set: only then is the comparison a fair one.
    same_settings: bool,
}

/// Earlier logs looked at to find a played run to compare with.
const PREVIOUS_TRIED: usize = 8;

/// A word of the start's note, kept only if it is a plain one.
fn plain_word(v: Option<&serde_json::Value>) -> String {
    v.and_then(|v| v.as_str()).filter(|s| s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))).unwrap_or_default().to_string()
}

fn run_info(log: &Path) -> Option<RunInfo> {
    let meta = std::fs::metadata(log).ok()?;
    let mut note = log.to_path_buf().into_os_string();
    note.push(".launch.json");
    let note = PathBuf::from(note);
    // The start's own note (`PLAY_AMD.ps1` writes it): a small file, or it is not read.
    let launch: serde_json::Value = std::fs::metadata(&note)
        .ok()
        .filter(|m| m.len() <= 256 << 10)
        .and_then(|_| std::fs::read(&note).ok())
        .and_then(|b| serde_json::from_slice(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).ok())
        .unwrap_or_default();
    let set = plain_word(launch.get("Experiment"));
    Some(RunInfo {
        when: meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()),
        bytes: meta.len(),
        picture: plain_word(launch.get("Picture")),
        mode: if set.is_empty() || set == "none" { "normal".into() } else { set },
        summary: summary_of_log(log),
    })
}

/// Reads the newest runtime log of `logs` and the played one before it. Blocking (the logs
/// are streamed, tens of megabytes each): call it off the UI thread.
fn last_runs(logs: &Path) -> LastRun {
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(logs)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with("-runtime.log"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    let mut paths = all.into_iter().map(|(_, p)| p);
    let Some(last) = paths.next().and_then(|p| run_info(&p)) else { return LastRun::default() };
    let previous = paths.take(PREVIOUS_TRIED).filter_map(|p| run_info(&p)).find(|r| r.summary.windows > 0);
    let delta = previous.as_ref().filter(|_| last.summary.windows > 0).map(|p| perf::delta(&last.summary, &p.summary));
    let same_settings = previous.as_ref().is_some_and(|p| p.picture == last.picture && p.mode == last.mode);
    LastRun { last: Some(last), previous, delta, same_settings }
}

/// The last run's FPS screen: session length, real FPS, its breakdown, errors, and the run before.
#[tauri::command]
async fn last_run() -> Result<LastRun, String> {
    let logs = runtime_logs_dir()?;
    tauri::async_runtime::spawn_blocking(move || last_runs(&logs)).await.map_err(|e| e.to_string())
}

/// Summarizes the start that just ended and keeps it in the history (when it played at all).
fn finish_session(tag: &str, mode: &str, picture: &str, started: std::time::SystemTime) -> perf::Session {
    // The log's modification time can be a little before the process's own start time is noted.
    let since = started.checked_sub(std::time::Duration::from_secs(5)).unwrap_or(started);
    let session = perf::Session { tag: tag.into(), mode: mode.into(), picture: picture.into(), when: now_secs(), summary: newest_summary(since).unwrap_or_default() };
    if session.summary.windows > 0 {
        let mut h = read_history();
        h.push(session.clone());
        let skip = h.len().saturating_sub(perf::HISTORY_MAX);
        let h: Vec<_> = h.into_iter().skip(skip).collect();
        if let Ok(p) = history_file() {
            let _ = serde_json::to_string_pretty(&h).map(|t| write_atomic(&p, t.as_bytes()));
        }
    }
    session
}

#[tauri::command]
fn history() -> Vec<perf::Session> {
    read_history()
}

#[tauri::command]
fn compare_versions() -> Vec<perf::CompareRow> {
    perf::compare(&read_history())
}

#[derive(Serialize)]
pub struct Analysis {
    pc: advice::PcInfo,
    recommendation: advice::Recommendation,
    checks: Vec<advice::Check>,
}

fn pc_file() -> Result<PathBuf, String> {
    Ok(launcher_dir()?.join("pc.json"))
}

/// Reads the PC (DXGI, D3D12, registry...), recommends and checks. Local only.
#[tauri::command]
async fn analyse_pc() -> Result<Analysis, String> {
    let pc = tauri::async_runtime::spawn_blocking(pcinfo::read).await.map_err(|e| e.to_string())?;
    let c = read_config();
    // A version that carries its own tables (or none installed yet) has nothing to check here.
    let tables_ok = (shown_self_contained(&c) == Some(false)).then(|| tables_path(&c).is_some_and(|p| tables_file_valid(&p)));
    if let Ok(p) = pc_file() {
        let _ = serde_json::to_string_pretty(&pc).map(|t| write_atomic(&p, t.as_bytes()));
    }
    Ok(Analysis { recommendation: advice::recommend(&pc), checks: advice::system_check(&pc, tables_ok), pc })
}

/// Applies the recommended preset for this PC: only F1 menu keys, only those the chosen
/// version takes ([`advice::preset_for`]), and the texture room. Ray tracing stays as it is.
#[tauri::command]
async fn apply_recommendation() -> Result<State, String> {
    // V1.7/V1.8 read neither the F1 keys from the settings file nor the texture room: the preset
    // would change nothing, so say so instead of reporting it as applied.
    if shown_facts(&read_config()).is_some_and(|f| f.settings_in_game) {
        return Err(IN_F1_ONLY.into());
    }
    let pc = tauri::async_runtime::spawn_blocking(pcinfo::read).await.map_err(|e| e.to_string())?;
    let rec = advice::recommend(&pc);
    write_settings(&advice::preset_for(&rec, &shown_table()))?;
    let mut c = read_config();
    c.texture_room = rec.texture_room.clamp(50, 97);
    write_config(&c)?;
    Ok(get_state())
}

/// Low / Medium / High as they would be on this PC and card, with the recommended one marked.
#[tauri::command]
async fn preset_levels() -> Result<Vec<levels::Level>, String> {
    let pc = tauri::async_runtime::spawn_blocking(pcinfo::read).await.map_err(|e| e.to_string())?;
    let card = f10_card(&read_config());
    Ok(levels::LEVELS.iter().filter_map(|l| levels::level(l, &pc, card)).collect())
}

/// Puts the level the player pressed on the Play page's choices ([`levels`]); nothing else.
#[tauri::command]
async fn apply_level(level: String) -> Result<State, String> {
    if !shown_facts(&read_config()).is_some_and(|f| f.f10) {
        return Err("the chosen version does not take these levels".into());
    }
    let pc = tauri::async_runtime::spawn_blocking(pcinfo::read).await.map_err(|e| e.to_string())?;
    let mut c = read_config();
    let level = levels::level(&level, &pc, f10_card(&c)).ok_or("unknown level")?;
    put_level(&mut c, &level);
    write_config(&c)?;
    Ok(get_state())
}

fn put_level(c: &mut Config, level: &levels::Level) {
    c.own_picture = level.picture.into();
    c.quality = String::new();
    c.ray_tracing = level.ray_tracing;
    c.rt_chosen = true;
    c.f10 = levels::choices(&c.f10, level);
}

/// The checks shown before PLAY for the chosen version (`tag` may be empty): see [`preplay`].
#[tauri::command]
async fn preplay_checks(tag: String) -> Result<Vec<preplay::Check>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let c = read_config();
        let private = local_app_data().ok().map(|l| l.join("ReZ"));
        // The caches' own folder when it exists, else the drive it will be made on.
        let cache_drive = private.as_ref().map(|p| p.join("amd-preload-v1")).filter(|p| p.is_dir()).or_else(|| local_app_data().ok());
        let memory = pcinfo::memory_now();
        let found = start_script(&tag).ok();
        let own = found.as_ref().is_some_and(|(dir, script)| self_contained(&tag, dir, script));
        let prepare_first = own && found.as_ref().is_some_and(|(dir, script)| engine_prepare_needed(&c, dir, &start_mode(&c, script)));
        let prepared = match &found {
            // Made in the game at the first start, and kept: the pipelines' file says whether that start has been.
            // A new program with pipelines listed by earlier starts waits for its own preparation.
            Some(_) if own => Some(engine_cache_dir().is_ok_and(|d| cachestate::read_engine(&d).library_bytes > 0) && !prepare_first),
            Some((dir, script)) => Some(prepare::is_prepared(dir, &start_mode(&c, script))),
            None => None,
        };
        let system32 = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32"));
        let missing_dlls = found.as_ref().filter(|_| own).map(|(dir, _)| preplay::missing_dlls(dir, system32.as_deref()));
        preplay::checks(&preplay::Facts {
            pipelines_in_game: own,
            missing_dlls,
            prepare_first,
            game_running: prepare::game_running(),
            game_folder_ok: game_ok(&c.game_dir),
            game_files: game_ok(&c.game_dir).then(|| preplay::GameFiles::read(Path::new(&c.game_dir))),
            free_disk_gb: cache_drive.and_then(|p| pcinfo::free_gb(&p)),
            free_ram_mb: memory.map(|m| m.0),
            commit_free_mb: memory.map(|m| m.1),
            prepared,
            driver: pcinfo::driver_present(),
            gpu: pcinfo::gpu_support().and_then(|g| preplay::gpu_supported(&g.name, g.vendor, g.mesh_shaders)),
        })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Values that would identify the player, hidden from any report.
fn private_values() -> Vec<String> {
    let mut out: Vec<String> = ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "USERNAME", "COMPUTERNAME", "USERDOMAIN", "LOGONSERVER", "ONEDRIVE"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .collect();
    let c = read_config();
    out.extend([c.game_dir, c.tables_path].into_iter().filter(|s| !s.is_empty()));
    out
}

fn build_report() -> String {
    let c = read_config();
    let history = read_history();
    let pc: Option<advice::PcInfo> = pc_file().ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok());
    let settings = read_settings();
    let tag = history.last().map_or(c.selected.as_str(), |s| s.tag.as_str());
    let built = versions_dir().ok().filter(|_| valid_tag(tag)).and_then(|d| built_for(&d.join(tag)));
    perf::report(
        &perf::ReportInput {
            launcher: LAUNCHER_VERSION,
            selected: &c.selected,
            build: built.as_deref().unwrap_or("-"),
            session: history.last(),
            pc: pc.as_ref(),
            settings: &settings,
            texture_room: c.texture_room,
        },
        &private_values(),
    )
}

/// The sanitized performance report (shown and copied by the page; never sent).
#[tauri::command]
fn perf_report() -> String {
    build_report()
}

/// "Create report": one ZIP on this PC with the logs, the last exits, the launcher's and the
/// game menu's settings and the PC's facts, every text redacted ([`redact`]). Nothing is sent
/// anywhere. Its path.
#[tauri::command]
async fn create_report(app: AppHandle) -> Result<String, String> {
    let path = tauri::async_runtime::spawn_blocking(|| {
        let folder = storage::default_backups().and_then(|d| d.parent().map(|p| p.join("BY REZ Reports"))).ok_or("no Documents folder")?;
        let private = private_dir()?;
        let pc = pcinfo::read();
        if let Ok(p) = pc_file() {
            let _ = serde_json::to_string_pretty(&pc).map(|t| write_atomic(&p, t.as_bytes()));
        }
        let parts = report::Parts {
            summary: build_report(),
            pc: serde_json::to_string_pretty(&pc).unwrap_or_default(),
            config: config_for_report(&read_config()),
            logs_dir: runtime_logs_dir()?,
            files: vec![
                ("start-errors.txt".into(), script_err_file()?),
                ("settings/amd-settings.txt".into(), settings_file()?),
                ("settings/settings.ini".into(), storage::title_dir(&private).join("settings.ini")),
            ],
        };
        report::write(&folder, &parts, &private_values(), now_secs())
    })
    .await
    .map_err(|e| e.to_string())??;
    use tauri_plugin_opener::OpenerExt;
    let _ = app.opener().reveal_item_in_dir(&path);
    Ok(path.display().to_string())
}

/// The launcher's config as a report holds it: no folders, no profile names.
fn config_for_report(c: &Config) -> String {
    let Ok(mut v) = serde_json::to_value(c) else { return String::new() };
    if let Some(o) = v.as_object_mut() {
        for key in ["game_dir", "tables_path"] {
            let set = o.get(key).and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty());
            o.insert(key.into(), if set { "<set>".into() } else { "".into() });
        }
        o.insert("profiles".into(), c.profiles.len().into());
    }
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// The repository's new-issue page with the performance template and the report prefilled;
/// the player reads it and submits it, or not.
fn issue_url(report: &str) -> Result<String, String> {
    let title = report.lines().nth(1).map(|l| l.trim_start_matches("- ").to_string()).unwrap_or_default();
    let url = reqwest::Url::parse_with_params(
        &format!("{GTAHUB}/issues/new"),
        &[("title", format!("[perf] {title}").as_str()), ("body", report)],
    )
    .map_err(|e| e.to_string())?;
    if url.as_str().len() > 8000 {
        return Err("the report is too long for a link".into());
    }
    Ok(url.into())
}

#[tauri::command]
fn open_issue(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = issue_url(&build_report())?;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct PrepareStatus {
    mode: String,
    prepared: bool,
}

/// Read the capability declarations the installed script actually imports.
/// Keep PLAY first so argument detection uses its parameter block.
fn start_source(dir: &Path) -> std::io::Result<String> {
    let scripts = dir.join("scripts");
    let mut text = std::fs::read_to_string(scripts.join("PLAY_AMD.ps1"))?;
    if text.contains("ENV_AMD.ps1") {
        if let Ok(shared) = std::fs::read_to_string(scripts.join("ENV_AMD.ps1")) {
            text.push('\n');
            text.push_str(&shared);
        }
    }
    Ok(text)
}

fn start_script(tag: &str) -> Result<(PathBuf, String), String> {
    if !valid_tag(tag) {
        return Err("invalid version".into());
    }
    let dir = versions_dir()?.join(tag);
    let text = start_source(&dir).map_err(|_| "this version is not installed")?;
    Ok((dir, text))
}

/// Whether the version was prepared by the launcher for the mode it would start in now.
#[tauri::command(async)]
fn prepare_status(tag: String) -> Result<PrepareStatus, String> {
    let (dir, script) = start_script(&tag)?;
    let mode = start_mode(&read_config(), &script);
    // A version that makes its pipelines in the game is prepared by its own script, when it has one
    // and the game has listed pipelines already; else it starts directly.
    let prepared = if self_contained(&tag, &dir, &script) { !engine_prepare_needed(&read_config(), &dir, &mode) } else { prepare::is_prepared(&dir, &mode) };
    Ok(PrepareStatus { prepared, mode })
}

/// What is kept of the shaders and pipelines, for the Play page.
#[derive(Serialize)]
pub struct CacheReport {
    #[serde(flatten)]
    state: cachestate::CacheState,
    /// Whether the launcher prepared the chosen version for the mode it would start in, and when.
    prepared: bool,
    prepared_when: u64,
    mode: String,
    /// The version makes its pipelines in the game at its first start (beta.23 on): the
    /// state is that cache's.
    in_game: bool,
}

/// Reads the cache's state (nothing is written): the newest finished preparation's own
/// numbers, the pipeline library's file and the launcher's marker for `tag` (may be empty).
#[tauri::command]
async fn cache_state(tag: String) -> Result<CacheReport, String> {
    if let Ok((dir, script)) = start_script(&tag) {
        if self_contained(&tag, &dir, &script) {
            let cache = engine_cache_dir()?;
            let config = read_config();
            let mode = start_mode(&config, &script);
            let (state, waiting) = {
                let mode = mode.clone();
                tauri::async_runtime::spawn_blocking(move || (cachestate::read_engine(&cache), engine_prepare_needed(&config, &dir, &mode)))
                    .await
                    .map_err(|e| e.to_string())?
            };
            let made = state.library_bytes > 0 && !waiting;
            return Ok(CacheReport { prepared: made, prepared_when: state.library_when, mode, in_game: true, state });
        }
    }
    let home = local_app_data()?.join("ReZ").join("amd-preload-v1");
    let state = tauri::async_runtime::spawn_blocking(move || cachestate::read(&home)).await.map_err(|e| e.to_string())?;
    let (mode, when) = match start_script(&tag) {
        Ok((dir, script)) => {
            let mode = start_mode(&read_config(), &script);
            let when = prepare::prepared_when(&dir, &mode);
            (mode, when)
        }
        Err(_) => (String::new(), None),
    };
    Ok(CacheReport { state, prepared: when.is_some(), prepared_when: when.unwrap_or(0), mode, in_game: false })
}

/// Prepares the version for the mode it would start in now ("prepare-progress" events).
#[tauri::command]
async fn prepare_version(app: AppHandle, tag: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(stop_background).await.map_err(|e| e.to_string())?;
    repair_runtime(tag.clone()).await?;
    let (dir, script) = start_script(&tag)?;
    if self_contained(&tag, &dir, &script) {
        // The package's own preparation (engineprep): "prepare-failed" with the end of its logs when it fails.
        let mode = start_mode(&read_config(), &script);
        let logs = runtime_logs_dir()?;
        return tauri::async_runtime::spawn_blocking(move || {
            let emit = |p| drop(app.emit("prepare-progress", p));
            let (env, mark) = prepare_identity(&read_config(), &dir, &mode);
            match engineprep::run(&tag, &dir, &mode, &logs, &env, &emit) {
                Ok(()) => {
                    // Marked where the script left the cache (it renames the engine's earlier one).
                    let cache = engine_cache_dir()?;
                    let sha = engineprep::sha256_of(&dir.join("rez-engine.exe")).ok_or("this version is not installed")?;
                    engineprep::mark(&cache, &sha, &mark, now_secs())
                }
                Err(f) if f.why == prepare::CANCELLED => Err(f.why),
                Err(f) => {
                    let why = f.why.clone();
                    let _ = app.emit("prepare-failed", f);
                    Err(why)
                }
            }
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    let c = read_config();
    if !game_ok(&c.game_dir) {
        return Err("choose the folder that holds game_scarlett_master.exe first".into());
    }
    let mode = start_mode(&c, &script);
    let switches = prepare::run_switches(&script, &mode).ok_or("this version's script does not name that set")?;
    let game = PathBuf::from(c.game_dir);
    tauri::async_runtime::spawn_blocking(move || prepare::run(&tag, &dir, &game, &mode, &switches, &|p| drop(app.emit("prepare-progress", p))))
        .await
        .map_err(|e| e.to_string())?
}

/// Stops the running preparation (what it finished is kept).
#[tauri::command]
fn cancel_prepare() {
    prepare::cancel();
}

fn save_places() -> Result<saves::Places, String> {
    Ok(saves::places(&local_app_data()?.join("ReZ")))
}

#[tauri::command]
fn list_saves() -> Result<saves::Saves, String> {
    Ok(saves::list(&save_places()?))
}

/// One change of the saved games (`saves`): never while the game runs. The page asks the player first.
#[tauri::command]
async fn change_saves(action: String, id: String) -> Result<saves::Saves, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if prepare::game_running() {
            return Err("close the game before changing the saved games".to_string());
        }
        let p = save_places()?;
        match action.as_str() {
            "keep" => drop(saves::keep(&p, &id, false)?.ok_or("there are no saved games yet")?),
            "restore" => saves::restore(&p, &id)?,
            "start-over" => saves::start_over(&p)?,
            "delete-slot" => saves::delete_slot(&p, &id)?,
            "delete-copy" => saves::delete_copy(&p, &id)?,
            _ => return Err("unknown action".into()),
        }
        Ok(saves::list(&p))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Brings saved games from a folder or a `.zip` the player chose into the copies (`saves::import`):
/// the game's own saves are not touched. The list and the new copy's id.
#[tauri::command]
async fn import_saves(path: String) -> Result<(saves::Saves, String), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = save_places()?;
        let id = saves::import(&p, std::path::Path::new(&path))?;
        Ok((saves::list(&p), id))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Something the launcher itself put on the disk that can go.
#[derive(Serialize, Debug, PartialEq)]
pub struct CleanItem {
    id: String,
    /// "version", "partial", "logs", "marks".
    kind: &'static str,
    label: String,
    bytes: u64,
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .filter_map(|e| Some((e.file_type().ok()?, e)))
        .map(|(t, e)| if t.is_dir() && !t.is_symlink() { dir_size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) })
        .sum()
}

pub const OLD_LOG_DAYS: u64 = 30;

/// Runtime and preparation logs older than 30 days (files only, never folders or caches).
fn old_logs(logs: &Path, now: std::time::SystemTime) -> Vec<(PathBuf, u64)> {
    let limit = std::time::Duration::from_secs(OLD_LOG_DAYS * 86_400);
    std::fs::read_dir(logs)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.ends_with(".log") || n.ends_with(".json") || n.ends_with(".txt")
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let age = now.duration_since(m.modified().ok()?).ok()?;
            (age > limit).then(|| (e.path(), m.len()))
        })
        .collect()
}

/// Downloads that never finished: `<tag>.zip.part` and `<tag>.staging`.
fn partial_name(name: &str) -> bool {
    name.strip_suffix(".zip.part").or_else(|| name.strip_suffix(".staging")).is_some_and(valid_tag)
}

fn clean_items(selected: &str) -> Vec<CleanItem> {
    let mut out = Vec::new();
    if let Ok(root) = versions_dir() {
        for e in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if valid_tag(&name) && name != selected && e.path().is_dir() {
                out.push(CleanItem { id: format!("version:{name}"), kind: "version", bytes: dir_size(&e.path()), label: name });
            } else if partial_name(&name) {
                let bytes = if e.path().is_dir() { dir_size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) };
                out.push(CleanItem { id: format!("partial:{name}"), kind: "partial", bytes, label: name });
            }
        }
    }
    if let Ok(logs) = runtime_logs_dir() {
        let old = old_logs(&logs, std::time::SystemTime::now());
        if !old.is_empty() {
            out.push(CleanItem { id: "logs:old".into(), kind: "logs", label: old.len().to_string(), bytes: old.iter().map(|(_, b)| b).sum() });
        }
    }
    // The launcher's "prepared" marks of programs that are gone (a few bytes: listed to keep the file true).
    let marks = versions_dir().map_or(0, |v| prepare::orphan_marks(&v));
    if marks > 0 {
        out.push(CleanItem { id: "marks:orphan".into(), kind: "marks", label: marks.to_string(), bytes: 0 });
    }
    out.sort_by(|a, b| a.kind.cmp(b.kind).then_with(|| version_key(&a.label).cmp(&version_key(&b.label))));
    out
}

/// The size of the port's folders, caches included (shown, never deleted: [`cachesize`]).
#[tauri::command]
async fn cache_sizes() -> Result<Vec<cachesize::Part>, String> {
    let private = local_app_data()?.join("ReZ");
    tauri::async_runtime::spawn_blocking(move || cachesize::parts(&private)).await.map_err(|e| e.to_string())
}

/// What the launcher could free: versions not selected, unfinished downloads, logs older than 30 days.
/// Shader caches are never listed.
#[tauri::command]
fn cleanup_scan() -> Vec<CleanItem> {
    clean_items(&read_config().selected)
}

/// Deletes the chosen items (each checked again); the bytes freed.
#[tauri::command]
fn cleanup_delete(ids: Vec<String>) -> Result<u64, String> {
    // Never while the game or a preparation runs (both are `rez-engine.exe`; ours is also flagged).
    if prepare::running() || prepare::game_running() {
        return Err("close the game first".into());
    }
    let private = local_app_data()?.join("ReZ");
    let selected = read_config().selected;
    let allowed = clean_items(&selected);
    let mut freed = 0;
    for id in ids.iter().take(200) {
        let Some(item) = allowed.iter().find(|i| &i.id == id) else { continue };
        match item.kind {
            "version" | "partial" => {
                let p = versions_dir()?.join(&item.label);
                if !cachesize::may_delete(&p, &private) {
                    continue;
                }
                let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                r.map_err(|e| e.to_string())?;
            }
            "logs" => {
                for (p, _) in old_logs(&runtime_logs_dir()?, std::time::SystemTime::now()) {
                    if cachesize::may_delete(&p, &private) {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
            "marks" => drop(prepare::forget_orphan_marks(&versions_dir()?)?),
            _ => continue,
        }
        freed += item.bytes;
    }
    Ok(freed)
}

/// A start of a version, ready to spawn: what `play` and `--play` share.
struct StartPlan {
    cmd: std::process::Command,
    tag: String,
    rt_prepare: bool,
    marker_counts: bool,
    session_mode: String,
    picture: String,
    /// Where the start script's own errors go (versions from beta.23, whose script does not
    /// wait for a key on a failure): read when the start fails early.
    script_err: Option<PathBuf>,
}

/// The last start's script errors, kept for the failure screen.
fn script_err_file() -> Result<PathBuf, String> {
    Ok(launcher_dir()?.join("last-start-errors.txt"))
}

/// The table file the start hands to the program: only for versions that do not carry it.
fn tables_for_start(own: bool, found: Option<PathBuf>) -> Option<PathBuf> {
    if own {
        None
    } else {
        found
    }
}

/// Builds the start of the version with the player's settings.
/// `prepared`: the launcher has just prepared it, so this start does not prepare again.
fn start_plan(tag: &str, prepared: Option<bool>, safe: bool) -> Result<StartPlan, String> {
    #[cfg(launcher_windows)]
    use std::os::windows::process::CommandExt;
    let tag = tag.to_string();
    if !valid_tag(&tag) {
        return Err("invalid version".into());
    }
    let config = read_config();
    if !game_ok(&config.game_dir) {
        return Err("choose the folder that holds game_scarlett_master.exe first".into());
    }
    let dir = versions_dir()?.join(&tag);
    let exe = dir.join("rez-engine.exe");
    let script = dir.join("scripts").join("PLAY_AMD.ps1");
    if !exe.is_file() || !script.is_file() {
        return Err("this version is not installed".into());
    }
    let shell = pwsh().ok_or(RUNNER_MISSING)?;
    let script_text = start_source(&dir).map_err(|e| e.to_string())?;
    // Ray tracing preparations counted when they complete (the script's marker), not when started.
    let marker_counts = script_text.contains("prepared-sets.txt");
    let mut config = config;
    if marker_counts {
        let done = completed_preparations(&dir.join("prepared-sets.txt"), RT_SET);
        config.rt_prepared.insert(tag.clone(), done);
    }
    let own = self_contained(&tag, &dir, &script_text);
    // Shared by the GUI and --play. Never trust a client-supplied prepared flag.
    if providers::is_v22_or_later(&tag) {
        config.skip_preparation = false;
        // Never start V2.2 with a runtime file missing (D3D12Core, SDL3, XeSS, VC++, FSR/Streamline).
        if providers::runtime_repair_needed(&tag, &dir, repair_vendor()) {
            return Err("RUNTIME missing: press Retry to download the missing game components".into());
        }
        if engine_prepare_needed(&config, &dir, &start_mode(&config, &script_text)) {
            return Err("PREPARE required".into());
        }
        // The player's own saves (the data folder earlier versions used): copied once before this
        // version's first start, the newest five copies kept, the originals never touched.
        saves::backup_before_version(&save_places()?, &tag, now_secs())?;
    }
    // V2.2 on: the game's own menu decides the picture unless a V2.3 mode is chosen.
    let picture = if providers::is_v22_or_later(&tag) {
        launcher_picture_mode(&script_facts(own, &script_text), &config.own_picture).map_or("f10", |(m, _)| m).to_string()
    } else {
        start_picture(own, &config.own_picture, read_settings().get("REZ_MENU_PICTURE").map(String::as_str))
    };
    let mut args: Vec<String> = vec![
        "-NoProfile".into(),
        "-ExecutionPolicy".into(),
        "RemoteSigned".into(),
        "-File".into(),
        script.display().to_string(),
        "-Executable".into(),
        exe.display().to_string(),
        "-GameDirectory".into(),
        config.game_dir.clone(),
        "-PerformanceProfile".into(),
        "portable".into(),
        "-TextureRoomPercent".into(),
        config.texture_room.clamp(50, 97).to_string(),
        "-TextureTargetReserveMB".into(),
        config.texture_reserve_mb.min(8192).to_string(),
        "-NoConsole".into(),
    ];
    // V2.2 on: the engine's own menu picks the picture (and the Xbox console); a V2.3 mode chosen
    // here goes with the engine environment ([`engine_env`]).
    if !providers::is_v22_or_later(&tag) {
        args.extend(picture_args(&picture, &script_text));
    }
    let (mode, rt_prepare) = prepared_by_launcher(mode_args(&config, &tag, &script_text), prepared.unwrap_or(false));
    args.extend(mode);
    args.extend(cachesize::cache_args(&private_dir()?, &script_text));
    let mut engine = engine_env(&config, &tag, &dir, &script_text, own, &mut args);
    // After a crash, when the player takes the offer: gentler values for this run only.
    if safe && script_facts(own, &script_text).f10 {
        safemode::make_safe(&mut engine);
    }
    #[cfg(launcher_windows)]
    let mut cmd = {
        let mut cmd = std::process::Command::new(shell);
        cmd.envs(engine);
        cmd.args(&args).current_dir(&dir).env("NoDefaultCurrentDirectoryInExePath", "1");
        cmd
    };
    // Linux: the package's own script (linux/play.sh) under Proton, with the same engine environment.
    #[cfg(not(launcher_windows))]
    let mut cmd = {
        let script = platform::play_script(&dir).ok_or("this version has no Linux start (linux/play.sh): use a V2.4 package or newer")?;
        let mut cmd = linux::start_command(
            shell,
            &script,
            &dir,
            &config.game_dir,
            linux::console_of(&args),
            false,
            !config.skip_intro,
            &private_dir()?,
            &runtime_logs_dir()?,
            proton_pick(&config).as_ref().map(|p| p.path.as_path()),
        );
        cmd.envs(engine);
        cmd
    };
    // From beta.23 the program carries its BCPack tables: the player's file is neither needed nor handed on.
    if let Some(t) = tables_for_start(own, tables_path(&config)) {
        cmd.env("REZ_BCPACK_TABLES", t);
    } else {
        cmd.env_remove("REZ_BCPACK_TABLES");
    }
    if own {
        cmd.envs(own_start_env(config.skip_intro, |k| std::env::var(k).ok()));
    }
    // Explicit zeros override inherited environment settings for reproducible baseline play.
    cmd.envs(experimental_env(&config.experimental));
    // A console of its own, as the release's .cmd launchers have: what the start says stays readable.
    #[cfg(launcher_windows)]
    {
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        cmd.creation_flags(CREATE_NEW_CONSOLE);
    }
    // That console closes with the start: a script that does not wait for a key on a failure
    // has its errors kept in a file, for the failure screen (what it writes to the console stays there).
    let mut script_err = None;
    if own {
        if let Ok(path) = script_err_file() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(file) = std::fs::File::create(&path) {
                cmd.stderr(file);
                script_err = Some(path);
            }
        }
    }
    let session_mode = start_mode(&config, &script_text);
    Ok(StartPlan { cmd, tag, rt_prepare, marker_counts, session_mode, picture, script_err })
}

/// The engine environment a V2.2-style start sets (REZ_LAUNCHER_SWITCHES, frame generator,
/// memory), with the start arguments it adjusts. Shared by PLAY and the launcher's preparation, so
/// PREPARE builds its warm pipeline manifest with the same switches the first game start uses.
fn engine_env(config: &Config, tag: &str, dir: &Path, script_text: &str, own: bool, args: &mut Vec<String>) -> Vec<(String, String)> {
    let facts = script_facts(own, script_text);
    // Engine V2.0 on: the card's vendor; on NVIDIA its own frame generation replaces the AMD
    // page's (FSR / XeSS), which is then neither sent nor taken off the arguments.
    let adapters = gpu_adapters();
    let vendor = effective_vendor(&config.gpu_vendor, nvidia::detected_vendor(adapters));
    let on_nvidia = facts.gpu_vendor && vendor == "NVIDIA";
    let frame_env = if on_nvidia { Vec::new() } else { frame_generator_env(&config.frame_generator, facts.launcher_switches, args) };
    let mut switches = launcher_switches(&frame_env, config.hdr_off, &config.quality, providers::is_v22_or_later(tag));
    v20_play_options(config, &facts, vendor, args, &mut switches);
    // "Always on" is sent by name: the game menu's own HDR row may say off.
    if providers::is_v22_or_later(tag) && config.hdr_on && !config.hdr_off {
        switches.push_str(";HDR=1");
    }
    // The game menu options (V2.4 on): the output size by its switch, the rest apart.
    let rt_off = config.rt_chosen && !config.ray_tracing;
    let (size, f10_start) = if facts.f10 { f10::plan(&config.f10, f10_card(config), rt_off) } else { (None, None) };
    if let Some(size) = size {
        switches.push_str(";RESOLUTION=");
        switches.push_str(&size);
    }
    // Only the player's own choice: a saved default "off" would lock ray tracing off in the game.
    if providers::is_v22_or_later(tag) && config.rt_chosen {
        switches.push_str(if config.ray_tracing { ";RT=hardware" } else { ";RT=off" });
    }
    // V2.2 on: AMD FSR or XeSS chosen here is asked for by name (a fresh settings.ini says XeSS).
    if providers::is_v22_or_later(tag) && !on_nvidia && matches!(config.frame_generator.as_str(), "fsr" | "xess") {
        switches.push_str(";FRAME_GENERATOR=");
        switches.push_str(&config.frame_generator);
        switches.push_str(";FRAME_GENERATION=2x");
    }
    // V2.2 on: the player's VRAM/RAM choices, by the names the engine reads ([`memory::plan`]).
    let mut memory_env = Vec::new();
    if providers::is_v22_or_later(tag) {
        let card_mb = card_vram_mb(adapters, vendor);
        // Auto sends no budget and the unchanged texture room (80), whatever the old slider holds.
        // By hand the percentage goes once: as the card budget where the script takes one (the room
        // then stays 80, or the engine would take the percentage of it again), else as the room.
        let pct = memory::manual_vram_pct(config.vram_manual, config.texture_room);
        let reach = memory::reach(script_text);
        let room = pct.filter(|_| !(reach.card_target || (reach.card_budget && card_mb > 0))).unwrap_or(80);
        set_texture_room_arg(args, room);
        // PREPARE takes no arguments from here: the same value by the variable ENV_AMD.ps1 reads.
        memory_env.push(("REZ_TEXTURE_ROOM_PERCENT", room.to_string()));
        let (extra, env) = memory::plan(reach, card_mb, pct, config.kept_mips_mb, config.stream_budget_mb, config.inflate_cache_mb);
        for s in extra {
            switches.push(';');
            switches.push_str(&s);
        }
        memory_env.extend(env);
    }
    for extra in vendor_switches(
        &facts,
        vendor,
        &config.nv_frame_generation,
        nv_generation_here(adapters),
        config.mfg_unlocker,
        nvidia::mfg_unlocker_file(dir).is_file(),
    ) {
        switches.push(';');
        switches.push_str(&extra);
    }
    // V2.2 on: the script takes FRAME_GENERATION and UPSCALER_SCALE from the switches as suggestions
    // only, which settings.ini wins over; an explicit choice goes by the engine's own variable too.
    let v22 = providers::is_v22_or_later(tag);
    let mut fixed = Vec::new();
    if v22 {
        if let Some(fg) = switches.split(';').find_map(|s| s.strip_prefix("FRAME_GENERATION=")) {
            fixed.push(("REZ_FRAME_GENERATION".to_string(), fg.to_string()));
        }
        // A picture mode sets its own render size.
        let scale = match config.quality.as_str() {
            "quality" => Some("0.667"),
            "performance" => Some("0.5"),
            _ => None,
        };
        // A picture mode sets its own, and an upscaler mode chosen among the game menu options wins.
        let chosen_mode = facts.f10 && config.f10.contains_key("upscaler_mode");
        if let Some(scale) = scale.filter(|_| !chosen_mode && launcher_picture_mode(&facts, &config.own_picture).is_none()) {
            fixed.push(("REZ_UPSCALER_SCALE".to_string(), scale.to_string()));
        }
    }
    let mut env = vec![("REZ_LAUNCHER_SWITCHES".to_string(), switches), ("REZ_NO_AUTO_DEPS".to_string(), "1".to_string())];
    // V2.3: the Xbox picture mode, for PLAY and PREPARE alike (it sets the output size, part of the
    // pipeline manifest identity); the console is the start script's argument.
    if let Some((mode, console)) = launcher_picture_mode(&facts, &config.own_picture) {
        env.push(("REZ_PICTURE_MODE".to_string(), mode.to_string()));
        args.extend(["-Console".to_string(), console.to_string()]);
    }
    env.extend(frame_env.into_iter().filter(|(k, _)| !(v22 && *k == "REZ_FRAME_GENERATION")).map(|(k, v)| (k.to_string(), v.to_string())));
    env.extend(fixed);
    env.extend(memory_env.into_iter().map(|(k, v)| (k.to_string(), v.to_string())));
    env.extend(f10_start.map(|s| ("REZ_F10_START".to_string(), s)));
    // Explicit 0 also overrides a stale inherited environment setting. PLAY and PREPARE
    // both use this function; ownership is not an F10 option.
    env.push(("REZ_OWNED_ADDONS".into(), if config.owned_addons { "1" } else { "0" }.into()));
    env
}
/// The environment the launcher's preparation of `tag` runs with: exactly the one its PLAY start
/// would set now ([`engine_env`]), so the warm pipeline manifest PREPARE writes is the one PLAY reads.
fn prepare_env(config: &Config, tag: &str, dir: &Path) -> Vec<(String, String)> {
    let Ok(text) = start_source(&dir) else { return Vec::new() };
    let own = self_contained(tag, dir, &text);
    engine_env(config, tag, dir, &text, own, &mut Vec::new())
}

/// A ray tracing start that prepares, counted here when the script does not note it itself.
fn note_rt_start(plan: &StartPlan) -> Result<(), String> {
    if plan.rt_prepare && !plan.marker_counts {
        let mut c = read_config();
        *c.rt_prepared.entry(plan.tag.clone()).or_insert(0) += 1;
        write_atomic(&config_file()?, serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?.as_bytes())?;
    }
    Ok(())
}

/// The last run's log name when it ended in a crash and `tag` can start safely ([`safemode`]).
#[tauri::command]
async fn crash_offer(tag: String) -> Option<String> {
    let (dir, script) = start_script(&tag).ok()?;
    if !script_facts(self_contained(&tag, &dir, &script), &script).f10 {
        return None;
    }
    let logs = runtime_logs_dir().ok()?;
    tauri::async_runtime::spawn_blocking(move || safemode::last_crash(&logs)).await.ok()?
}

/// Starts the version; `true` when it is a ray tracing start that prepares first.
/// `prepared`: the launcher has just prepared it, so this start does not prepare again.
#[tauri::command(async)]
fn play(app: AppHandle, tag: String, prepared: Option<bool>, safe: Option<bool>) -> Result<bool, String> {
    if CACHE_BUSY.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(CACHE_BUSY_WHY.into());
    }
    stop_background();
    // The one check that stops a start: a second game over the first one's caches and saved games.
    // A preparation that has just ended or been cancelled may take a moment to leave: asked
    // again for up to three seconds before the start is refused.
    let still_running = (0..6).all(|again| {
        if again > 0 {
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        prepare::game_running()
    });
    if still_running {
        return Err("the game is already running".into());
    }
    let mut plan = start_plan(&tag, prepared, safe.unwrap_or(false))?;
    sync_mods(&plan.tag)?;
    // A start that fails keeps its console until Enter, with the reason in it (PLAY_AMD.ps1 from
    // beta.22 on; older versions' scripts ignore the variable). Not for the start without a
    // window (`play_headless`): nobody is there to press the key.
    plan.cmd.env("REZ_PAUSE_ON_FAILURE", "1");
    let started = std::time::SystemTime::now();
    let mut child = plan.cmd.spawn().map_err(|e| e.to_string())?;
    let launch_stamp = session::started(started);
    // When the start ends (the game closed), its FPS summary from the runtime's own log; a start
    // that ended with an error before the game was played shows the end of what it wrote instead.
    let clock = std::time::Instant::now();
    let (app2, tag2, mode2, picture2, err2) = (app.clone(), plan.tag.clone(), plan.session_mode.clone(), plan.picture.clone(), plan.script_err.clone());
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        session::ended(launch_stamp);
        let session = finish_session(&tag2, &mode2, &picture2, started);
        if failed_early(code, clock.elapsed(), session.summary.windows > 0) {
            let since = started.checked_sub(std::time::Duration::from_secs(5)).unwrap_or(started);
            let parts = runtime_logs_dir().map(|logs| failure_parts(err2.as_deref(), &logs, since)).unwrap_or_default();
            let _ = app2.emit("game-failed", StartFailure { tag: tag2, code, why: exit_why(code), parts });
        } else {
            let _ = app2.emit("game-closed", session);
        }
    });
    note_rt_start(&plan)?;
    Ok(plan.rt_prepare)
}

/// The chosen mod menu (Off / Kerosene / ReZ Menu) into the version's `mods` folder, the other one out.
fn sync_mods(tag: &str) -> Result<(), String> {
    let dir = versions_dir()?.join(tag);
    menus::sync_into(&menus::store()?, &dir).map_err(|e| format!("mod menu: {e}"))
}

#[tauri::command]
fn mods_state() -> Result<menus::State, String> {
    menus::state(&installed_version_dirs())
}

#[tauri::command]
async fn mods_install(id: String) -> Result<menus::State, String> {
    if id != menus::REZ.id {
        return Err("only ReZ Menu can be installed / solo se puede instalar ReZ Menu".into());
    }
    menus::install(&client()?, &id, &installed_version_dirs()).await
}

#[tauri::command]
async fn webmods_list() -> Result<webmods::List, String> {
    webmods::list(&client()?, &menus::store()?).await
}

#[tauri::command]
fn webmods_installed() -> Result<Vec<webmods::Installed>, String> {
    Ok(webmods::installed(&menus::store()?))
}

#[tauri::command]
async fn webmods_install(id: String) -> Result<webmods::Installed, String> {
    let client = client()?;
    let store = menus::store()?;
    let list = webmods::list(&client, &store).await?;
    let entry = list.mods.iter().find(|m| m.id == id).ok_or("this mod is not in the list")?;
    webmods::download(&client, &store, entry).await
}

#[tauri::command]
fn webmods_remove(id: String) -> Result<(), String> {
    webmods::remove(&menus::store()?, &id)
}

#[tauri::command]
fn webmods_open(app: AppHandle, id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = webmods::folder(&menus::store()?, &id)?;
    app.opener().open_path(dir.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// Folders of the installed game versions (they may bring a ReZ Menu zip in `mods`).
fn installed_version_dirs() -> Vec<PathBuf> {
    versions_dir().map(|d| installed_tags().iter().map(|t| d.join(t)).collect()).unwrap_or_default()
}

/// "off", "kerosene" or "bogdy" (installed): the menu the next start puts in the game.
#[tauri::command]
fn mods_choose(choice: String) -> Result<menus::State, String> {
    if choice != menus::REZ.id && choice != "off" {
        return Err("only ReZ Menu can be chosen / solo se puede elegir ReZ Menu".into());
    }
    menus::choose(&choice, &installed_version_dirs())
}

#[tauri::command]
fn mods_uninstall(id: String) -> Result<menus::State, String> {
    if prepare::game_running() {
        return Err("close the game first".into());
    }
    menus::uninstall(&id, &installed_version_dirs())
}

/// The licence texts that came in a menu's zip.
#[tauri::command]
fn mods_licences(app: AppHandle, id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = menus::licences_dir(&id)?;
    app.opener().open_path(dir.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// The version `--play` starts: the one given, or the one chosen in the launcher.
fn headless_tag(given: Option<&str>, chosen: &str) -> Option<String> {
    let tag = given.unwrap_or(chosen).trim();
    valid_tag(tag).then(|| tag.to_string())
}

/// `--play [version]`, for Sunshine (play from a phone): starts the chosen version with the
/// player's settings, without the launcher's window, and returns only when the game closes,
/// so the stream ends with it. Exit code 0 when the game ran; problems go to `mobile-play.log`.
fn play_headless(given: Option<&str>) -> i32 {
    let run = || -> Result<(), String> {
        if prepare::game_running() {
            return Err("the game is already running".into());
        }
        stop_background();
        let tag = headless_tag(given, &read_config().selected).ok_or("no version chosen in the launcher")?;
        tauri::async_runtime::block_on(repair_runtime(tag.clone()))?;
        let mut plan = start_plan(&tag, None, false)?;
        sync_mods(&plan.tag)?;
        let started = std::time::SystemTime::now();
        let mut child = plan.cmd.spawn().map_err(|e| e.to_string())?;
        note_rt_start(&plan)?;
        child.wait().map_err(|e| e.to_string())?;
        let _ = finish_session(&plan.tag, &plan.session_mode, &plan.picture, started);
        Ok(())
    };
    match run() {
        Ok(()) => {
            if let Ok(dir) = launcher_dir() {
                let _ = std::fs::remove_file(dir.join("mobile-play.log"));
            }
            0
        }
        Err(e) => {
            if let Ok(dir) = launcher_dir() {
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("mobile-play.log"), format!("--play: {e}\n"));
            }
            1
        }
    }
}

/// Sunshine, the gamepad driver and the command Moonlight starts.
#[tauri::command]
async fn mobile_state() -> Result<mobile::MobileState, String> {
    Ok(mobile::state(&std::env::current_exe().map_err(|e| e.to_string())?))
}

/// Adds "BY REZ AMD PORT PC EDITION" to Sunshine with the login the player typed (never saved).
#[tauri::command]
async fn mobile_add(user: String, pass: String) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    mobile::add_to_sunshine(&user, &pass, &mobile::play_command(&exe)).await
}

/// How many preparations with `set` a version's script noted as completed.
fn completed_preparations(marker: &std::path::Path, set: &str) -> u32 {
    std::fs::read_to_string(marker)
        .map(|t| t.lines().filter(|l| l.trim().trim_start_matches('\u{feff}') == set).count() as u32)
        .unwrap_or(0)
}

#[tauri::command]
fn open_link(app: AppHandle, which: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = match which.as_str() {
        "discord" => DISCORD.to_string(),
        "gtahub" => GTAHUB.to_string(),
        "releases" => format!("{GTAHUB}/releases"),
        // Play from a phone: the official pages, and Sunshine's own page on this PC (PIN, login).
        "sunshine" => "https://docs.lizardbyte.dev/projects/sunshine/latest/".into(),
        "sunshine-web" => "https://localhost:47990".into(),
        "sunshine-gamepad" => "https://docs.lizardbyte.dev/projects/sunshine/latest/md_docs_2getting__started.html".into(),
        "moonlight" => "https://moonlight-stream.org".into(),
        "rez-menu" => "https://git.gtahub.st/ByBogdy/victory-bogdy/releases/tag/v2.4.0".into(),
        "portwatch-mods" => "https://portwatch-vi.xyz/mods/".into(),
        _ => return Err("unknown link".into()),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(app: AppHandle, which: String, path: Option<String>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let path = match which.as_str() {
        "versions" => versions_dir()?,
        "logs" => local_app_data()?.join("ReZ").join("amd-preload-v1").join("logs"),
        "game" => PathBuf::from(read_config().game_dir),
        "saves" => storage::title_dir(&private_dir()?).join("saves"),
        "settings" => storage::title_dir(&private_dir()?),
        // The backup folder the player chose (an existing folder only), else the Documents one.
        "backups" => match path.map(PathBuf::from).filter(|p| p.is_absolute() && p.is_dir()) {
            Some(own) => own,
            None => storage::default_backups().ok_or("no Documents folder")?,
        },
        other => match storage::cache_dirs(&private_dir()?).into_iter().find(|(id, _)| format!("cache-{id}") == other) {
            Some((_, path)) => path,
            None => return Err("unknown folder".into()),
        },
    };
    std::fs::create_dir_all(&path).ok();
    app.opener().open_path(path.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

fn private_dir() -> Result<PathBuf, String> {
    Ok(local_app_data()?.join("ReZ"))
}

/// Whether an image named `exe` runs (Windows' own list of processes).
#[cfg(not(launcher_windows))]
fn process_running(exe: &str) -> bool {
    // A pgrep pattern: the dots of a file name are literal.
    platform_pattern(exe).is_some_and(|p| linux::running(&p))
}

/// `exe` as an extended regular expression that matches that name only (letters, digits, `_`, `-` and `.` are allowed).
#[cfg(not(launcher_windows))]
fn platform_pattern(exe: &str) -> Option<String> {
    exe.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).then(|| exe.replace('.', r"\."))
}

#[cfg(launcher_windows)]
fn process_running(exe: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Some(root) = std::env::var_os("SystemRoot").map(PathBuf::from) else { return false };
    std::process::Command::new(root.join("System32").join("tasklist.exe"))
        .args(["/FI", &format!("IMAGENAME eq {exe}"), "/NH", "/FO", "CSV"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains(&exe.to_ascii_lowercase()))
}

/// The game (the port's program or the title's own executable) or a preparation runs: the
/// caches and the saved games are not to be touched then.
/// Set while caches are being deleted or moved: nothing may start over them.
static CACHE_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct CacheBusy;

impl CacheBusy {
    fn take() -> Self {
        CACHE_BUSY.store(true, std::sync::atomic::Ordering::SeqCst);
        CacheBusy
    }
}

impl Drop for CacheBusy {
    fn drop(&mut self) {
        CACHE_BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

const CACHE_BUSY_WHY: &str = "the caches are being deleted: wait for it to finish";

fn game_busy() -> Option<&'static str> {
    if CACHE_BUSY.load(std::sync::atomic::Ordering::SeqCst) {
        Some(CACHE_BUSY_WHY)
    } else if prepare::running() {
        Some("a shader preparation is running: wait for it or cancel it first")
    } else if prepare::game_running() || process_running("game_scarlett_master.exe") {
        Some("close the game first")
    } else {
        None
    }
}

/// The Storage page: places, and their sizes when `measure` (off the UI thread).
#[tauri::command]
async fn storage_state(measure: bool, backups: Option<String>) -> Result<storage::StorageState, String> {
    let private = private_dir()?;
    let folder = backups.filter(|b| !b.trim().is_empty()).map(PathBuf::from).or_else(storage::default_backups).ok_or("no Documents folder")?;
    tauri::async_runtime::spawn_blocking(move || storage::state(&private, &folder, measure)).await.map_err(|e| e.to_string())
}

/// Deletes one cache (asked first on the page). The next start prepares again: deleting the
/// engine's cache takes its "prepared" marks with it; deleting the older versions' cache forgets
/// the launcher's own marks for them.
#[tauri::command]
async fn storage_delete_cache(id: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(why) = game_busy() {
            return Err(why.to_string());
        }
        let _busy = CacheBusy::take();
        stop_background();
        let private = private_dir()?;
        let freed = storage::delete_cache(&private, &id)?;
        if id == "preload" {
            prepare::forget_all_marks()?;
        }
        Ok(freed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Moves the engine's cache to a folder of the player's (None: back to the usual one). The old
/// one is left where it is.
#[tauri::command]
async fn storage_set_cache_dir(folder: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(why) = game_busy() {
            return Err(why.to_string());
        }
        stop_background();
        cachesize::choose_cache(&private_dir()?, folder.as_deref().map(Path::new))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Deletes every shader and pipeline cache (asked first on the page); `driver` adds the graphics
/// driver's own, which every game shares.
#[tauri::command]
async fn storage_purge(driver: bool) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(why) = game_busy() {
            return Err(why.to_string());
        }
        let _busy = CacheBusy::take();
        stop_background();
        let freed = storage::purge(&private_dir()?, &local_app_data()?, driver)?;
        prepare::forget_all_marks()?;
        Ok(freed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Zips the saved games into `folder` (the Documents one when empty); the file's path.
#[tauri::command]
async fn storage_backup(folder: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(why) = game_busy() {
            return Err(why.to_string());
        }
        let folder = folder.filter(|f| !f.trim().is_empty()).map(PathBuf::from).or_else(storage::default_backups).ok_or("no Documents folder")?;
        let zip = storage::backup(&private_dir()?, &folder, "")?.ok_or("there are no saved games yet")?;
        Ok(zip.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Puts a backup in place of the saved games (asked first on the page); the path of the automatic
/// backup of the saves that were there (empty when there were none).
#[tauri::command]
async fn storage_restore(path: String, folder: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(why) = game_busy() {
            return Err(why.to_string());
        }
        let folder = folder.filter(|f| !f.trim().is_empty()).map(PathBuf::from).or_else(storage::default_backups).ok_or("no Documents folder")?;
        let auto = storage::restore(&private_dir()?, Path::new(&path), &folder)?;
        Ok(auto.map(|p| p.display().to_string()).unwrap_or_default())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
struct GhContent {
    name: String,
    download_url: Option<String>,
}

/// The newest notice the project posted to Discord (docs/updates/NNNN.<lang>.md).
#[tauri::command]
async fn latest_news(lang: String) -> Result<String, String> {
    let _ = lang; // Old clients may still send their language. ReZ is English-only.
    let lang = "en";
    let url = format!("https://raw.githubusercontent.com/NeNoModz/ReZ/main/docs/updates/0001.{lang}.md");
    project_client()?.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?
        .text().await.map(|s| s.chars().take(4000).collect()).map_err(|e| e.to_string())
}

/// A newer launcher on the releases page (tags `launcher-vX.Y.Z`), if any.
#[tauri::command]
async fn launcher_update() -> Result<Option<String>, String> {
    // The launcher's release file is the Windows program: Linux builds are updated by hand.
    if cfg!(not(launcher_windows)) {
        return Ok(None);
    }
    // A catalogue outage must not block the pinned engine installer.
    let Ok(list) = fetch_releases().await else { return Ok(None) };
    Ok(newest_launcher(&list).map(|update| update.version))
}

enum LauncherChecksum<'a> {
    Digest(String),
    Sidecar(&'a GhAsset),
}

struct LauncherUpdate<'a> {
    version: String,
    asset: &'a GhAsset,
    checksum: LauncherChecksum<'a>,
}

/// Bind both downloads to one stable, canonical release in this repository.
fn newest_launcher(list: &[GhRelease]) -> Option<LauncherUpdate<'_>> {
    let mine = selfupdate::version_of(&format!("launcher-v{LAUNCHER_VERSION}"))?;
    list
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = selfupdate::version_of(&r.tag_name)?;
            if version <= mine {
                return None;
            }
            let exact = |name: &str| {
                let mut matches = r.assets.iter().filter(|a| a.name == name);
                let asset = matches.next()?;
                let expected = format!("{GTAHUB}/releases/download/{}/{name}", r.tag_name);
                (matches.next().is_none() && asset.browser_download_url == expected).then_some(asset)
            };
            let asset = exact(selfupdate::ASSET)?;
            if !(1..=selfupdate::MOST).contains(&asset.size) {
                return None;
            }
            let checksum = match asset.digest.as_deref() {
                Some(digest) => LauncherChecksum::Digest(selfupdate::sha_of(digest)?),
                None => {
                    let sidecar = exact(selfupdate::CHECKSUM)?;
                    if !selfupdate::checksum_size(sidecar.size) {
                        return None;
                    }
                    LauncherChecksum::Sidecar(sidecar)
                }
            };
            let update = LauncherUpdate { version: r.tag_name.strip_prefix("launcher-v")?.into(), asset, checksum };
            Some((version, update))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, update)| update)
}

async fn launcher_sha(checksum: LauncherChecksum<'_>) -> Result<String, String> {
    let sidecar = match checksum {
        LauncherChecksum::Digest(sha) => return Ok(sha),
        LauncherChecksum::Sidecar(file) => file,
    };
    let mut response = project_client()?.get(&sidecar.browser_download_url).send().await.map_err(|e| e.to_string())?;
    if response.status() != reqwest::StatusCode::OK || response.content_length().is_some_and(|n| n != sidecar.size) {
        return Err("unexpected SHA256.txt response".into());
    }
    let mut bytes = Vec::with_capacity(sidecar.size as usize);
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > sidecar.size as usize {
            return Err("oversized SHA256.txt".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.len() != sidecar.size as usize {
        return Err("incomplete SHA256.txt".into());
    }
    selfupdate::checksum_record(&bytes).ok_or_else(|| "invalid SHA256.txt".into())
}

#[test]
fn only_stable_launcher_updates_with_matching_assets() {
    let tag = "launcher-v1000.2.3";
    // Match a real SHA256SUMS record for this launcher's current asset name.
    let checksum_len = format!("{}  {}\n", "ab".repeat(32), selfupdate::ASSET).len() as u64;
    let asset = |name: &str| GhAsset {
        name: name.into(), size: if name == selfupdate::CHECKSUM { checksum_len } else { 94 }, digest: None,
        browser_download_url: format!("{GTAHUB}/releases/download/{tag}/{name}"),
    };
    let mut releases = [GhRelease {
        tag_name: tag.into(), name: None, prerelease: false, draft: false,
        published_at: None, body: None, html_url: String::new(),
        assets: vec![asset(selfupdate::ASSET), asset(selfupdate::CHECKSUM)],
    }];
    assert!(matches!(newest_launcher(&releases).unwrap().checksum, LauncherChecksum::Sidecar(_)));
    releases[0].draft = true;
    assert!(newest_launcher(&releases).is_none());
    releases[0].draft = false;
    releases[0].prerelease = true;
    assert!(newest_launcher(&releases).is_none());
    releases[0].prerelease = false;
    for i in [0, 1] {
        let url = releases[0].assets[i].browser_download_url.clone();
        releases[0].assets[i].browser_download_url = url.replace(tag, "launcher-v1000.2.4");
        assert!(newest_launcher(&releases).is_none());
        releases[0].assets[i].browser_download_url = url;
    }
    releases[0].assets[1].size = 999;
    assert!(newest_launcher(&releases).is_none());
    releases[0].assets[1].size = checksum_len;
    releases[0].assets[0].digest = Some("sha256:bad".into());
    assert!(newest_launcher(&releases).is_none());
    releases[0].assets.pop();
    releases[0].assets[0].digest = Some(format!("sha256:{}", "ab".repeat(32)));
    assert!(matches!(newest_launcher(&releases).unwrap().checksum, LauncherChecksum::Digest(_)));
}

/// Replaces this launcher with the newest one and starts it: see [`selfupdate`]. Never while the
/// game runs (its summary would be lost) or prepares.
#[tauri::command]
async fn update_launcher(app: AppHandle) -> Result<(), String> {
    if cfg!(not(launcher_windows)) {
        return Err("the Linux launcher is not updated by itself: download the new one".into());
    }
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    if tauri::async_runtime::spawn_blocking(prepare::game_running).await.map_err(|e| e.to_string())? {
        return Err("close the game first".into());
    }
    let releases = fetch_releases().await?;
    let LauncherUpdate { version, asset, checksum } = newest_launcher(&releases).ok_or("no newer launcher")?;
    let want = launcher_sha(checksum).await?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = selfupdate::new_of(&program);
    let resp = project_client()?.get(&asset.browser_download_url).send().await.map_err(|e| e.to_string())?;
    if resp.status() != reqwest::StatusCode::OK || resp.content_length().is_some_and(|n| n != asset.size) {
        return Err(format!("download answered {}", resp.status()));
    }
    let mut file = tokio::fs::File::create(&new).await.map_err(|e| e.to_string())?;
    let (mut hasher, mut done) = (Sha256::new(), 0u64);
    let mut stream = resp.bytes_stream();
    let got: Result<(), String> = async {
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            done += chunk.len() as u64;
            if done > asset.size {
                return Err("unexpected download".into());
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            let _ = app.emit("launcher-progress", Progress { tag: version.clone(), stage: "download", done, total: asset.size });
        }
        file.sync_all().await.map_err(|e| e.to_string())
    }
    .await;
    drop(file);
    let checked = got.and_then(|()| {
        if done == asset.size && hex::encode(hasher.finalize()) == want {
            Ok(())
        } else {
            Err("the download does not match GTAHub's SHA-256: nothing was changed".to_string())
        }
    });
    if let Err(e) = checked.and_then(|()| selfupdate::swap(&program, &new)) {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    std::process::Command::new(&program).spawn().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--play") {
        std::process::exit(play_headless(args.get(2).map(String::as_str)));
    }
    selfupdate::clean();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_state,
            session::session_status,
            session::launch_capabilities,
            session::stop_game,
            save_config,
            memory_advice,
            save_settings,
            list_releases,
            install_release,
            uninstall_release,
            play,
            mobile_state,
            mobile_add,
            mods_state,
            mods_install,
            mods_choose,
            mods_uninstall,
            mods_licences,
            webmods_list,
            webmods_installed,
            webmods_install,
            webmods_remove,
            webmods_open,
            stop_background_prepare,
            open_link,
            open_folder,
            experiments,
            latest_news,
            launcher_update,
            update_launcher,
            detect_tables,
            apply_profile,
            save_profile,
            delete_profile,
            analyse_pc,
            history,
            compare_versions,
            perf_report,
            create_report,
            preset_levels,
            apply_level,
            crash_offer,
            open_issue,
            prepare_status,
            cache_state,
            prepare_version,
            cancel_prepare,
            preflight,
            install_provider,
            ensure_pwsh,
            repair_runtime,
            give_default_picture,
            set_own_picture,
            list_saves,
            change_saves,
            import_saves,
            cleanup_scan,
            cleanup_delete,
            cache_sizes,
            last_run,
            apply_recommendation,
            preplay_checks,
            storage_state,
            storage_delete_cache,
            storage_set_cache_dir,
            storage_purge,
            storage_backup,
            storage_restore,
            install_dlss,
            nv_profile
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if prepare::running() {
                    api.prevent_close();
                    prepare::cancel();
                    let window = window.clone();
                    std::thread::spawn(move || {
                        for _ in 0..150 {
                            if !prepare::running() {
                                let _ = window.destroy();
                                return;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                    });
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../crates/rez-game/src/settings.rs"]
mod engine_f10_contract;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_play_the_given_version_or_the_chosen_one_from_the_phone() {
        assert_eq!(headless_tag(None, "v0.2.0-beta.19").as_deref(), Some("v0.2.0-beta.19"));
        assert_eq!(headless_tag(Some("v0.2.0-beta.18"), "v0.2.0-beta.19").as_deref(), Some("v0.2.0-beta.18"));
        assert_eq!(headless_tag(None, ""), None);
        assert_eq!(headless_tag(Some("../x"), "v0.2.0-beta.19"), None);
    }

    #[test]
    fn should_give_the_default_picture_only_over_the_old_defaults() {
        let s = |p: &str, f: &str| {
            let all = [("REZ_MENU_PICTURE", p), ("REZ_MENU_FRAMEGEN", f), ("REZ_FPS_LINE", "0")];
            all.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>()
        };
        let want = Some(s("series-s-fsr", "2"));
        assert_eq!(with_default_picture(&s("", "")), want);
        assert_eq!(with_default_picture(&s("1080p-to-1440p", "0")), want);
        assert_eq!(with_default_picture(&s("series-s-fsr", "0")), want);
        assert_eq!(with_default_picture(&s("1080p-fsr", "0")), Some(s("1080p-fsr", "2")));
        assert_eq!(with_default_picture(&s("series-s-fsr", "2")), None);
        for own in ["native-1440p", "series-x", "series-s"] {
            assert_eq!(with_default_picture(&s(own, "0")), None, "{own}");
        }
    }

    /// A table file of the right shape: each used bucket shares 65536 evenly
    /// enough to tile it (synthetic numbers, not the format's tables).
    fn synthetic_tables() -> Vec<u8> {
        let mut t = vec![0u8; TABLES_SIZE as usize];
        for m in 0..128 {
            let used = m / 16 + 2;
            // Buckets b > 0 count 2^(b-1) symbols; give bucket 0 the rest.
            let mut freqs = vec![0u32; used];
            let mut rest = 1u32 << 16;
            for b in (1..used).rev() {
                freqs[b] = 1;
                rest -= 1 << (b - 1);
            }
            freqs[0] = rest;
            if freqs[0] > u32::from(u16::MAX) {
                // Move weight into bucket 1 (one symbol) until bucket 0 fits a u16.
                let over = freqs[0] - u32::from(u16::MAX);
                freqs[0] -= over;
                freqs[1] += over;
            }
            for (b, f) in freqs.iter().enumerate() {
                let at = (m * 9 + b) * 2;
                t[at..at + 2].copy_from_slice(&(*f as u16).to_le_bytes());
            }
        }
        t
    }

    #[test]
    fn table_files_are_recognised_by_size_and_models() {
        let good = synthetic_tables();
        assert!(tables_bytes_valid(&good));
        assert!(!tables_bytes_valid(&good[..good.len() - 1]));
        let mut empty_bucket = good.clone();
        empty_bucket[0] = 0;
        empty_bucket[1] = 0;
        assert!(!tables_bytes_valid(&empty_bucket));
        assert!(!tables_bytes_valid(&vec![0u8; TABLES_SIZE as usize]));
    }

    #[test]
    fn the_table_size_is_the_runtimes() {
        assert_eq!(TABLES_SIZE, 77_982);
    }


    #[test]
    fn tags_are_checked() {
        assert!(valid_tag("v0.2.0-beta.9"));
        assert!(valid_tag("v0.2.0-beta.8.1"));
        assert!(valid_tag("v1.0.0"));
        assert!(!valid_tag("v0.2.0-beta.9/../x"));
        assert!(!valid_tag("launcher-v0.1.0"));
        assert!(!valid_tag("v0.2"));
        assert!(!valid_tag("v0.2.0-"));
    }

    #[test]
    fn versions_sort_by_number() {
        let mut tags = vec!["v0.2.0-beta.9", "v0.2.0-beta.11", "v0.2.0-beta.8.1", "v0.2.0-beta.10", "v0.2.0"];
        tags.sort_by_key(|t| version_key(t));
        assert_eq!(tags, ["v0.2.0-beta.8.1", "v0.2.0-beta.9", "v0.2.0-beta.10", "v0.2.0-beta.11", "v0.2.0"]);
    }

    #[test]
    fn experiments_come_from_the_script_set() {
        let script = include_str!("testdata/play_amd_legacy.ps1");
        let sets = experiments_of(script);
        assert!(sets.contains(&"fewer-threads".to_string()), "{sets:?}");
        assert!(!sets.contains(&"none".to_string()));
        assert!(experiments_of("param([string]$GameDirectory)").is_empty());
    }

    #[test]
    fn pictures_map_to_the_script_arguments() {
        let script = include_str!("testdata/play_amd_legacy.ps1");
        assert_eq!(
            picture_args("1080p-fsr", script),
            ["-Console", "series-x", "-Picture", "1080p-fsr", "-FsrFrameGeneration", "-FrameGenerationStartOff", "-FsrFallback"]
        );
        // A script without the picture: the Series X default, never an argument it would refuse.
        let old = "[ValidateSet('default','1080p-to-1440p','native-1440p')][string]$Picture='default'";
        assert_eq!(picture_args("1080p-fsr", old), ["-Console", "series-x"]);
        assert_eq!(picture_args("1080p-to-1440p", script), ["-Console", "series-x", "-Picture", "1080p-to-1440p"]);
        assert_eq!(picture_args("series-s-fsr", script), ["-Console", "series-s", "-FsrFrameGeneration", "-FrameGenerationStartOff", "-FsrFallback"]);
        // An older script without the fallback switch never gets it.
        let older = "[ValidateSet('default','1080p-to-1440p','native-1440p','1080p-fsr')][string]$Picture='default'";
        assert!(!picture_args("series-s-fsr", older).iter().any(|a| a == "-FsrFallback"));
        let fallback = script;
        assert_eq!(picture_args("series-s-fsr", fallback).last().map(String::as_str), Some("-FsrFallback"));
        assert!(!picture_args("series-x", fallback).iter().any(|a| a == "-FsrFallback"));
        assert_eq!(picture_args("series-s", script), ["-Console", "series-s"]);
    }

    #[test]
    fn play_choices_reach_the_start_script() {
        // HDR on is sent too (the engine's auto), so it wins over an F1 menu `hdr=off`.
        assert_eq!(launcher_switches(&[], false, "", false), "HDR=1");
        assert_eq!(launcher_switches(&[("REZ_XESS_FG", "2")], true, "quality", false), "XESS_FG=2;HDR=0;UPSCALER_SCALE=1");
        assert_eq!(launcher_switches(&[("REZ_FRAME_GENERATION", "off")], false, "performance", false), "FRAME_GENERATION=off;HDR=1");
        // V2.2: HDR only when turned off (else the F1 menu decides); quality is the 1/1.5 render scale, not native.
        assert_eq!(launcher_switches(&[], false, "", true), "");
        assert_eq!(launcher_switches(&[], true, "quality", true), "HDR=0");
    }

    #[test]
    fn v20_options_follow_version_and_vendor_without_replacing_experiments() {
        let script = "param($TextureProfile)\nif ($env:REZ_LAUNCHER_SWITCHES) {\n\
            if ($k -in @('HDR', 'FRAME_GENERATOR')) {}\n\
            elseif ($k -eq 'GPU_VENDOR') {}\n\
            elseif ($k -eq 'MFG_UNLOCKER') {}\n\
            elseif ($k -eq 'VEHICLE_AUTO_CENTER') {}\n\
            elseif ($k -eq 'REVERB_BYPASS') {} }\nif ($TextureProfile -eq 'detail') {}";
        let facts = script_facts(true, script);
        assert!(facts.gpu_vendor && facts.mfg_unlocker && facts.vehicle_auto_center && facts.amd_nitidez);
        let config = Config { amd_profile: "nitidez".into(), vehicle_auto_center: "off".into(), ..Config::default() };
        let mut args = vec!["-Experiment".into(), "feed-unlocked".into()];
        let mut switches = "HDR=1".to_string();
        v20_play_options(&config, &facts, "AMD", &mut args, &mut switches);
        assert_eq!(args, ["-Experiment", "feed-unlocked", "-TextureProfile", "detail"]);
        assert_eq!(switches, "HDR=1;VEHICLE_AUTO_CENTER=off;REVERB_BYPASS=1");
        for (start, vendor, expected) in [(facts, "NVIDIA", "HDR=1;VEHICLE_AUTO_CENTER=off"), (script_facts(true, V18_START), "AMD", "HDR=1")] {
            let mut args = Vec::new();
            let mut switches = "HDR=1".to_string();
            v20_play_options(&config, &start, vendor, &mut args, &mut switches);
            assert!(args.is_empty());
            assert_eq!(switches, expected);
        }
    }

    #[test]
    fn frame_generator_choice_sets_its_environment() {
        let mut args = vec!["-Console".to_string(), "-FsrFrameGeneration".to_string(), "-FrameGenerationStartOff".to_string()];
        assert!(frame_generator_env("", true, &mut args.clone()).is_empty());
        assert!(frame_generator_env("fsr", true, &mut args.clone()).is_empty());
        assert_eq!(frame_generator_env("off", true, &mut args.clone()), [("REZ_FRAME_GENERATION", "off")]);
        // A version without the Play page's switches has no XeSS: FSR's frame generation stays.
        let mut kept = args.clone();
        assert!(frame_generator_env("xess", false, &mut kept).is_empty());
        assert_eq!(kept, args);
        assert_eq!(frame_generator_env("xess", true, &mut args), [("REZ_XESS_FG", "2")]);
        assert_eq!(args, ["-Console"]);
    }

    /// The start scripts of V1.7 (no Play page switches, F1 menu only) and V1.8, in short.
    const V17_START: &str = "param([switch]$SkipPreparation,\n    [ValidateRange(50,97)][Nullable[int]]$TextureRoomPercent,\n    [ValidateRange(0,8192)][Nullable[int]]$TextureTargetReserveMB)\n$env:REZ_DATA_DIR = $data\n";
    const V18_START: &str = "param([switch]$SkipPreparation,\n    [ValidateRange(50,97)][Nullable[int]]$TextureRoomPercent,\n    [ValidateRange(0,8192)][Nullable[int]]$TextureTargetReserveMB)\nif ($env:REZ_LAUNCHER_SWITCHES) { }\n$env:REZ_DATA_DIR = $data\n";

    #[test]
    fn should_tell_what_a_start_script_takes_when_it_is_v17_v18_or_older() {
        let v17 = script_facts(true, V17_START);
        assert!(!v17.launcher_switches && v17.settings_in_game && v17.texture_room_unused && v17.texture_reserve_unused);
        let v18 = script_facts(true, V18_START);
        assert!(v18.launcher_switches && v18.settings_in_game && v18.texture_room_unused && v18.texture_reserve_unused);
        // Profiles: nothing they hold reaches V1.7; V1.8 takes the Play page's switches.
        assert!(!v17.profiles_useful() && v18.profiles_useful());
        // A version that reads the settings file (its own table) and uses the texture arguments.
        let older = include_str!("testdata/play_amd_legacy.ps1");
        let f = script_facts(false, older);
        assert!(!f.settings_in_game && !f.texture_room_unused && !f.texture_reserve_unused && !f.launcher_switches);
        assert!(f.profiles_useful() && ScriptFacts::default().profiles_useful());
        // Self-contained with its own table: the settings page still offers that table.
        assert!(!script_facts(true, "$menuAllowed = [ordered]@{\n}\n").settings_in_game);
        assert!(!script_facts(true, "param($TextureRoomPercent)\n$x = $TextureRoomPercent\n").texture_room_unused);
    }

    /// V2.0's start: its switch list with GPU_VENDOR (and, as a later script may, the unlock).
    const V20_START: &str = "if ($env:REZ_LAUNCHER_SWITCHES) {\n    foreach ($kv in $env:REZ_LAUNCHER_SWITCHES.Split(';')) {\n        $k, $v = $kv.Split('=', 2)\n        if ($k -in @('XESS_FG', 'FRAME_GENERATION', 'HDR', 'UPSCALER_SCALE', 'GPU_VENDOR', 'MFG_UNLOCKER') -and $v -match '^[A-Za-z0-9.]{1,8}$') { }\n    }\n}\n";

    #[test]
    fn should_read_the_keys_a_start_script_lets_through() {
        assert_eq!(switch_keys(V20_START), ["XESS_FG", "FRAME_GENERATION", "HDR", "UPSCALER_SCALE", "GPU_VENDOR", "MFG_UNLOCKER"]);
        assert!(switch_keys(V17_START).is_empty());
        let v20 = script_facts(true, V20_START);
        assert!(v20.gpu_vendor && v20.mfg_unlocker && !v20.frame_generator_key);
        let v18 = script_facts(true, V18_START);
        assert!(!v18.gpu_vendor && !v18.mfg_unlocker);
        // The real V1.8 start (this repository's script is the pre-beta.23 one): no GPU_VENDOR.
        assert!(!script_facts(false, include_str!("testdata/play_amd_legacy.ps1")).gpu_vendor);
    }

    #[test]
    fn should_send_the_vendor_only_to_an_engine_that_takes_it() {
        let v18 = script_facts(true, V18_START);
        let v20 = script_facts(true, V20_START);
        // V1.8: exactly launcher 1.3.0's switches, whatever was chosen.
        assert!(vendor_switches(&v18, "NVIDIA", "dlss", "rtx40", true, true).is_empty());
        assert_eq!(vendor_switches(&v20, "AMD", "dlss", "rtx40", true, true), ["GPU_VENDOR=AMD"]);
        assert_eq!(vendor_switches(&v20, "NVIDIA", "", "rtx40", false, false), ["GPU_VENDOR=NVIDIA"]);
        assert_eq!(vendor_switches(&v20, "NVIDIA", "mfg", "rtx50", false, false), ["GPU_VENDOR=NVIDIA", "FRAME_GENERATION=4x"]);
        assert_eq!(vendor_switches(&v20, "NVIDIA", "fsr", "rtx30", true, true), ["GPU_VENDOR=NVIDIA", "FRAME_GENERATION=2x", "MFG_UNLOCKER=1"]);
        // The unlock needs the player's file, the script's key and an RTX 20/30.
        assert_eq!(vendor_switches(&v20, "NVIDIA", "", "rtx30", true, false), ["GPU_VENDOR=NVIDIA"]);
        assert_eq!(vendor_switches(&v20, "NVIDIA", "", "rtx40", true, true), ["GPU_VENDOR=NVIDIA"]);
        let no_key = ScriptFacts { mfg_unlocker: false, ..v20 };
        assert_eq!(vendor_switches(&no_key, "NVIDIA", "", "rtx30", true, true), ["GPU_VENDOR=NVIDIA"]);
        assert_eq!(effective_vendor("", "NVIDIA"), "NVIDIA");
        assert_eq!(effective_vendor("AMD", "NVIDIA"), "AMD");
        assert_eq!(effective_vendor("NVIDIA", "AMD"), "NVIDIA");
        assert_eq!(effective_vendor("", ""), "AMD");
    }

    #[test]
    fn should_set_the_play_choices_of_a_profile_when_the_version_takes_them() {
        let builtin = |id: &str| builtin_profiles().into_iter().find(|(b, _)| *b == id).unwrap().1;
        assert_eq!(builtin("quality").quality, "quality");
        assert_eq!(builtin("performance").quality, "performance");
        assert_eq!(builtin("rt-pretty").quality, "", "leaves the choice as it is");
        let start = Config { quality: "quality".into(), frame_generator: "xess".into(), hdr_off: true, ..Default::default() };
        // V1.7 and earlier: the Play page's choices are left as they are.
        let mut c = start.clone();
        apply_play_choices(&mut c, &builtin("performance"), false);
        assert_eq!((c.quality.as_str(), c.frame_generator.as_str(), c.hdr_off), ("quality", "xess", true));
        // V1.8: the profile's.
        apply_play_choices(&mut c, &builtin("performance"), true);
        assert_eq!((c.quality.as_str(), c.frame_generator.as_str(), c.hdr_off), ("performance", "fsr", false));
        // A profile saved by launcher 1.2 has none of them: the current choices stay.
        let old: Profile = serde_json::from_str(r#"{"settings":{},"texture_room":80,"ray_tracing":false}"#).unwrap();
        assert_eq!((old.quality.as_str(), old.frame_generator.as_str(), old.hdr_off), ("", "", None));
        let mut c = start.clone();
        apply_play_choices(&mut c, &old, true);
        assert_eq!((c.quality.as_str(), c.frame_generator.as_str(), c.hdr_off), ("quality", "xess", true));
        // A hand-edited value is not taken.
        let odd = Profile { quality: "ultra".into(), frame_generator: "dlss".into(), ..Default::default() };
        let mut c = start;
        apply_play_choices(&mut c, &odd, true);
        assert_eq!((c.quality.as_str(), c.frame_generator.as_str()), ("quality", "xess"));
    }

    #[test]
    fn should_take_a_game_folder_only_when_empty_unchanged_or_existing() {
        let here = std::env::temp_dir();
        assert!(game_dir_acceptable("", "C:\\old"));
        assert!(game_dir_acceptable("C:\\gone-away-folder-xyz", "C:\\gone-away-folder-xyz"));
        assert!(game_dir_acceptable(&here.display().to_string(), ""));
        assert!(!game_dir_acceptable("C:\\no-such-folder-victory-xyz", ""));
    }

    #[test]
    fn should_remove_a_partial_install_when_it_returns() {
        let root = std::env::temp_dir().join(format!("victory-partial-{}", std::process::id()));
        std::fs::create_dir_all(root.join("v9.9.9.staging").join("scripts")).unwrap();
        std::fs::write(root.join("v9.9.9.zip.part"), b"x").unwrap();
        drop(PartialInstall { zip: root.join("v9.9.9.zip.part"), staging: root.join("v9.9.9.staging") });
        assert!(!root.join("v9.9.9.zip.part").exists() && !root.join("v9.9.9.staging").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Each `STRINGS` table literal holds a key once: a second one silently wins over the first.
    #[test]
    fn should_have_each_i18n_key_once_per_table() {
        let script = include_str!("../../ui/app.js");
        let mut blocks: Vec<&str> = Vec::new();
        let head = script.split("const STRINGS = {").nth(1).expect("STRINGS");
        blocks.push(head.split("  en: {").next().unwrap());
        blocks.push(head.split("  en: {").nth(1).unwrap().split("\n};").next().unwrap());
        for part in script.split("Object.assign(STRINGS.").skip(1) {
            blocks.push(part.split("});").next().unwrap());
        }
        for block in blocks {
            let mut seen = std::collections::BTreeSet::new();
            for key in block.split('\'').collect::<Vec<_>>().windows(2).filter(|w| w[1].trim_start().starts_with(':')).map(|w| w[0]) {
                // A key is a whole quoted token directly before `:` that is not text itself.
                if key.contains(' ') || key.is_empty() {
                    continue;
                }
                assert!(seen.insert(key), "i18n key {key} twice in one table");
            }
        }
    }

    #[test]
    fn ray_tracing_wins_and_prepares_its_first_starts() {
        let script = include_str!("testdata/play_amd_legacy.ps1");
        assert!(experiments_of(script).contains(&RT_SET.to_string()));
        let tag = "v0.2.0-beta.12";
        let mut c = Config { skip_preparation: true, experiment: "cap-20".into(), ..Default::default() };
        // Off: the test mode and the saved preparation choice, as before.
        assert_eq!(mode_args(&c, tag, script), (vec!["-SkipPreparation".to_string(), "-Experiment".into(), "cap-20".into()], false));
        // On: rt-lite over the test mode, prepared on its first two starts of a version.
        c.ray_tracing = true;
        assert_eq!(mode_args(&c, tag, script), (vec!["-Experiment".to_string(), RT_SET.into()], true));
        c.rt_prepared.insert(tag.into(), 1);
        assert!(mode_args(&c, tag, script).1);
        c.rt_prepared.insert(tag.into(), RT_PREPARED_STARTS);
        assert_eq!(mode_args(&c, tag, script), (vec!["-SkipPreparation".to_string(), "-Experiment".into(), RT_SET.into()], false));
        // Another version prepares again.
        assert!(mode_args(&c, "v0.2.0-beta.13", script).1);
        // Without "skip preparation" every start prepares anyway.
        c.skip_preparation = false;
        assert_eq!(mode_args(&c, tag, script).0, ["-Experiment", RT_SET]);
        // A version without the set: no ray tracing, the test mode instead.
        let old = "[ValidateSet('none','cap-20')][string]$Experiment='none'";
        assert_eq!(mode_args(&c, "v0.2.0-beta.11", old), (vec!["-Experiment".to_string(), "cap-20".into()], false));
    }

    #[test]
    fn menu_values_match_the_legacy_launcher_script() {
        let script = include_str!("testdata/play_amd_legacy.ps1");
        for (key, values) in MENU_ALLOWED {
            assert!(script.contains(key), "{key} missing from PLAY_AMD.ps1");
            for v in values.iter().filter(|v| !v.is_empty()) {
                assert!(script.contains(&format!("'{v}'")), "{key}={v} not accepted by PLAY_AMD.ps1");
            }
        }
    }

    /// The launcher's fallback table matches the legacy fixture's `$menuAllowed`, key for key and value for value:
    /// what the page saves is what a start applies (the runtime's F1 menu is tied to the same
    /// block by `every_value_the_menu_saves_is_one_the_launcher_takes`).
    #[test]
    fn should_hold_the_scripts_table_when_the_launcher_is_built() {
        use std::collections::BTreeSet;
        let sets = |t: settings::Table| t.into_iter().map(|(k, v)| (k, v.into_iter().collect::<BTreeSet<_>>())).collect::<BTreeMap<_, _>>();
        let script = settings::table_of_script(include_str!("testdata/play_amd_legacy.ps1"));
        assert!(script.len() >= 20, "{script:?}");
        assert_eq!(sets(settings::table_of(MENU_ALLOWED)), sets(script));
    }

    /// The settings page has a control for every key of the table (the picture is on the Play
    /// page), and offers no value the table does not take.
    #[test]
    fn should_offer_every_setting_of_the_table_when_the_page_is_drawn() {
        let page = include_str!("../../ui/index.html");
        // Keys the page already has a control for, shown once the chosen version's script names them.
        let later = ["REZ_FPS_CAP"];
        let mut seen = Vec::new();
        for part in page.split("data-key=\"").skip(1) {
            let key = &part[..part.find('"').expect("a closed attribute")];
            seen.push(key.to_string());
            let Some((_, allowed)) = MENU_ALLOWED.iter().find(|(k, _)| *k == key) else {
                assert!(later.contains(&key), "{key} is not a setting");
                continue;
            };
            let control = &part[..part.find("</div>").or_else(|| part.find("</label>")).unwrap_or(part.len())];
            let values: Vec<&str> = if control.contains("data-on=\"") {
                let attr = |name: &str| control.split(&format!("{name}=\"")).nth(1).and_then(|r| r.split('"').next()).unwrap_or_default();
                // An "off" of several: the first one the version takes (`|` between them).
                std::iter::once(attr("data-on")).chain(attr("data-off").split('|')).collect()
            } else {
                control.split("<option value=\"").skip(1).filter_map(|r| r.split('"').next()).collect()
            };
            assert!(values.len() >= 2, "{key}: {values:?}");
            for v in values {
                assert!(allowed.contains(&v) || (key == "REZ_MOUSE_CAPTURE" && v == "0"), "{key}={v} is not in the table");
            }
        }
        assert!(page.contains("id=\"play-picture\""));
        for (key, _) in MENU_ALLOWED.iter().filter(|(k, _)| *k != "REZ_MENU_PICTURE") {
            assert!(seen.iter().any(|s| s == key), "{key} has no control on the settings page");
        }
        for key in later {
            assert!(seen.iter().any(|s| s == key), "{key} has no control on the settings page");
        }
    }

    #[test]
    fn a_start_after_the_launchers_preparation_does_not_prepare_again() {
        let rt = (vec!["-Experiment".to_string(), RT_SET.into()], true);
        assert_eq!(prepared_by_launcher(rt.clone(), false), rt);
        assert_eq!(prepared_by_launcher(rt, true), (vec!["-SkipPreparation".to_string(), "-Experiment".into(), RT_SET.into()], false));
        let skip = (vec!["-SkipPreparation".to_string()], false);
        assert_eq!(prepared_by_launcher(skip.clone(), true), skip);
    }

    #[test]
    fn the_start_mode_names_its_set() {
        let script = include_str!("testdata/play_amd_legacy.ps1");
        let mut c = Config::default();
        assert_eq!(start_mode(&c, script), "normal");
        c.experiment = "cap-20".into();
        assert_eq!(start_mode(&c, script), "cap-20");
        c.ray_tracing = true;
        assert_eq!(start_mode(&c, script), RT_SET);
        c.experiment = "no-such".into();
        c.ray_tracing = false;
        assert_eq!(start_mode(&c, script), "normal");
    }

    #[test]
    fn profiles_hold_values_the_settings_accept() {
        let ids: Vec<&str> = builtin_profiles().iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, ["quality", "performance", "rt-pretty"]);
        for (_, p) in builtin_profiles() {
            for (k, v) in &p.settings {
                assert!(PROFILE_KEYS.contains(&k.as_str()));
                assert!(MENU_ALLOWED.iter().any(|(key, vs)| key == k && vs.contains(&v.as_str())), "{k}={v}");
            }
            assert!((50..=97).contains(&p.texture_room));
        }
        assert!(builtin_profiles()[2].1.ray_tracing);
        let current = BTreeMap::from([("REZ_FPS_LINE".to_string(), "1".to_string()), ("REZ_MENU_PICTURE".to_string(), "series-x".to_string())]);
        let merged = merged_with(&current, &builtin_profiles()[1].1);
        assert_eq!(merged.get("REZ_FPS_LINE").map(String::as_str), Some("1"));
        assert_eq!(merged.get("REZ_MENU_PICTURE").map(String::as_str), Some("series-s-fsr"));
        assert!(valid_profile_name("Mi perfil"));
        for bad in ["", " x", "quality", "a\nb", &"x".repeat(33)] {
            assert!(!valid_profile_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn only_unfinished_downloads_are_partial() {
        assert!(partial_name("v0.2.0-beta.9.zip.part"));
        assert!(partial_name("v0.2.0-beta.9.staging"));
        assert!(!partial_name("v0.2.0-beta.9"));
        assert!(!partial_name("cache.staging"));
        assert!(!partial_name("..\\x.zip.part"));
    }

    #[test]
    fn old_logs_are_files_past_thirty_days() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-logs-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub.log")).unwrap();
        std::fs::write(dir.join("a-runtime.log"), b"abc").unwrap();
        std::fs::write(dir.join("shader.bin"), b"abc").unwrap();
        let now = std::time::SystemTime::now();
        assert!(old_logs(&dir, now).is_empty());
        let later = now + std::time::Duration::from_secs((OLD_LOG_DAYS + 1) * 86_400);
        let old = old_logs(&dir, later);
        assert_eq!(old.len(), 1);
        assert!(old[0].0.ends_with("a-runtime.log"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The clean-up never takes a log of the last week, whatever its limit becomes.
    #[test]
    fn should_keep_the_logs_of_the_last_seven_days_when_cleaning() {
        const _: () = assert!(OLD_LOG_DAYS >= 7);
        let dir = std::env::temp_dir().join(format!("victory-launcher-week-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a-runtime.log"), b"abc").unwrap();
        let in_a_week = std::time::SystemTime::now() + std::time::Duration::from_secs(7 * 86_400);
        assert!(old_logs(&dir, in_a_week).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A runtime log of `windows` world windows at `ms` a frame, last written `age` seconds ago.
    fn put_run(dir: &Path, name: &str, windows: u32, ms: f64, age: u64, launch: Option<&str>) {
        let mut text = String::from("\x1b[2m2026-12-05T10:00:00.000000Z\x1b[0m \x1b[32m INFO\x1b[0m x: started\n");
        for i in 0..windows {
            let (m, s) = (i * 5 / 60, i * 5 % 60);
            text += &format!("\x1b[2m2026-12-05T10:{m:02}:{s:02}.000000Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mvictory_gpu::host\x1b[0m: frame times: 100 frames, median {ms:.1} ms, p95 1, p99 1, longest 1; 0 over 100 ms,\n");
            text += &format!("\x1b[2m2026-12-05T10:{m:02}:{s:02}.000100Z\x1b[0m \x1b[32m INFO\x1b[0m x: 20.0 fps, 4000 draws/frame, dropped 0\n");
        }
        text += "\x1b[2m2026-12-05T10:59:00.000000Z\x1b[0m \x1b[31mERROR\x1b[0m x: failed\n";
        let path = dir.join(format!("{name}-runtime.log"));
        std::fs::write(&path, text).unwrap();
        let when = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
        if let Some(launch) = launch {
            std::fs::write(dir.join(format!("{name}-runtime.log.launch.json")), launch).unwrap();
        }
    }

    #[test]
    fn should_compare_the_newest_run_with_the_played_one_before_when_the_logs_are_read() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(last_runs(&dir), LastRun::default());
        let launch = r#"{"Picture":"series-s-fsr","Experiment":"b22h","Executable":"C:\\somewhere\\rez-engine.exe"}"#;
        put_run(&dir, "20261203-a", 12, 50.0, 3000, Some(launch));
        // A start that never drew the game: passed over as "the run before".
        put_run(&dir, "20261204-b", 0, 50.0, 2000, None);
        put_run(&dir, "20261205-c", 12, 40.0, 1000, Some(launch));
        // Not a runtime log.
        std::fs::write(dir.join("20261205-d-prepare.log"), "x").unwrap();
        let r = last_runs(&dir);
        let (last, previous, delta) = (r.last.unwrap(), r.previous.unwrap(), r.delta.unwrap());
        assert_eq!((last.summary.all_fps, last.summary.world_windows, last.summary.errors), (Some(25.0), 12, 1));
        assert_eq!((last.picture.as_str(), last.mode.as_str()), ("series-s-fsr", "b22h"));
        assert_eq!(last.summary.minutes, 0.9);
        assert_eq!(previous.summary.all_fps, Some(20.0));
        assert!(last.when > previous.when);
        assert_eq!((delta.all_fps, delta.errors, delta.verdict), (Some(5.0), 0, "better"));
        assert!(r.same_settings);
        // Only a run that was not played: shown as such, with nothing to compare.
        put_run(&dir, "20261205-e", 0, 50.0, 10, None);
        let r = last_runs(&dir);
        assert_eq!((r.last.as_ref().map(|l| l.summary.windows), r.delta.is_none(), r.same_settings), (Some(0), true, false));
        assert_eq!(r.previous.map(|p| p.summary.all_fps), Some(Some(25.0)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// This PC's own logs and checks (run with --ignored): they are read without failing.
    #[test]
    #[ignore]
    fn reads_this_pcs_last_run_and_checks() {
        let started = std::time::Instant::now();
        let r = last_runs(&runtime_logs_dir().unwrap());
        println!("last run in {:?}: {r:?}", started.elapsed());
        assert!(r.last.is_some());
        let private = local_app_data().unwrap().join("ReZ");
        println!("free: {:?} GiB, memory: {:?} MiB, driver: {:?}", pcinfo::free_gb(&private), pcinfo::memory_now(), pcinfo::driver_present());
        println!("orphan marks: {}", prepare::orphan_marks(&versions_dir().unwrap()));
        println!("clean items: {:?}", clean_items(&read_config().selected));
    }

    /// A direct contract with this tree's F10 catalog, not the retired F1 menu.
    /// The launcher intentionally exposes a subset of rows and values.
    #[test]
    fn launcher_f10_choices_exist_in_the_engine_catalog() {
        use super::engine_f10_contract::{SETTINGS, Vendor};

        let mut keys = std::collections::BTreeSet::new();
        for option in f10::F10_OPTIONS {
            assert!(keys.insert(option.key), "duplicate launcher row: {}", option.key);
            let setting = SETTINGS.iter().find(|s| s.key == option.key)
                .unwrap_or_else(|| panic!("missing engine row: {}", option.key));
            assert!(setting.in_menu(Vendor::Any) && !setting.read_only(),
                "not an editable F10 row: {}", option.key);
            for value in option.values {
                assert!(setting.choices.iter().any(|c| c.text.eq_ignore_ascii_case(value)),
                    "unknown value: {}={value}", option.key);
            }
        }
        assert!(!keys.is_empty());
    }

    /// "Recommended" on the settings page and the 16 GB preset are the same picture.
    #[test]
    fn should_reset_to_the_presets_defaults_when_recommended_is_pressed() {
        let script = include_str!("../../ui/app.js");
        let block = script.split("const RECOMMENDED = {").nth(1).and_then(|r| r.split("};").next()).expect("RECOMMENDED");
        for (key, value) in advice::DEFAULT_SETTINGS {
            assert!(block.contains(&format!("{key}: '{value}'")), "{key} is not '{value}' in the page's defaults");
        }
        assert_eq!(advice::DEFAULT_SETTINGS.iter().find(|(k, _)| *k == "REZ_MENU_PICTURE").map(|(_, v)| *v), Some(DEFAULT_PICTURE));
        assert_eq!(advice::DEFAULT_SETTINGS.iter().find(|(k, _)| *k == "REZ_MENU_FRAMEGEN").map(|(_, v)| *v), Some(DEFAULT_FRAMEGEN));
        assert!(script.contains(&format!("texture_room: {}, texture_reserve_mb: 3072", advice::DEFAULT_TEXTURE_ROOM)));
    }

    #[test]
    fn the_issue_link_is_the_repositorys_with_the_template() {
        let url = issue_url("## Version\n- v0.2.0-beta.15 (launcher 0.1.5)\n").unwrap();
        assert!(url.starts_with("https://github.com/NeNoModz/ReZ/issues/new?title="), "{url}");
        assert!(url.contains("title=%5Bperf%5D+v0.2.0-beta.15"), "{url}");
        assert!(issue_url(&"x".repeat(9000)).is_err());
    }

    /// Only preparations the script noted as completed count (a start closed while preparing does not).
    #[test]
    fn rt_preparations_count_when_completed() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-marker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("prepared-sets.txt");
        assert_eq!(completed_preparations(&marker, RT_SET), 0);
        std::fs::write(&marker, "\u{feff}rt-lite\r\nrt\r\nrt-lite\r\n").unwrap();
        assert_eq!(completed_preparations(&marker, RT_SET), 2);
        assert_eq!(completed_preparations(&marker, "rt"), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    const BETA23_SCRIPT: &str = include_str!("testdata/play_amd_beta23.ps1");
    /// The first beta.23 packages' script, before the engine's rename (LARP_ switches, larp-cache).
    const BETA23_EARLY_SCRIPT: &str = include_str!("testdata/play_amd_beta23_early.ps1");

    #[test]
    fn should_tell_a_beta23_package_by_its_number_or_its_folder_when_it_is_installed() {
        let old = include_str!("testdata/play_amd_legacy.ps1");
        // By number: beta.23 and every later version.
        for tag in ["v0.2.0-beta.23", "v0.2.0-beta.24", "v0.2.0-beta.23.1", "v0.2.0", "v0.3.0-beta.1"] {
            assert!(self_contained_by(tag, false, old), "{tag}");
        }
        // Earlier ones keep the tables and the launcher's preparation.
        for tag in ["v0.2.0-beta.22", "v0.2.0-beta.9", "v0.2.0-beta.22.9", "v0.1.0-alpha.1"] {
            assert!(!self_contained_by(tag, false, old), "{tag}");
        }
        // By the folder, whatever its name says: the replacement shaders beside the program, or its start script.
        assert!(self_contained_by("v0.2.0-beta.22", true, old));
        assert!(self_contained_by("v0.2.0-beta.22", false, BETA23_SCRIPT));
        assert!(self_contained_by("v0.2.0-beta.22", false, BETA23_EARLY_SCRIPT), "the engine's earlier switches");
        assert!(BETA23_SCRIPT.contains("REZ_DATA_DIR") && !BETA23_SCRIPT.contains("LARP_DATA_DIR"));
    }

    #[test]
    fn should_never_hold_a_start_when_a_background_preparation_runs() {
        let t = std::time::Instant::now();
        stop_background();
        assert!(t.elapsed().as_millis() < 100, "nothing running: no wait");
    }

    const V1_PLAY: &str = include_str!("testdata/play_amd_v1.ps1");
    const V1_PREPARE: &str = include_str!("testdata/prepare_amd_v1.ps1");

    #[test]
    fn should_treat_v1_releases_as_newer_and_self_contained_when_numbered_v1() {
        let old = include_str!("testdata/play_amd_legacy.ps1");
        for tag in ["v1.0.0", "v1.0.0-rc1", "v1.0.0-rc.1", "v1.0.1", "v1.1.0", "v2.0.0"] {
            assert!(valid_tag(tag), "{tag}");
            assert!(self_contained_by(tag, false, old), "{tag}");
            assert!(version_key(tag) > version_key("v0.2.0-beta.23"), "{tag}");
        }
        assert!(version_key("v1.0.0-rc1") < version_key("v1.0.0"));
        assert!(version_key("v1.0.0") < version_key("v1.0.1"));
        let mut tags = vec!["v1.0.1", "v0.2.0-beta.23", "v1.0.0", "v1.0.0-rc1", "v0.2.0-beta.9"];
        tags.sort_by_key(|t| version_key(t));
        assert_eq!(tags, ["v0.2.0-beta.9", "v0.2.0-beta.23", "v1.0.0-rc1", "v1.0.0", "v1.0.1"]);
    }

    #[test]
    fn should_play_and_prepare_the_v1_package_with_its_own_scripts() {
        assert!(self_contained_by("v1.0.0", false, V1_PLAY));
        assert!(V1_PLAY.contains("REZ_DATA_DIR") && V1_PLAY.contains("'rez-cache'"));
        assert!(V1_PLAY.contains("[string]$Console='series-x'"));
        assert_eq!(experiments_of(V1_PLAY), ["wave64", "threads-default"]);
        assert_eq!(picture_args("1080p-fsr", V1_PLAY)[..4], ["-Console", "series-x", "-Picture", "1080p-fsr"]);
        // V1's program prepares with `prepare` (not the old `preload`), through its script.
        assert!(V1_PREPARE.contains("-ArgumentList @('prepare')") && !V1_PREPARE.contains("'preload'"));
        assert!(V1_PREPARE.contains("Write-Host \"Preparing shaders and pipelines into $CacheDirectory (log: $log)\""));
        assert!(V1_PREPARE.contains("-RedirectStandardOutput ($log + '.stdout.log')"));
        assert!(V1_PREPARE.contains(r"'pipelines\created-pipelines.bin'"));
        let (script, exe, logs) = (Path::new(r"D:\v\scripts\PREPARE_AMD.ps1"), Path::new(r"D:\v\rez-engine.exe"), Path::new(r"D:\l"));
        assert_eq!(engineprep::script_args(script, exe, logs, "wave64", V1_PREPARE)[9..], ["-Experiment", "wave64"]);
        assert_eq!(engineprep::script_args(script, exe, logs, "normal", V1_PREPARE).len(), 9);
    }

    #[test]
    fn should_tell_a_package_apart_by_the_files_of_its_folder() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-b23-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = include_str!("testdata/play_amd_legacy.ps1");
        assert!(!self_contained("v0.2.0-beta.22", &dir, old));
        std::fs::create_dir_all(dir.join("shader-replace")).unwrap();
        assert!(self_contained("v0.2.0-beta.22", &dir, old));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn should_hand_on_the_beta23_switches_and_skip_the_intro_only_when_asked() {
        let parent = |k: &str| match k {
            "REZ_MIMALLOC" => Some("1".to_string()),
            "REZ_ANTILAG2" => Some("0".to_string()),
            "REZ_SKIP_INTRO" => Some("0".to_string()),
            "REZ_TITLE_USED_MB" => Some(String::new()),
            "REZ_SOMETHING_ELSE" => Some("1".to_string()),
            _ => None,
        };
        let get = |env: &[(String, String)], k: &str| env.iter().find(|(e, _)| e == k).map(|(_, v)| v.clone());
        // Off by default: the switches as the launcher's environment has them, nothing added.
        let off = own_start_env(false, parent);
        assert_eq!(off.len(), 3, "{off:?}");
        assert_eq!((get(&off, "REZ_MIMALLOC"), get(&off, "REZ_ANTILAG2"), get(&off, "REZ_SKIP_INTRO")), (Some("1".into()), Some("0".into()), Some("0".into())));
        assert_eq!(get(&off, "REZ_SOMETHING_ELSE"), None);
        // The player's choice wins.
        let on = own_start_env(true, parent);
        assert_eq!(on.iter().filter(|(k, _)| k == "REZ_SKIP_INTRO").count(), 1);
        assert_eq!(get(&on, "REZ_SKIP_INTRO"), Some("1".into()));
        assert_eq!(own_start_env(true, |_| None), [("REZ_SKIP_INTRO".to_string(), "1".to_string())]);
        assert!(!Config::default().skip_intro);
        // Historic beta23 scripts clear their original engine namespaces, not the
        // launcher's pass-through namespace. The old cleanup prefix is intentionally
        // preserved in the fixture rather than collapsed by the branding pass.
        assert!(BETA23_SCRIPT.contains("Get-ChildItem env:BOGDY_*"));
        assert!(BETA23_EARLY_SCRIPT.contains("Get-ChildItem env:LARP_*"));
        for script in [BETA23_SCRIPT, BETA23_EARLY_SCRIPT] {
            assert!(!script.contains("env:REZ_*") && !script.contains("'REZ_*'"));
        }
        for k in PASSED_THROUGH {
            assert!(!BETA23_SCRIPT.contains(&format!("Remove-Item env:{k}")), "{k} cleared by the beta23 script");
        }
    }

    #[test]
    fn should_not_hand_on_the_table_file_when_the_version_carries_its_own() {
        let found = Some(PathBuf::from(r"C:\x\bcpack-tables.bin"));
        assert_eq!(tables_for_start(true, found.clone()), None);
        assert_eq!(tables_for_start(false, found.clone()), found);
        assert_eq!(tables_for_start(false, None), None);
    }

    /// The V2.2 engine's own scripts (copied from the V2.2 engine source at 8e97f79, 2026-12-12).
    const V22_SCRIPT: &str = include_str!("testdata/play_amd_v22.ps1");
    const V22_PREPARE: &str = include_str!("testdata/prepare_amd_v22.ps1");
    const V22_ENV: &str = include_str!("testdata/env_amd_v22.ps1");

    #[test]
    fn shared_environment_enables_gpu_selection_and_prepare_matches_play() {
        let root = std::env::temp_dir().join(format!("launcher-env-{}", std::process::id())).join("v2.2.0-carreteras");
        let scripts = root.join("scripts");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("PLAY_AMD.ps1"), V22_SCRIPT).unwrap();
        std::fs::write(scripts.join("ENV_AMD.ps1"), V22_ENV).unwrap();
        let text = start_source(&root).unwrap();
        let f = script_facts(true, &text);
        assert!(f.gpu_vendor && f.launcher_switches && f.frame_generator_key && f.vehicle_auto_center);
        assert!(!f.amd_nitidez && f.texture_reserve_unused, "options without effect are hidden");
        for vendor in ["AMD", "NVIDIA"] {
            let config = Config { gpu_vendor: vendor.into(), ray_tracing: true, rt_chosen: true, ..Default::default() };
            let play = engine_env(&config, "v2.2.0-carreteras", &root, &text, true, &mut Vec::new());
            assert_eq!(play, prepare_env(&config, "v2.2.0-carreteras", &root));
            assert!(play[0].1.contains(&format!("GPU_VENDOR={vendor}")));
            assert!(play[0].1.contains("RT=hardware"));
            // Automatic VRAM: the old slider's value is not sent, to PLAY or to PREPARE.
            let old = Config { texture_room: 65, ..config.clone() };
            let env = prepare_env(&old, "v2.2.0-carreteras", &root);
            assert!(env.contains(&("REZ_TEXTURE_ROOM_PERCENT".to_string(), "80".to_string())), "{env:?}");
        }
        std::fs::remove_file(scripts.join("PLAY_AMD.ps1")).unwrap();
        std::fs::remove_file(scripts.join("ENV_AMD.ps1")).unwrap();
        let _ = std::fs::remove_dir(&scripts);
        let _ = std::fs::remove_dir(&root);
        let _ = std::fs::remove_dir(root.parent().unwrap());
    }

    #[test]
    fn should_turn_ray_tracing_off_only_when_the_player_chose_it() {
        let switches = |c: &Config| engine_env(c, "v2.2.0", Path::new("v2.2.0-none"), V22_SCRIPT, true, &mut Vec::new())[0].1.clone();
        assert!(!switches(&Config::default()).contains("RT="), "an upgrader's saved default");
        assert!(switches(&Config { rt_chosen: true, ..Default::default() }).contains("RT=off"));
        for (id, profile) in builtin_profiles() {
            assert_eq!(profile.rt_chosen, profile.ray_tracing, "{id}");
        }
    }

    #[test]
    fn should_fix_the_engine_value_of_each_play_page_choice() {
        let script = format!("{V22_SCRIPT}\n{V22_ENV}");
        let env = |c: &Config| engine_env(c, "v2.2.0", Path::new("v2.2.0-none"), &script, true, &mut Vec::new());
        let has = |e: &[(String, String)], k: &str, v: &str| e.contains(&(k.to_string(), v.to_string()));
        let amd = |frame_generator: &str, quality: &str| {
            env(&Config { gpu_vendor: "AMD".into(), frame_generator: frame_generator.into(), quality: quality.into(), ..Default::default() })
        };
        let unset = amd("", "");
        // The launcher's transport and safe default ownership are always present.
        // No renderer choice is fixed just by opening the page.
        let default_keys: std::collections::BTreeSet<_> = unset.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(default_keys, std::collections::BTreeSet::from([
            "REZ_LAUNCHER_SWITCHES", "REZ_NO_AUTO_DEPS", "REZ_TEXTURE_ROOM_PERCENT", "REZ_OWNED_ADDONS",
        ]), "{unset:?}");
        assert_eq!(unset.len(), default_keys.len(), "duplicate environment variable");
        assert!(has(&unset, "REZ_NO_AUTO_DEPS", "1"));
        assert!(has(&unset, "REZ_TEXTURE_ROOM_PERCENT", "80"));
        assert!(has(&unset, "REZ_OWNED_ADDONS", "0"));
        assert!(!unset[0].1.contains("FRAME_GENERATOR"));
        assert!(amd("fsr", "")[0].1.contains("FRAME_GENERATOR=fsr"));
        assert!(amd("xess", "")[0].1.contains("FRAME_GENERATOR=xess"));
        assert!(has(&amd("off", ""), "REZ_FRAME_GENERATION", "off"));
        assert!(has(&amd("", "performance"), "REZ_UPSCALER_SCALE", "0.5"));
        let nvidia = env(&Config { gpu_vendor: "NVIDIA".into(), nv_frame_generation: "off".into(), ..Default::default() });
        assert!(has(&nvidia, "REZ_FRAME_GENERATION", "off"), "{nvidia:?}");
    }

    #[test]
    fn should_give_prepare_the_same_engine_environment_as_play() {
        // Both V2.2 scripts take the engine environment from the one shared file, which reads the launcher's switches.
        assert!(V22_SCRIPT.contains("ENV_AMD.ps1") && V22_PREPARE.contains("ENV_AMD.ps1"));
        assert!(V22_ENV.contains("REZ_LAUNCHER_SWITCHES"));
        // The launcher builds that environment once ([`engine_env`]) for PLAY and PREPARE alike.
        let config = Config { hdr_off: true, quality: "quality".into(), ..Default::default() };
        let dir = Path::new("v2.2.0-none");
        let play = engine_env(&config, "v2.2.0", dir, V22_SCRIPT, true, &mut Vec::new());
        let prepare = engine_env(&config, "v2.2.0", dir, V22_SCRIPT, true, &mut Vec::new());
        assert_eq!(play, prepare);
        let switches = &play.iter().find(|(k, _)| k == "REZ_LAUNCHER_SWITCHES").unwrap().1;
        assert!(switches.contains("HDR=0") && !switches.contains("UPSCALER_SCALE"), "{switches}");
        assert!(play.contains(&("REZ_UPSCALER_SCALE".to_string(), "0.667".to_string())), "{play:?}");
        // PREPARE takes only its own arguments: the shared environment carries the choices.
        for p in ["$Executable", "$LogDirectory", "$Experiment"] {
            assert!(V22_PREPARE.contains(p), "{p}");
        }
    }

    #[test]
    fn should_start_v22_with_arguments_and_switches_its_script_takes() {
        // Every argument the launcher passes to a V2.2 start is a parameter of its script.
        for p in ["$GameDirectory", "$Executable", "$PerformanceProfile", "$TextureRoomPercent", "$TextureTargetReserveMB", "$NoConsole", "$SkipPreparation", "$Experiment"] {
            assert!(V22_SCRIPT.contains(p), "{p} missing from the V2.2 script");
        }
        // Every switch the launcher sends is one the script hands on, in a form it accepts.
        for key in ["XESS_FG", "FRAME_GENERATION", "HDR", "UPSCALER_SCALE", "VEHICLE_AUTO_CENTER", "REVERB_BYPASS", "GPU_VENDOR"] {
            assert!(V22_ENV.contains(&format!("'{key}'")), "{key} not taken by the V2.2 scripts (ENV_AMD.ps1)");
        }
        let switches = launcher_switches(&[("REZ_XESS_FG", "2")], true, "quality", true);
        for kv in switches.split(';') {
            let (_, v) = kv.split_once('=').unwrap();
            assert!(v.len() <= 8 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'), "{kv}");
        }
        assert!(V22_ENV.contains("REZ_LAUNCHER_SWITCHES"));
        assert!(V22_SCRIPT.contains("(V2.2)"), "this is the V2.2 script");
    }

    #[test]
    fn should_start_beta23_with_arguments_its_script_takes() {
        // Every argument the launcher passes must be a parameter of the beta23 script.
        for p in ["$GameDirectory", "$Executable", "$PerformanceProfile", "$TextureRoomPercent", "$TextureTargetReserveMB", "$NoConsole", "$SkipPreparation", "$Console", "$Picture", "$FsrFrameGeneration", "$FrameGenerationStartOff", "$FsrFallback", "$Experiment"] {
            assert!(BETA23_SCRIPT.contains(p), "{p} missing from the beta23 script");
        }
        assert_eq!(picture_args("series-s-fsr", BETA23_SCRIPT), ["-Console", "series-s", "-FsrFrameGeneration", "-FrameGenerationStartOff", "-FsrFallback"]);
        assert_eq!(picture_args("1080p-fsr", BETA23_SCRIPT)[..4], ["-Console", "series-x", "-Picture", "1080p-fsr"]);
        assert_eq!(experiments_of(BETA23_SCRIPT), ["wave64", "threads-default"]);
        // Its logs go where the launcher reads them, with the start's note beside each.
        assert!(BETA23_SCRIPT.contains(r"amd-preload-v1\logs") && BETA23_SCRIPT.contains("-runtime.log") && BETA23_SCRIPT.contains(".launch.json") && BETA23_SCRIPT.contains(".stdout.log"));
        assert!(BETA23_SCRIPT.contains("'rez-cache'"), "the pipeline cache the launcher reads");
        // It renames the cache of the engine's earlier name in place; the launcher falls back to that one until then.
        assert!(BETA23_SCRIPT.contains("('la' + 'rp-cache')") && BETA23_SCRIPT.contains("Rename-Item -LiteralPath $oldCache"));
        assert!(BETA23_EARLY_SCRIPT.contains("'larp-cache'"));
        // The earlier script took the same arguments.
        assert_eq!(experiments_of(BETA23_EARLY_SCRIPT), experiments_of(BETA23_SCRIPT));
    }

    #[test]
    fn should_start_beta23_in_series_x_without_fsr_when_no_picture_was_chosen_for_it() {
        // Whatever the F1 menu of the earlier betas holds, beta23 starts in the engine's Series X.
        for menu in [None, Some(""), Some("series-s-fsr"), Some("1080p-fsr")] {
            assert_eq!(start_picture(true, "", menu), "series-x", "{menu:?}");
        }
        let args = picture_args(&start_picture(true, "", Some("series-s-fsr")), BETA23_SCRIPT);
        assert_eq!(args, ["-Console", "series-x"]);
        assert!(!args.iter().any(|a| a.starts_with("-Fsr") || a == "-FrameGenerationStartOff" || a == "-Picture"));
        // The script's own default is the same console.
        assert!(BETA23_SCRIPT.contains("[string]$Console='series-x'"));
    }

    #[test]
    fn should_start_beta23_with_the_picture_chosen_for_it() {
        assert_eq!(start_picture(true, "series-s", Some("series-x")), "series-s");
        assert_eq!(picture_args(&start_picture(true, "series-s-fsr", None), BETA23_SCRIPT)[..3], ["-Console", "series-s", "-FsrFrameGeneration"]);
    }

    #[test]
    fn should_keep_the_old_default_picture_for_beta22_and_earlier() {
        assert_eq!(start_picture(false, "series-x", None), DEFAULT_PICTURE);
        assert_eq!(start_picture(false, "series-x", Some("")), DEFAULT_PICTURE);
        assert_eq!(start_picture(false, "", Some("native-1440p")), "native-1440p");
        assert_eq!(DEFAULT_PICTURE, "series-s-fsr");
    }

    #[test]
    fn should_accept_only_known_pictures_for_beta23() {
        for p in ["series-x", "series-s", "series-s-fsr", "1080p-fsr", "native-1440p", "1080p-to-1440p"] {
            assert!(known_picture(p), "{p}");
        }
        for p in ["", "8k", "Series-X", "series-x "] {
            assert!(!known_picture(p), "{p:?}");
        }
    }

    #[test]
    fn should_read_an_old_config_without_a_beta23_picture_as_not_chosen() {
        let c: Config = serde_json::from_str(r#"{"selected":"v0.2.0-beta.22","defaults_round":1}"#).unwrap();
        assert!(c.own_picture.is_empty());
    }

    #[test]
    fn should_read_a_beta23_sessions_fps_from_its_log() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-b23-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The engine's log target since its rename (rez_gpu), and before it (larp_gpu) in the same log.
        let line = |s: u32| format!("2026-12-05T21:00:{s:02}.000000Z  INFO {}_gpu::host: frame times: 300 frames, median 33.3 ms, p95 40.0, p99 45.0, longest 60.0; 2 over 50 ms, 0 over 100 ms,\n", if s % 10 == 0 { "bogdy" } else { "larp" });
        let log = dir.join("20261205-210000-000-abcdef12-runtime.log");
        std::fs::write(&log, "2026-12-05T21:00:00.000000Z  INFO bogdy: started\n").unwrap();
        std::fs::write(dir.join("20261205-210000-000-abcdef12-runtime.log.stdout.log"), (0..12).map(|i| line(i * 5)).collect::<String>()).unwrap();
        std::fs::write(dir.join("20261205-210000-000-abcdef12-runtime.log.launch.json"), "\u{feff}{\"Engine\":\"bogdy\",\"Console\":\"series-s\",\"Picture\":\"series-s\",\"Experiment\":\"none\"}").unwrap();
        let run = last_runs(&dir);
        let last = run.last.expect("the run");
        assert_eq!(last.summary.windows, 12);
        assert_eq!((last.picture.as_str(), last.mode.as_str()), ("series-s", "normal"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn should_show_a_start_as_failed_only_when_it_ended_with_an_error_before_it_played() {
        let s = std::time::Duration::from_secs;
        assert!(failed_early(Some(1), s(3), false));
        assert!(failed_early(Some(-1_073_741_515), s(600), false), "a missing DLL during the first start's pipelines");
        assert!(failed_early(Some(1), s(20), true), "a few frames, then the error");
        assert!(!failed_early(Some(0), s(3), false));
        assert!(!failed_early(Some(1), s(1800), true), "closed after a session");
        assert_eq!(exit_why(Some(0xC000_0135_u32 as i32)), "dll");
        assert_eq!(exit_why(Some(0xC000_0005_u32 as i32)), "crash");
        assert_eq!(exit_why(Some(1)), "error");
        assert_eq!(exit_why(None), "other");
    }

    #[test]
    fn should_keep_the_last_plain_lines_of_what_a_failed_start_wrote() {
        let text = "\x1b[2m2026\x1b[0m \x1b[31mERROR\x1b[0m one\r\n\r\n   \ntwo\nthree\n";
        assert_eq!(tail_lines(text, 2), ["two", "three"]);
        assert_eq!(tail_lines(text, 10), ["2026 ERROR one", "two", "three"]);
        assert_eq!(tail_lines(&"y".repeat(1000), 1)[0].len(), 400);
        let dir = std::env::temp_dir().join(format!("victory-launcher-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let since = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
        let err = dir.join("errors.txt");
        std::fs::write(&err, "game_scarlett_master.exe is not in C:\\nowhere\n").unwrap();
        // No log yet: the script's own words only.
        let parts = failure_parts(Some(&err), &dir, since);
        assert_eq!(parts.len(), 1);
        assert_eq!((parts[0].source, parts[0].lines[0].as_str()), ("script", "game_scarlett_master.exe is not in C:\\nowhere"));
        std::fs::write(dir.join("a-runtime.log"), "x\n".repeat(100) + "the end\n").unwrap();
        std::fs::write(dir.join("a-runtime.log.stdout.log"), "").unwrap();
        let parts = failure_parts(None, &dir, since);
        assert_eq!(parts.iter().map(|p| p.source).collect::<Vec<_>>(), ["log"]);
        assert_eq!(parts[0].lines.len(), TAIL_LINES);
        assert_eq!(parts[0].lines.last().map(String::as_str), Some("the end"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod local_release_tests {
    #[test]
    fn portable_release_dir_and_explicit_override() {
        let exe = Path::new("portable").join("ReZ-Launcher.exe");
        let sibling = Path::new("portable").join("local-releases");
        assert_eq!(release_dir(None, Some(&exe)), Some(sibling.clone()));
        assert_eq!(release_dir(Some("".into()), Some(&exe)), Some(sibling));
        let explicit = PathBuf::from("other-packages");
        assert_eq!(release_dir(Some(explicit.clone().into_os_string()), Some(&exe)), Some(explicit));
        assert_eq!(release_dir(None, None), None);
    }

    #[test]
    fn installed_only_versions_are_listed_without_duplicate_local_rows() {
        let local = ReleaseInfo {
            tag: "v2.4.0-test4".into(), name: "Local package".into(), prerelease: true,
            published: String::new(), notes: String::new(), url: String::new(),
            zip_size: 123, installable: true, installed: false,
        };
        let installed = ["v2.4.0-test4".into(), "v2.4.0-test4".into(), "v2.4.0".into()];
        let found = merge_installed_releases(vec![local], &installed);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].tag, "v2.4.0");
        assert!(found[0].installed && !found[0].installable && found[0].url.is_empty());
        assert!(found[1].installed && found[1].installable && found[1].zip_size == 123);
        assert_eq!(merge_installed_releases(Vec::new(), &installed).len(), 2);
    }

    #[test]
    fn lists_local_test_zips_with_their_sha256() {
        let dir = std::env::temp_dir().join(format!("vbl-local-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("v2.4.0-test4.zip"), b"zip").unwrap();
        assert!(local_release_infos_in(&dir, &[]).is_empty(), "a zip without .sha256 is not listed");
        std::fs::write(dir.join("v2.4.0-test4.zip.sha256"), format!("{}  v2.4.0-test4.zip", "a".repeat(64))).unwrap();
        let found = local_release_infos_in(&dir, &["v2.4.0-test4".to_string()]);
        assert_eq!(found.len(), 1);
        assert!(found[0].installable && found[0].prerelease && found[0].installed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn should_know_the_v24_tags_with_test_and_rc_suffixes() {
        for tag in ["v2.4.0", "v2.4.0-test3", "v2.4.0-rc.1", "v2.4.1"] {
            assert!(valid_tag(tag) && providers::is_v22_or_later(tag) && providers::is_v24_or_later(tag), "{tag}");
        }
        assert!(!providers::is_v24_or_later("v2.3.0") && !providers::is_v24_or_later("v2.2.0-test1"));
        // A test comes before its release and after the version before.
        let mut tags = vec!["v2.4.0", "v2.4.0-rc.1", "v2.3.0", "v2.4.0-test3", "v2.4.0-test10"];
        tags.sort_by_key(|t| version_key(t));
        assert_eq!(tags, ["v2.3.0", "v2.4.0-rc.1", "v2.4.0-test3", "v2.4.0-test10", "v2.4.0"]);
    }

    #[test]
    fn should_take_a_local_test_zip_only_with_its_sha256() {
        let dir = std::env::temp_dir().join(format!("victory-localrel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(local_release_in(&dir, "v2.2.0"), Ok(None), "no zip: the normal download");
        std::fs::write(dir.join("v2.2.0.zip"), b"zip").unwrap();
        assert!(local_release_in(&dir, "v2.2.0").is_err(), "a zip without .sha256 is refused");
        std::fs::write(dir.join("v2.2.0.zip.sha256"), "nothex  v2.2.0.zip").unwrap();
        assert!(local_release_in(&dir, "v2.2.0").is_err());
        let sha = "AB".repeat(32);
        std::fs::write(dir.join("v2.2.0.zip.sha256"), format!("{sha}  v2.2.0.zip\n")).unwrap();
        assert_eq!(local_release_in(&dir, "v2.2.0"), Ok(Some((dir.join("v2.2.0.zip"), sha.to_ascii_lowercase()))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod picture_mode_tests {
    use super::*;

    const V23: &str = "# REZ_LAUNCHER_SWITCHES REZ-PICTURE-MODES REZ_DATA_DIR";

    fn start(script: &str, picture: &str) -> (Vec<(String, String)>, Vec<String>) {
        let config = Config { own_picture: picture.into(), ..Config::default() };
        let mut args = Vec::new();
        let env = engine_env(&config, "v2.3.0", Path::new("v2.3.0"), script, true, &mut args);
        (env, args)
    }

    fn mode_of(env: &[(String, String)]) -> Option<&str> {
        env.iter().find(|(k, _)| k == "REZ_PICTURE_MODE").map(|(_, v)| v.as_str())
    }

    #[test]
    fn should_send_each_mode_with_its_console_to_play_and_prepare() {
        let (_, modes) = MENU_ALLOWED.iter().find(|(k, _)| *k == "REZ_MENU_PICTURE").unwrap();
        for picture in *modes {
            let (env, args) = start(V23, picture);
            assert_eq!(mode_of(&env), Some(*picture));
            let console = if picture.starts_with("series-s") { "series-s" } else { "series-x" };
            assert_eq!(args, ["-Console", console], "{picture}");
        }
    }

    #[test]
    fn should_leave_the_picture_to_the_game_when_none_is_chosen_or_the_version_has_no_modes() {
        for (script, picture) in [(V23, ""), ("# REZ_LAUNCHER_SWITCHES", "series-s")] {
            let (env, args) = start(script, picture);
            assert_eq!(mode_of(&env), None);
            assert!(!args.iter().any(|a| a == "-Console"));
        }
    }

    #[test]
    fn should_ask_a_new_preparation_when_the_picture_mode_changes() {
        let c = Config::default();
        let mark = |picture| engine_mark(&c, "normal", &start(V23, picture).0, "d");
        assert_ne!(mark("series-s"), mark("native-1440p"));
    }
}

#[cfg(test)]
mod ultrawide_tests {
    use super::*;

    const V24_START: &str = "$x = $env:REZ_LAUNCHER_SWITCHES\nif ($k -in @('HDR')) {}\nelseif ($k -eq 'ULTRAWIDE' -and $v -cmatch '^(on|off)$') {}\n";

    fn sent(ultrawide: &str, script: &str, vendor: &str) -> String {
        let config = Config { ultrawide: ultrawide.into(), ..Config::default() };
        let (mut args, mut switches) = (Vec::new(), String::from("HDR=1"));
        v20_play_options(&config, &script_facts(true, script), vendor, &mut args, &mut switches);
        switches
    }

    #[test]
    fn should_send_ultrawide_only_on_or_off_to_a_start_that_takes_it() {
        for vendor in ["AMD", "NVIDIA"] {
            assert_eq!(sent("on", V24_START, vendor), "HDR=1;ULTRAWIDE=on");
            assert_eq!(sent("off", V24_START, vendor), "HDR=1;ULTRAWIDE=off");
            assert_eq!(sent("", V24_START, vendor), "HDR=1", "Auto leaves it to the F10 menu");
        }
        assert_eq!(sent("on", "$x = $env:REZ_LAUNCHER_SWITCHES", "AMD"), "HDR=1", "an older version");
    }

    #[test]
    fn should_not_ask_a_new_preparation_for_ultrawide() {
        let mark = |switches: &str| {
            let env = vec![("REZ_LAUNCHER_SWITCHES".to_string(), switches.to_string())];
            engine_mark(&Config::default(), "normal", &env, "driver")
        };
        assert_eq!(mark("HDR=1"), mark("HDR=1;ULTRAWIDE=on"));
        assert_ne!(mark("HDR=1"), mark("HDR=0"));
    }
}

#[cfg(test)]
mod f10_start_tests {
    use super::*;

    const V24_START: &str = "# REZ_DATA_DIR REZ_F10_START REZ-PICTURE-MODES\nif ($env:REZ_LAUNCHER_SWITCHES) {}\n";
    const V23_START: &str = "# REZ_DATA_DIR REZ-PICTURE-MODES\nif ($env:REZ_LAUNCHER_SWITCHES) {}\n";

    fn env(config: &Config, script: &str) -> Vec<(String, String)> {
        engine_env(config, "v2.4.0", Path::new("nowhere"), script, true, &mut Vec::new())
    }

    fn value<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
        env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    fn config(f10: &[(&str, &str)]) -> Config {
        Config { f10: f10.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect(), ..Config::default() }
    }

    #[test]
    fn owned_addons_requires_an_explicit_choice_and_is_not_a_renderer_setting() {
        let existing: Config = serde_json::from_str("{}").unwrap();
        assert!(!existing.owned_addons);
        let opted_in = Config { owned_addons: true, ..Config::default() };
        let persisted: Config = serde_json::from_str(&serde_json::to_string(&opted_in).unwrap()).unwrap();
        assert!(persisted.owned_addons);
        let off = env(&existing, V24_START);
        let on = env(&persisted, V24_START);
        assert_eq!(value(&off, "REZ_OWNED_ADDONS"), Some("0"));
        assert_eq!(value(&on, "REZ_OWNED_ADDONS"), Some("1"));
        assert!(value(&on, "REZ_F10_START").is_none());
        assert_eq!(engine_mark(&existing, "normal", &off, "d"), engine_mark(&persisted, "normal", &on, "d"));
    }

    #[test]
    fn should_send_nothing_new_while_every_option_is_as_in_the_game_menu() {
        assert_eq!(env(&Config::default(), V24_START), env(&Config::default(), V23_START));
    }

    #[test]
    fn should_send_the_chosen_options_only_to_a_version_that_takes_them() {
        let c = config(&[("resolution", "3440x1440"), ("motion_blur", "off"), ("upscaler", "xess")]);
        let start = env(&c, V24_START);
        assert_eq!(value(&start, "REZ_F10_START"), Some("upscaler=xess;motion_blur=off"));
        assert!(value(&start, "REZ_LAUNCHER_SWITCHES").unwrap().contains("RESOLUTION=3440x1440"));
        assert_eq!(env(&c, V23_START), env(&Config::default(), V23_START));
    }

    #[test]
    fn should_ask_a_new_preparation_only_for_options_it_is_made_of() {
        let mark = |f10: &[(&str, &str)]| engine_mark(&config(f10), "normal", &env(&config(f10), V24_START), "d");
        assert_eq!(mark(&[]), mark(&[("motion_blur", "off"), ("gamma", "17")]));
        assert_ne!(mark(&[]), mark(&[("vignette", "off")]));
        assert_ne!(mark(&[]), mark(&[("resolution", "1920x1080")]));
    }

    #[test]
    fn should_let_a_chosen_upscaler_mode_win_over_the_image_quality() {
        let mut c = config(&[]);
        c.quality = "performance".into();
        assert_eq!(value(&env(&c, V24_START), "REZ_UPSCALER_SCALE"), Some("0.5"));
        c.f10.insert("upscaler_mode".into(), "native".into());
        assert_eq!(value(&env(&c, V24_START), "REZ_UPSCALER_SCALE"), None);
    }

    #[test]
    fn should_send_hdr_always_on_by_name() {
        let c = Config { hdr_on: true, ..Config::default() };
        assert!(value(&env(&c, V24_START), "REZ_LAUNCHER_SWITCHES").unwrap().split(';').any(|s| s == "HDR=1"));
        let off = Config { hdr_on: true, hdr_off: true, ..Config::default() };
        let switches = env(&off, V24_START);
        let switches = value(&switches, "REZ_LAUNCHER_SWITCHES").unwrap();
        assert!(switches.contains("HDR=0") && !switches.contains("HDR=1"), "{switches}");
    }
}

#[cfg(test)]
mod experimental_tests {
    use super::*;
    #[test]
    fn baseline_and_selected_experiments_are_explicit_and_allowlisted() {
        let empty = experimental_env(&BTreeMap::new());
        assert_eq!(empty.len(), EXPERIMENTAL_SWITCHES.len() + 1);
        assert!(empty.iter().all(|(_, value)| value == "0"));
        let selected = BTreeMap::from([("REZ_COMMAND_PACK".into(), true), ("UNTRUSTED".into(), true)]);
        let env = experimental_env(&selected);
        assert_eq!(env.iter().filter(|(_, v)| v == "1").count(), 1);
        assert!(env.iter().any(|(k,v)| k == "REZ_COMMAND_PACK" && v == "1"));
        assert!(!env.iter().any(|(k,_)| k == "UNTRUSTED"));
        let config: Config = serde_json::from_str("{}").unwrap();
        assert!(config.experimental.is_empty());
    }
}

#[cfg(test)]
mod portable_package_tests {
    use super::*;
    #[test]
    fn portable_marker_selects_exact_bundled_versions_directory() {
        let root = std::env::temp_dir().join(format!("rez-portable-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("ReZ-Launcher.exe");
        assert!(portable_versions(&exe).is_none());
        std::fs::write(root.join("REZ-PORTABLE.txt"), "v2.4.0-complete.1").unwrap();
        assert_eq!(portable_versions(&exe), Some(root.join("versions")));
        assert!(valid_tag("v2.4.0-complete.1"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn real_sibling_engine_selects_portable_versions_without_a_marker() {
        let root = std::env::temp_dir().join(format!("rez-portable-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let version = root.join("versions/v2.4.0-complete.1");
        std::fs::create_dir_all(version.join("mods")).unwrap();
        let exe = root.join("ReZ-Launcher.exe");
        assert!(portable_versions(&exe).is_none(), "an empty folder is not an engine");
        std::fs::write(version.join("rez-engine.exe"), b"engine").unwrap();
        let versions = portable_versions(&exe).expect("discover the actual sibling engine");
        let zip = version.join("mods/BogdyMenu-1.0.0-rez.3-victory.zip");
        std::fs::write(&zip, b"reference zip").unwrap();
        std::fs::write(zip.with_file_name("BogdyMenu-1.0.0-rez.3-victory.zip.sha256"), b"checked during installation").unwrap();
        assert_eq!(menus::bundled_zip(&[versions.join("v2.4.0-complete.1")]), Some(zip));
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod bundled_memory_tests {
    use super::*;
    #[test]
    fn bundled_scripts_accept_card_target_and_kept_texture_values() {
        let script = format!("{}\n{}", include_str!("../../../scripts/PLAY_AMD.ps1"), include_str!("../../../scripts/ENV_AMD.ps1"));
        let reach = memory::reach(&script);
        assert!(reach.card_target && reach.card_budget && reach.kept_mips);
        let (switches, env) = memory::plan(reach, 16384, Some(88), 2048, 0, 0);
        assert!(switches.contains(&"VRAM_TARGET_PCT=88".to_string()));
        assert!(!switches.iter().any(|s| s.starts_with("CARD_BUDGET_MB=")), "do not apply the percentage twice");
        assert!(env.contains(&("REZ_KEPT_MIPS_MB", "2048".to_string())));
        assert!(script.contains("$env:REZ_CARD_BUDGET_MB = $v"));
        assert!(script.contains("'--card-budget'"));
        let saved = Config { texture_room: 88, vram_manual: true, kept_mips_mb: 2048, ..Config::default() };
        let restored: Config = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(restored.kept_mips_mb, 2048);
        assert_eq!(memory::manual_vram_pct(restored.vram_manual, restored.texture_room), Some(88));
    }
}
