// SPDX-License-Identifier: GPL-3.0-or-later
//! The optional story-mode mod menu: **Off** (default) or **ReZ Menu** (MIT).
//! A second, older menu source is kept only so a choice made with earlier launchers can still be taken out
//! of the game; it is not offered. Credits: NOTICE.md.
//! Both are ViceHook plugins with the same keys, so only one is ever in the game.
//!
//! The engine package carries the menu zip and its SHA-256 sidecar. The launcher checks the zip (at most
//! [`MAX_ZIP`]), and unpacks the zip's `mods\` folder (and its `licenses\`) into
//! `%LOCALAPPDATA%\ReZ\mods\menu-<id>`. The engine reads `.asi`/`.dll` from `<program>\mods`, so each
//! start copies the chosen menu into the version's own `mods` folder and takes the other one out (its
//! libraries, and its data folder back into the launcher's copy so the player's settings and bookmarks stay).
//! A marker file per menu says what a start copied: a player's own mods are never touched.
//!
//! For a local test of ReZ Menu before it has a release, `REZ_REZ_MENU_ZIP` may name a zip on this
//! PC; its `<zip>.sha256` file (first word: the SHA-256) must match, as a published digest would.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MAX_ZIP: u64 = 64 << 20;
const RECORD: &str = "menus.json";
/// The record of launcher 0.4.x, when Kerosene was the only menu (files right in the store).
const OLD_RECORD: &str = "kerosene.json";
pub const OFF: &str = "off";
pub const LOCAL_ZIP_ENV: &str = "REZ_REZ_MENU_ZIP";

/// Where a menu comes from and what it puts in `mods`.
#[derive(Debug)]
pub struct Source {
    pub id: &'static str,
    pub name: &'static str,
    asset_prefix: &'static str,
    asset_suffix: &'static str,
    /// Its data folder beside the libraries (settings, lists, themes).
    data: &'static str,
    /// The libraries the engine loads.
    libraries: [&'static str; 2],
    /// What a start copied into a version's `mods` folder.
    copied: &'static str,
    /// The launcher writes `menu_key` into its settings (Kerosene: it doesn't know our engine's keys).
    menu_key: &'static str,
    set_menu_key: bool,
    pub licence: &'static str,
}

pub const KEROSENE: Source = Source {
    id: "kerosene",
    name: "Kerosene",
    asset_prefix: "Kerosene-",
    asset_suffix: "-victory-darner.zip",
    data: "Kerosene",
    libraries: ["Kerosene.asi", "ViceHook.dll"],
    copied: ".victory-launcher-kerosene.txt",
    menu_key: "F2",
    set_menu_key: true,
    licence: "MIT",
};

pub const REZ: Source = Source {
    id: "bogdy",
    name: "ReZ Menu",
    asset_prefix: "BogdyMenu-",
    asset_suffix: "-victory.zip",
    data: "BogdyMenu",
    libraries: ["BogdyMenu.asi", "ViceHook.dll"],
    copied: ".victory-launcher-rez-menu.txt",
    // ReZ Menu knows the ReZ-AMD engine itself (F2 menu, F6, F4, F11): its settings are left alone.
    menu_key: "F2",
    set_menu_key: false,
    licence: "MIT",
};

pub const SOURCES: [&Source; 2] = [&KEROSENE, &REZ];

pub fn source(id: &str) -> Option<&'static Source> {
    SOURCES.iter().copied().find(|s| s.id == id)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub tag: String,
    pub asset: String,
    pub sha256: String,
}

/// `menus.json`: the choice (per player, for every version) and what is installed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Menus {
    pub choice: String,
    #[serde(default)]
    pub installed: BTreeMap<String, Record>,
}

impl Default for Menus {
    fn default() -> Self {
        Menus { choice: OFF.into(), installed: BTreeMap::new() }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct MenuState {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
    pub tag: String,
    pub sha256: String,
    pub menu_key: &'static str,
    pub licence: &'static str,
    /// Version of a zip a game version brought (empty: none): ready to install, offline too.
    pub bundled: String,
    pub update_available: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct State {
    /// "off", "kerosene" or "bogdy".
    pub choice: String,
    pub menus: Vec<MenuState>,
    pub dir: String,
    /// A local test zip is set for ReZ Menu (`REZ_REZ_MENU_ZIP`).
    pub local_test: bool,
}

pub fn store() -> Result<PathBuf, String> {
    Ok(crate::local_app_data()?.join("ReZ").join("mods"))
}

/// `<store>\menu-<id>`: never the name of a data folder (`Kerosene`), which Windows would take for the same.
fn menu_dir(store: &Path, s: &Source) -> PathBuf {
    store.join(format!("menu-{}", s.id))
}

fn read_menus(store: &Path) -> Menus {
    std::fs::read_to_string(store.join(RECORD)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_menus(store: &Path, m: &Menus) -> Result<(), String> {
    std::fs::create_dir_all(store).map_err(|e| e.to_string())?;
    crate::write_atomic(&store.join(RECORD), serde_json::to_string_pretty(m).map_err(|e| e.to_string())?.as_bytes())
}

fn installed_in(dir: &Path, s: &Source) -> bool {
    s.libraries.iter().all(|f| dir.join(f).is_file())
}

/// Launcher 0.4.x kept Kerosene's files right in the store with `kerosene.json`: moved into
/// `<store>\menu-kerosene` once, its on/off becoming the choice.
fn migrate(store: &Path) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Old {
        #[serde(default)]
        tag: String,
        #[serde(default)]
        asset: String,
        #[serde(default)]
        sha256: String,
        #[serde(default)]
        enabled: bool,
    }
    let old_path = store.join(OLD_RECORD);
    if !old_path.is_file() || store.join(RECORD).is_file() {
        return Ok(());
    }
    let old: Option<Old> = std::fs::read_to_string(&old_path).ok().and_then(|t| serde_json::from_str(&t).ok());
    let dir = menu_dir(store, &KEROSENE);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for f in KEROSENE.libraries.iter().chain([KEROSENE.data].iter()) {
        let from = store.join(f);
        if from.exists() {
            std::fs::rename(&from, dir.join(f)).map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    let mut m = Menus::default();
    if let Some(old) = old {
        if installed_in(&dir, &KEROSENE) {
            m.installed.insert(KEROSENE.id.into(), Record { tag: old.tag, asset: old.asset, sha256: old.sha256 });
            if old.enabled {
                m.choice = KEROSENE.id.into();
            }
        }
    }
    write_menus(store, &m)?;
    let _ = std::fs::remove_file(old_path);
    Ok(())
}

fn state_in(store: &Path) -> State {
    let m = read_menus(store);
    let menus = SOURCES
        .iter()
        .map(|s| {
            let r = m.installed.get(s.id).cloned().unwrap_or_default();
            let installed = installed_in(&menu_dir(store, s), s) && m.installed.contains_key(s.id);
            MenuState { id: s.id, name: s.name, installed, tag: r.tag, sha256: r.sha256, menu_key: s.menu_key, licence: s.licence, bundled: String::new(), update_available: false }
        })
        .collect::<Vec<_>>();
    // A choice whose menu is gone counts as off.
    let choice = if menus.iter().any(|x| x.id == m.choice && x.installed) { m.choice } else { OFF.to_string() };
    State { choice, menus, dir: store.display().to_string(), local_test: local_zip().is_some() }
}

pub fn state(version_dirs: &[PathBuf]) -> Result<State, String> {
    let store = store()?;
    migrate(&store)?;
    Ok(with_bundled(state_in(&store), bundled_zip(version_dirs).as_deref()))
}

/// `settings.ini` with `menu_key` set to `key`, the player's other lines kept.
fn with_menu_key(text: &str, key: &str) -> String {
    let mut out: Vec<String> = text
        .lines()
        .filter(|l| !l.trim_start().to_ascii_lowercase().starts_with("menu_key"))
        .map(str::to_string)
        .collect();
    out.push(format!("menu_key={key}"));
    out.join("\r\n") + "\r\n"
}

fn set_menu_key(dir: &Path, s: &Source) -> Result<(), String> {
    let ini = dir.join(s.data).join("settings.ini");
    let old = std::fs::read_to_string(&ini).unwrap_or_default();
    std::fs::create_dir_all(dir.join(s.data)).map_err(|e| e.to_string())?;
    std::fs::write(&ini, with_menu_key(&old, s.menu_key)).map_err(|e| e.to_string())
}

/// Unpacks the zip's `mods\` folder into `dir`, and its `licenses\` into `dir\licenses` (nothing else; no path
/// outside `dir`). The player's `settings.ini` stays over an update.
fn unpack(bytes: &[u8], dir: &Path, s: &Source) -> Result<usize, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut files = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(path) = entry.enclosed_name() else { continue };
        let to = if let Ok(rest) = path.strip_prefix("mods") {
            if rest.as_os_str().is_empty() {
                continue;
            }
            if rest == Path::new(s.data).join("settings.ini") && dir.join(rest).is_file() {
                continue;
            }
            dir.join(rest)
        } else if let Ok(rest) = path.strip_prefix("licenses") {
            if rest.as_os_str().is_empty() {
                continue;
            }
            dir.join("licenses").join(rest)
        } else {
            continue;
        };
        if entry.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&to).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        files += 1;
    }
    if !installed_in(dir, s) {
        return Err(format!("the {} zip lacks {}", s.name, s.libraries.join(" or ")));
    }
    Ok(files)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(bytes))
}

/// `REZ_REZ_MENU_ZIP`, when it names a zip on this PC.
fn local_zip() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os(LOCAL_ZIP_ENV)?);
    (p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && p.is_file()).then_some(p)
}

/// A local test zip and the SHA-256 its `.sha256` file names; checked like a download.
fn read_local(zip: &Path) -> Result<(Vec<u8>, String), String> {
    let len = std::fs::metadata(zip).map_err(|e| e.to_string())?.len();
    if len > MAX_ZIP {
        return Err("the local ReZ Menu zip is too big".into());
    }
    let want = std::fs::read_to_string(sidecar(zip)).map_err(|_| "the local zip has no .sha256 file beside it".to_string())?;
    let want = want.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    if want.len() != 64 || !want.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the local zip's .sha256 file holds no SHA-256".into());
    }
    let bytes = std::fs::read(zip).map_err(|e| e.to_string())?;
    let got = sha256_hex(&bytes);
    if got != want {
        return Err(format!("SHA-256 mismatch: {got} instead of {want}"));
    }
    Ok((bytes, got))
}

/// Puts checked zip bytes in the menu's folder, records it and chooses it.
fn install_bytes(store: &Path, s: &Source, bytes: &[u8], rec: Record) -> Result<State, String> {
    let dir = menu_dir(store, s);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    unpack(bytes, &dir, s)?;
    if s.set_menu_key {
        set_menu_key(&dir, s)?;
    }
    let mut m = read_menus(store);
    m.installed.insert(s.id.into(), rec);
    m.choice = s.id.into();
    write_menus(store, &m)?;
    Ok(state_in(store))
}

/// Numbers of a version such as `v0.1.0-beta` or `0.1.0` (padded, so `0.1` equals `0.1.0`).
fn ver_nums(v: &str) -> Vec<u64> {
    let core = v.trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or_default();
    let mut n: Vec<u64> = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    n.resize(n.len().max(4), 0);
    n
}

fn newer(a: &str, b: &str) -> bool {
    menu_version(a) > menu_version(b)
}

/// REZ patch releases extend the bundled upstream version. Treat `-rez.3` as
/// revision 3 of that version, above the unpatched bundle (revision 0). Keep the
/// numeric core first, so a REZ revision never outranks a newer upstream version.
fn menu_version(v: &str) -> (Vec<u64>, u64) {
    let revision = v.split_once("-rez.")
        .and_then(|(_, r)| r.split('+').next()?.parse::<u64>().ok())
        .unwrap_or(0);
    (ver_nums(v), revision)
}

/// The version in a menu zip's file name (`BogdyMenu-0.1.0-victory.zip` -> `0.1.0`).
fn zip_version(name: &str, s: &Source) -> String {
    name.strip_prefix(s.asset_prefix).and_then(|n| n.strip_suffix(s.asset_suffix)).unwrap_or_default().to_string()
}

fn sidecar(zip: &Path) -> PathBuf {
    let mut side = zip.as_os_str().to_owned();
    side.push(".sha256");
    PathBuf::from(side)
}

/// The ReZ Menu zip that came with a game version: `<version>\mods\BogdyMenu-*-victory.zip` with its
/// `.sha256` beside it. The newest one of all the installed versions.
pub fn bundled_zip(version_dirs: &[PathBuf]) -> Option<PathBuf> {
    let s = &REZ;
    let mut best: Option<((Vec<u64>, u64), PathBuf)> = None;
    for dir in version_dirs {
        let Ok(rd) = std::fs::read_dir(dir.join("mods")) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if !(name.starts_with(s.asset_prefix) && name.ends_with(s.asset_suffix) && p.is_file() && sidecar(&p).is_file()) {
                continue;
            }
            let v = menu_version(&zip_version(&name, s));
            if best.as_ref().is_none_or(|(b, _)| v >= *b) {
                best = Some((v, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// The state with what a game version brought: ReZ Menu "ready to install" when it is not in yet.
fn with_bundled(mut st: State, bundled: Option<&Path>) -> State {
    if let Some(zip) = bundled {
        let v = zip_version(&zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), &REZ);
        if let Some(m) = st.menus.iter_mut().find(|m| m.id == REZ.id) {
            m.update_available = m.installed && newer(&v, &m.tag);
            m.bundled = v;
        }
    }
    st
}

/// Install a verified menu from the engine package, preserving newer installed versions.
fn install_core(store: &Path, s: &Source, bundled: Option<&Path>) -> Result<State, String> {
    let menus = read_menus(store);
    let current = menus.installed.get(s.id).filter(|_| installed_in(&menu_dir(store, s), s));
    let Some(zip) = bundled else {
        return current.map(|_| state_in(store)).ok_or_else(|| "Use the menu bundled with V2.4.0".into());
    };
    let name = zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let ver = zip_version(&name, s);
    if current.is_some_and(|r| !newer(&ver, &r.tag)) {
        return Ok(state_in(store));
    }
    let (bytes, sha256) = read_local(zip).map_err(|e| format!("bundled {}: {e}", s.name))?;
    install_bytes(store, s, &bytes, Record { tag: format!("v{ver}"), asset: name, sha256 })
}

pub async fn install(_client: &reqwest::Client, id: &str, version_dirs: &[PathBuf]) -> Result<State, String> {
    if id != REZ.id {
        return Err("Only the bundled ReZ Menu is supported".into());
    }
    let store = store()?;
    migrate(&store)?;
    if let Some(zip) = local_zip() {
        let (bytes, sha256) = read_local(&zip)?;
        let asset = zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return install_bytes(&store, &REZ, &bytes, Record { tag: "local-test".into(), asset, sha256 });
    }
    let bundled = bundled_zip(version_dirs);
    let st = install_core(&store, &REZ, bundled.as_deref())?;
    Ok(with_bundled(st, bundled.as_deref()))
}

/// Whether no menu was ever installed (the player never chose one, nor turned one off after it).
pub fn never_installed() -> bool {
    store().is_ok_and(|s| read_menus(&s).installed.is_empty())
}

/// The choice to put back after an automatic update: `None` when no menu was ever installed, so a
/// first install turns it on.
pub fn choice_before_update() -> Option<String> {
    let m = read_menus(&store().ok()?);
    (!m.installed.is_empty()).then_some(m.choice)
}

/// The oldest ReZ Menu that works with the V2.2 engine.
pub const MIN_V22_BOGDY: &str = "0.3.1";

/// Whether an installed ReZ Menu record (`v0.3.0`, `local-test`) is older than V2.2 needs.
/// A local test zip counts as new enough: the tester chose it.
/// V2.4 ships ReZ Menu 1.0.0 (its `mods\` folder): a menu older than that, copied over it at every start,
/// would take it back, so installing V2.4 updates it first.
pub const MIN_V24_BOGDY: &str = "1.0.0";

fn too_old_for(tag: &str, game_tag: &str) -> bool {
    let min = if crate::providers::is_v24_or_later(game_tag) { MIN_V24_BOGDY } else { MIN_V22_BOGDY };
    tag != "local-test" && ver_nums(tag.trim_start_matches('v')) < ver_nums(min)
}

/// Whether ReZ Menu is installed in the launcher but older than the version `game_tag` being installed needs
/// (then it is updated from the zip a version brought, and [`install_core`] never goes backwards).
pub fn rez_too_old_for(game_tag: &str) -> bool {
    store().is_ok_and(|s| read_menus(&s).installed.get(REZ.id).is_some_and(|r| too_old_for(&r.tag, game_tag)))
}

/// "off" or an installed menu.
pub fn choose(choice: &str, version_dirs: &[PathBuf]) -> Result<State, String> {
    let store = store()?;
    migrate(&store)?;
    Ok(with_bundled(choose_in(&store, choice)?, bundled_zip(version_dirs).as_deref()))
}

fn choose_in(store: &Path, choice: &str) -> Result<State, String> {
    let mut m = read_menus(store);
    if choice != OFF {
        let s = source(choice).ok_or("unknown menu")?;
        if !(m.installed.contains_key(s.id) && installed_in(&menu_dir(store, s), s)) {
            return Err(format!("{} is not installed", s.name));
        }
    }
    m.choice = choice.into();
    write_menus(store, &m)?;
    Ok(state_in(store))
}

/// Removes a menu from the launcher's folder and from every version it was copied into.
pub fn uninstall(id: &str, version_dirs: &[PathBuf]) -> Result<State, String> {
    let s = source(id).ok_or("unknown menu")?;
    let store = store()?;
    migrate(&store)?;
    Ok(with_bundled(uninstall_in(&store, s, version_dirs)?, bundled_zip(version_dirs).as_deref()))
}

fn uninstall_in(store: &Path, s: &Source, version_dirs: &[PathBuf]) -> Result<State, String> {
    for dir in version_dirs {
        remove_from(dir, s, None)?;
    }
    let dir = menu_dir(store, s);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    let mut m = read_menus(store);
    m.installed.remove(s.id);
    if m.choice == s.id {
        m.choice = OFF.into();
    }
    write_menus(store, &m)?;
    Ok(state_in(store))
}

/// Takes a copied menu out of a version's `mods` folder: its libraries, its data folder (first copied back
/// into `keep`, the launcher's copy, when given) and its marker. Only what a start copied (the marker).
fn remove_from(version_dir: &Path, s: &Source, keep: Option<&Path>) -> Result<(), String> {
    let mods = version_dir.join("mods");
    if !mods.join(s.copied).is_file() {
        return Ok(());
    }
    for f in s.libraries {
        let p = mods.join(f);
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    let data = mods.join(s.data);
    if data.is_dir() {
        if let Some(keep) = keep.filter(|k| k.is_dir()) {
            copy_tree(&data, &keep.join(s.data), false).map_err(|e| e.to_string())?;
        }
        std::fs::remove_dir_all(&data).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(mods.join(s.copied));
    Ok(())
}

fn copy_tree(from: &Path, to: &Path, keep_settings: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst, keep_settings)?;
        } else if !(keep_settings && dst.is_file() && e.file_name().eq_ignore_ascii_case("settings.ini")) {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Before a start: the other menu out of `<version>\mods` (its data kept in the launcher's copy), then the
/// chosen one in. Off: both out.
pub fn sync_into(store: &Path, version_dir: &Path) -> Result<(), String> {
    migrate(store)?;
    let st = state_in(store);
    let chosen = source(&st.choice);
    for s in SOURCES {
        if chosen.is_none_or(|c| c.id != s.id) {
            remove_from(version_dir, s, Some(&menu_dir(store, s)))?;
        }
    }
    let Some(s) = chosen else { return root_hook(version_dir, None) };
    let dir = menu_dir(store, s);
    let mods = version_dir.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    for f in s.libraries {
        std::fs::copy(dir.join(f), mods.join(f)).map_err(|e| e.to_string())?;
    }
    if dir.join(s.data).is_dir() {
        copy_tree(&dir.join(s.data), &mods.join(s.data), true).map_err(|e| e.to_string())?;
    }
    std::fs::write(mods.join(s.copied), s.libraries.join("\r\n")).map_err(|e| e.to_string())?;
    root_hook(version_dir, Some(&mods.join(HOOK)))
}

const HOOK: &str = "ViceHook.dll";
/// The marker of a `ViceHook.dll` a start put beside the program (never a player's own).
const ROOT_HOOK_MARK: &str = "ViceHook.dll.victory-copied";

/// V2.2 on (the bogdy engine loads plugins through `ViceHook.dll` beside its program): the menu's
/// hook copied there too, and taken out again when the menu is off. Only a copy this launcher made
/// (its marker) is ever replaced or removed; earlier versions are left as they are.
fn root_hook(version_dir: &Path, from: Option<&Path>) -> Result<(), String> {
    let tag = version_dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if !crate::providers::is_v22_or_later(tag) {
        return Ok(());
    }
    let (dst, mark) = (version_dir.join(HOOK), version_dir.join(ROOT_HOOK_MARK));
    let ours = mark.is_file() || !dst.exists();
    match from.filter(|f| f.is_file()) {
        Some(src) if ours => {
            std::fs::copy(src, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
            std::fs::write(&mark, b"copied by the launcher with the F2 menu").map_err(|e| e.to_string())
        }
        Some(_) => Ok(()),
        None => {
            if mark.is_file() {
                let _ = std::fs::remove_file(&dst);
                let _ = std::fs::remove_file(&mark);
            }
            Ok(())
        }
    }
}

/// The folder with a menu's licence texts (from its zip), for "View licences".
pub fn licences_dir(id: &str) -> Result<PathBuf, String> {
    let s = source(id).ok_or("unknown menu")?;
    let dir = menu_dir(&store()?, s).join("licenses");
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(format!("{} is not installed", s.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-launcher-menus-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn rec() -> Record {
        Record { tag: "v1".into(), asset: "a.zip".into(), sha256: "00".repeat(32) }
    }

    fn put(store: &Path, s: &Source) {
        let dir = menu_dir(store, s);
        std::fs::create_dir_all(dir.join(s.data)).unwrap();
        for f in s.libraries {
            std::fs::write(dir.join(f), format!("{}:{f}", s.id)).unwrap();
        }
        std::fs::write(dir.join(s.data).join("settings.ini"), "x=1").unwrap();
        let mut m = read_menus(store);
        m.installed.insert(s.id.into(), rec());
        write_menus(store, &m).unwrap();
    }

    #[test]
    fn should_set_menu_key_f2_and_keep_the_other_lines() {
        assert_eq!(with_menu_key("", "F2"), "menu_key=F2\r\n");
        assert_eq!(with_menu_key("theme_file=a\nmenu_key = F7\nghost_key=F9", "F2"), "theme_file=a\r\nghost_key=F9\r\nmenu_key=F2\r\n");
    }

    #[test]
    fn should_unpack_only_mods_and_licenses_and_refuse_paths_outside() {
        let dir = scratch("unpack");
        let bytes = zip_of(&[
            ("INSTALL.txt", b"x"),
            ("mods/BogdyMenu.asi", b"asi"),
            ("mods/ViceHook.dll", b"dll"),
            ("mods/BogdyMenu/peds.txt", b"p"),
            ("licenses/ViceHook-LICENSE.txt", b"l"),
            ("mods/../../evil.txt", b"e"),
        ]);
        assert_eq!(unpack(&bytes, &dir, &REZ).unwrap(), 4);
        assert!(!dir.join("INSTALL.txt").exists());
        assert!(!dir.parent().unwrap().join("evil.txt").exists());
        assert_eq!(std::fs::read(dir.join("BogdyMenu").join("peds.txt")).unwrap(), b"p");
        assert_eq!(std::fs::read(dir.join("licenses").join("ViceHook-LICENSE.txt")).unwrap(), b"l");
        assert!(unpack(&zip_of(&[("mods/Kerosene.asi", b"a"), ("mods/ViceHook.dll", b"d")]), &scratch("wrong"), &REZ).is_err(), "a Kerosene zip");
        // An update keeps the player's settings.
        std::fs::write(dir.join("BogdyMenu").join("settings.ini"), "mine").unwrap();
        unpack(&zip_of(&[("mods/BogdyMenu.asi", b"a"), ("mods/ViceHook.dll", b"d"), ("mods/BogdyMenu/settings.ini", b"new")]), &dir, &REZ).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("BogdyMenu").join("settings.ini")).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn should_install_from_checked_bytes_and_choose_that_menu() {
        let store = scratch("install");
        let bytes = zip_of(&[("mods/Kerosene.asi", b"a"), ("mods/ViceHook.dll", b"d"), ("mods/Kerosene/peds.txt", b"p")]);
        let st = install_bytes(&store, &KEROSENE, &bytes, rec()).unwrap();
        assert_eq!(st.choice, "kerosene");
        assert!(st.menus.iter().find(|m| m.id == "kerosene").unwrap().installed);
        assert!(!st.menus.iter().find(|m| m.id == "bogdy").unwrap().installed);
        assert_eq!(std::fs::read_to_string(menu_dir(&store, &KEROSENE).join("Kerosene").join("settings.ini")).unwrap(), "menu_key=F2\r\n");
        assert!(choose_in(&store, "bogdy").is_err(), "not installed");
        assert_eq!(choose_in(&store, OFF).unwrap().choice, OFF);
        let _ = std::fs::remove_dir_all(store);
    }

    #[test]
    fn should_read_a_local_test_zip_only_with_a_matching_sha256_file() {
        let dir = scratch("local");
        let zip = dir.join("BogdyMenu-0.1.0-victory.zip");
        let bytes = zip_of(&[("mods/BogdyMenu.asi", b"a"), ("mods/ViceHook.dll", b"d")]);
        std::fs::write(&zip, &bytes).unwrap();
        assert!(read_local(&zip).is_err(), "no .sha256 beside it");
        std::fs::write(dir.join("BogdyMenu-0.1.0-victory.zip.sha256"), format!("{}  BogdyMenu-0.1.0-victory.zip", "ab".repeat(32))).unwrap();
        assert!(read_local(&zip).unwrap_err().contains("mismatch"));
        std::fs::write(dir.join("BogdyMenu-0.1.0-victory.zip.sha256"), sha256_hex(&bytes).to_uppercase()).unwrap();
        let (got, sha) = read_local(&zip).unwrap();
        assert_eq!((got, sha), (bytes.clone(), sha256_hex(&bytes)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn should_copy_only_the_chosen_menu_and_take_the_other_out_keeping_its_settings() {
        let (store, version) = (scratch("store"), scratch("version"));
        put(&store, &KEROSENE);
        put(&store, &REZ);
        let mods = version.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("Other.asi"), "o").unwrap();
        // Off by default: nothing copied, the player's own mods never touched.
        sync_into(&store, &version).unwrap();
        assert!(!mods.join("Kerosene.asi").exists() && !mods.join("BogdyMenu.asi").exists());
        choose_in(&store, "kerosene").unwrap();
        sync_into(&store, &version).unwrap();
        assert!(mods.join("Kerosene.asi").is_file() && mods.join("Kerosene").join("settings.ini").is_file());
        assert_eq!(std::fs::read_to_string(mods.join("ViceHook.dll")).unwrap(), "kerosene:ViceHook.dll");
        // The player's settings in the version (written in game) stay over the next start.
        std::fs::write(mods.join("Kerosene").join("settings.ini"), "played").unwrap();
        sync_into(&store, &version).unwrap();
        assert_eq!(std::fs::read_to_string(mods.join("Kerosene").join("settings.ini")).unwrap(), "played");
        // Switch to ReZ Menu: Kerosene's files leave the version, its settings go back to the launcher's copy.
        choose_in(&store, "bogdy").unwrap();
        sync_into(&store, &version).unwrap();
        assert!(!mods.join("Kerosene.asi").exists() && !mods.join("Kerosene").exists() && !mods.join(KEROSENE.copied).exists());
        assert_eq!(std::fs::read_to_string(menu_dir(&store, &KEROSENE).join("Kerosene").join("settings.ini")).unwrap(), "played");
        assert!(mods.join("BogdyMenu.asi").is_file() && mods.join(REZ.copied).is_file());
        assert_eq!(std::fs::read_to_string(mods.join("ViceHook.dll")).unwrap(), "bogdy:ViceHook.dll");
        // Off: both out, the player's own mod still there.
        choose_in(&store, OFF).unwrap();
        sync_into(&store, &version).unwrap();
        for f in ["Kerosene.asi", "BogdyMenu.asi", "ViceHook.dll"] {
            assert!(!mods.join(f).exists(), "{f}");
        }
        assert!(mods.join("Other.asi").is_file());
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(version);
    }

    #[test]
    fn should_move_a_launcher_040_kerosene_install_into_its_folder_and_keep_it_on() {
        let store = scratch("migrate");
        for f in KEROSENE.libraries {
            std::fs::write(store.join(f), f).unwrap();
        }
        std::fs::create_dir_all(store.join("Kerosene")).unwrap();
        std::fs::write(store.join("Kerosene").join("settings.ini"), "menu_key=F2").unwrap();
        std::fs::write(store.join(OLD_RECORD), r#"{"tag":"v0.8.1-alpha","asset":"k.zip","sha256":"ab","enabled":true}"#).unwrap();
        migrate(&store).unwrap();
        assert!(!store.join(OLD_RECORD).exists() && !store.join("Kerosene.asi").exists());
        let st = state_in(&store);
        assert_eq!(st.choice, "kerosene");
        let k = st.menus.iter().find(|m| m.id == "kerosene").unwrap();
        assert!(k.installed && k.tag == "v0.8.1-alpha");
        assert!(menu_dir(&store, &KEROSENE).join("Kerosene").join("settings.ini").is_file());
        // Twice is harmless.
        migrate(&store).unwrap();
        assert_eq!(state_in(&store).choice, "kerosene");
        let _ = std::fs::remove_dir_all(store);
    }

    #[test]
    fn should_uninstall_one_menu_from_the_store_and_every_version_and_fall_back_to_off() {
        let (store, version) = (scratch("un-store"), scratch("un-version"));
        put(&store, &REZ);
        choose_in(&store, "bogdy").unwrap();
        sync_into(&store, &version).unwrap();
        let st = uninstall_in(&store, &REZ, &[version.clone()]).unwrap();
        assert_eq!(st.choice, OFF);
        assert!(!menu_dir(&store, &REZ).exists());
        assert!(!version.join("mods").join("BogdyMenu.asi").exists() && !version.join("mods").join("BogdyMenu").exists());
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(version);
    }

    /// A game version folder whose `mods` holds `BogdyMenu-<ver>-victory.zip` (+ `.sha256` when `sha` is given).
    fn version_with_zip(name: &str, ver: &str, sha: Option<&str>) -> (PathBuf, PathBuf) {
        let version = scratch(name);
        let mods = version.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let bytes = zip_of(&[("mods/BogdyMenu.asi", format!("asi{ver}").as_bytes()), ("mods/ViceHook.dll", b"d")]);
        let zip = mods.join(format!("BogdyMenu-{ver}-victory.zip"));
        std::fs::write(&zip, &bytes).unwrap();
        if let Some(sha) = sha {
            let want = if sha == "good" { sha256_hex(&bytes) } else { sha.to_string() };
            std::fs::write(sidecar(&zip), format!("{want}  x.zip")).unwrap();
        }
        (version, zip)
    }

    #[test]
    fn should_pick_the_newest_bundled_zip_only_with_its_sha256_file() {
        let (a, _) = version_with_zip("bundle-a", "0.1.0", Some("good"));
        let (b, zb) = version_with_zip("bundle-b", "0.2.0", Some("good"));
        let (c, _) = version_with_zip("bundle-c", "0.9.0", None);
        assert_eq!(bundled_zip(&[a.clone(), b.clone(), c.clone()]), Some(zb));
        assert_eq!(bundled_zip(&[c.clone()]), None, "no .sha256, no bundled menu");
        assert_eq!(bundled_zip(&[]), None);
        for d in [a, b, c] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn should_install_the_bundled_zip_offline_and_keep_the_choice_off_until_chosen() {
        let store = scratch("bundle-store");
        let (v, zip) = version_with_zip("bundle-off", "0.1.0", Some("good"));
        let st = with_bundled(state_in(&store), Some(&zip));
        let bogdy = st.menus.iter().find(|m| m.id == "bogdy").unwrap();
        assert!(!bogdy.installed && bogdy.bundled == "0.1.0", "ready to install");
        assert_eq!(st.choice, OFF, "never on by itself");
        let st = install_core(&store, &REZ, Some(&zip)).unwrap();
        let bogdy = st.menus.iter().find(|m| m.id == "bogdy").unwrap();
        assert!(bogdy.installed && bogdy.tag == "v0.1.0");
        assert_eq!(std::fs::read_to_string(menu_dir(&store, &REZ).join("BogdyMenu.asi")).unwrap(), "asi0.1.0");
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(v);
    }

    #[test]
    fn should_reject_a_bundled_zip_with_a_bad_sha256() {
        let store = scratch("bundle-bad");
        let (v, zip) = version_with_zip("bundle-badsha", "0.1.0", Some(&"ab".repeat(32)));
        let error = install_core(&store, &REZ, Some(&zip)).unwrap_err();
        assert!(error.contains("SHA-256 mismatch"), "{error}");
        assert!(!installed_in(&menu_dir(&store, &REZ), &REZ));
        let _ = std::fs::remove_dir_all(store);
        let _ = std::fs::remove_dir_all(v);
    }

    #[test]
    fn should_only_upgrade_from_bundled_zips() {
        let store = scratch("bundle-upd");
        assert!(install_core(&store, &REZ, None).is_err());
        let (a, old) = version_with_zip("bundle-upd-a", "0.1.0", Some("good"));
        let (b, new) = version_with_zip("bundle-upd-b", "1.0.0", Some("good"));
        install_core(&store, &REZ, Some(&old)).unwrap();
        install_core(&store, &REZ, Some(&new)).unwrap();
        install_core(&store, &REZ, Some(&old)).unwrap();
        let st = install_core(&store, &REZ, None).unwrap();
        assert_eq!(st.menus.iter().find(|m| m.id == "bogdy").unwrap().tag, "v1.0.0");
        assert_eq!(std::fs::read_to_string(menu_dir(&store, &REZ).join("BogdyMenu.asi")).unwrap(), "asi1.0.0");
        assert!(newer("v0.10.0", "0.9.9") && !newer("0.1", "0.1.0"));
        for dir in [store, a, b] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn should_install_rez_revisions_and_keep_them_across_starts() {
        let store = scratch("rez-revisions");
        let (base, base_zip) = version_with_zip("rez-base", "1.0.0", Some("good"));
        let (first, first_zip) = version_with_zip("rez-first", "1.0.0-rez.1", Some("good"));
        let (third, third_zip) = version_with_zip("rez-third", "1.0.0-rez.3", Some("good"));
        install_core(&store, &REZ, Some(&base_zip)).unwrap();
        install_core(&store, &REZ, Some(&first_zip)).unwrap();
        assert_eq!(read_menus(&store).installed[REZ.id].tag, "v1.0.0-rez.1");
        install_core(&store, &REZ, Some(&third_zip)).unwrap();
        assert_eq!(read_menus(&store).installed[REZ.id].tag, "v1.0.0-rez.3");
        for old in [&base_zip, &first_zip] {
            install_core(&store, &REZ, Some(old)).unwrap();
        }
        assert_eq!(read_menus(&store).installed[REZ.id].tag, "v1.0.0-rez.3");
        let expected = b"asi1.0.0-rez.3";
        sync_into(&store, &base).unwrap();
        assert_eq!(std::fs::read(base.join("mods/BogdyMenu.asi")).unwrap(), expected);
        // The same patched binary is copied from the cache on the next launch.
        std::fs::write(base.join("mods/BogdyMenu.asi"), b"old").unwrap();
        sync_into(&store, &base).unwrap();
        assert_eq!(std::fs::read(base.join("mods/BogdyMenu.asi")).unwrap(), expected);
        for dirs in [vec![third.clone(), first.clone(), base.clone()], vec![base.clone(), first.clone(), third.clone()]] {
            assert_eq!(bundled_zip(&dirs), Some(third_zip.clone()));
        }
        for dir in [store, base, first, third] { let _ = std::fs::remove_dir_all(dir); }
    }

    #[test]
    #[ignore = "requires the real REZ Menu package downloaded by the repair workflow"]
    fn should_upgrade_to_the_packaged_rez4_menu() {
        let root = PathBuf::from(std::env::var_os("REZ_MENU_TEST_PACKAGE").expect("path to extracted launcher bundle"));
        let store = scratch("rez4-real-store");
        let version = scratch("rez4-real-version").join("v2.4.0-complete.1");
        let mods = version.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let name = "BogdyMenu-1.0.0-rez.4-victory.zip";
        for file in [name.into(), format!("{name}.sha256")] {
            std::fs::copy(root.join("mods").join(&file), mods.join(&file)).unwrap();
        }
        let (previous, zip) = version_with_zip("rez4-previous", "1.0.0-rez.3", Some("good"));
        install_core(&store, &REZ, Some(&zip)).unwrap();
        let cache_data = menu_dir(&store, &REZ).join("BogdyMenu");
        std::fs::create_dir_all(&cache_data).unwrap();
        std::fs::write(cache_data.join("settings.ini"), b"[menu]\naccent=2\n").unwrap();

        let latest = bundled_zip(&[version.clone(), previous.clone()]).unwrap();
        assert_eq!(latest, mods.join(name));
        let before = with_bundled(state_in(&store), Some(&latest));
        let row = |s: State| s.menus.into_iter().find(|m| m.id == REZ.id).unwrap();
        assert!(row(before).update_available);
        let after = install_core(&store, &REZ, Some(&latest)).unwrap();
        let installed = row(with_bundled(after, Some(&latest)));
        assert_eq!(installed.tag, "v1.0.0-rez.4");
        assert!(!installed.update_available);
        let expected = std::fs::read(menu_dir(&store, &REZ).join("BogdyMenu.asi")).unwrap();
        assert!(expected.starts_with(b"MZ"));
        assert!(expected.windows(b"1.0.0-rez.4".len()).any(|w| w == b"1.0.0-rez.4"));

        sync_into(&store, &version).unwrap();
        assert_eq!(std::fs::read(mods.join("BogdyMenu/settings.ini")).unwrap(), b"[menu]\naccent=2\n");
        std::fs::write(mods.join("BogdyMenu.asi"), b"old").unwrap();
        sync_into(&store, &version).unwrap();
        assert_eq!(std::fs::read(mods.join("BogdyMenu.asi")).unwrap(), expected);
        let _ = std::fs::remove_dir_all(version.parent().unwrap());
        for dir in [store, previous] { let _ = std::fs::remove_dir_all(dir); }
    }

    #[test]
    fn should_order_rez_revisions_numerically_within_the_upstream_version() {
        assert!(newer("1.0.0-rez.1", "v1.0.0"));
        assert!(newer("v1.0.0-rez.10", "1.0.0-rez.9"));
        assert!(!newer("1.0.0-rez.2", "v1.0.0-rez.3"));
        assert!(!newer("1.0.0-rez.3", "v1.0.0-rez.3"));
        assert!(newer("1.0.1", "1.0.0-rez.999"));
        assert!(newer("1.0.0-rez.4+build", "1.0.0-rez.3"));
        assert!(!newer("1.0.0-rez.invalid", "1.0.0-rez.3"));
    }

    #[test]
    fn should_put_the_hook_beside_a_v22_program_and_take_only_its_own_copy_out() {
        let base = std::env::temp_dir().join(format!("victory-roothook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let v22 = base.join("v2.2.0");
        let v21 = base.join("v2.1.0");
        std::fs::create_dir_all(&v22).unwrap();
        std::fs::create_dir_all(&v21).unwrap();
        let src = base.join("hook.dll");
        std::fs::write(&src, b"hook").unwrap();
        root_hook(&v22, Some(&src)).unwrap();
        assert_eq!(std::fs::read(v22.join(HOOK)).unwrap(), b"hook");
        root_hook(&v22, None).unwrap();
        assert!(!v22.join(HOOK).exists() && !v22.join(ROOT_HOOK_MARK).exists());
        // A player's own hook stays.
        std::fs::write(v22.join(HOOK), b"mine").unwrap();
        root_hook(&v22, Some(&src)).unwrap();
        root_hook(&v22, None).unwrap();
        assert_eq!(std::fs::read(v22.join(HOOK)).unwrap(), b"mine");
        // Earlier versions are not touched.
        root_hook(&v21, Some(&src)).unwrap();
        assert!(!v21.join(HOOK).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn should_ask_v24_for_rez_menu_100_and_older_versions_for_031() {
        for old in ["v0.3.1", "v0.12.0-alpha", "v0.9.9"] {
            assert!(too_old_for(old, "v2.4.0"), "{old}");
            assert!(too_old_for(old, "v2.4.0-test3") || old == "v0.12.0-alpha");
        }
        assert!(!too_old_for("v1.0.0", "v2.4.0") && !too_old_for("v1.0.1", "v2.4.0-rc.1") && !too_old_for("local-test", "v2.4.0"));
        assert!(!too_old_for("v0.3.1", "v2.3.0") && !too_old_for("v0.3.1", "v2.2.0") && too_old_for("v0.3.0", "v2.3.0"));
        assert!(crate::providers::is_v24_or_later("v2.4.0-test3") && crate::providers::is_v24_or_later("v2.4.0-rc.1") && !crate::providers::is_v24_or_later("v2.3.9"));
    }

    #[test]
    fn should_ask_v22_for_rez_menu_031_or_later() {
        assert!(too_old_for("v0.2.0", "v2.2.0"));
        assert!(too_old_for("v0.3.0", "v2.2.0"));
        assert!(!too_old_for("v0.3.1", "v2.2.0"));
        assert!(!too_old_for("v0.4.0", "v2.2.0"));
        assert!(!too_old_for("local-test", "v2.2.0"));
    }
}
