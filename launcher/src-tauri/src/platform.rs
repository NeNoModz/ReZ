// SPDX-License-Identifier: GPL-3.0-or-later
//! Linux support (experimental): the parts of it that are plain text and path logic. They are
//! compiled on every system, so their tests run on Windows too; what touches the system (files
//! under /sys and /proc, programs, processes) is in `pcinfo_linux.rs` and the gated pieces of
//! `lib.rs`. Linux starts the engine package's `linux/play.sh` (Proton through umu-launcher)
//! where Windows starts PowerShell.
//!
//! The split into a platform layer with Linux paths, hardware reading and a script-driven start
//! follows the Linux layer of the ReZ launcher's upstream, skuza-oss/vodka v0.7.3
//! (`launcher/src-tauri/src/platform/linux`, GPL-3.0): see NOTICE.md.
#![allow(dead_code)] // some items are used by the Linux build only

use crate::nvidia::Adapter;
use std::path::{Path, PathBuf};

/// An environment lookup (a closure, so tests need no real environment).
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

fn absolute(env: Lookup, key: &str) -> Option<PathBuf> {
    // The XDG rule: a relative path in these variables is ignored.
    env(key).filter(|v| v.starts_with('/')).map(PathBuf::from)
}

fn home(env: Lookup) -> Option<PathBuf> {
    absolute(env, "HOME")
}

/// `XDG_DATA_HOME`, else `~/.local/share`. The launcher keeps `ReZ/...` under it, the
/// same layout it has under `%LOCALAPPDATA%` on Windows.
pub fn data_home(env: Lookup) -> Option<PathBuf> {
    absolute(env, "XDG_DATA_HOME").or_else(|| home(env).map(|h| h.join(".local").join("share")))
}

/// `XDG_CONFIG_HOME`, else `~/.config` (the engine package's script keeps the game folder there).
pub fn config_home(env: Lookup) -> Option<PathBuf> {
    absolute(env, "XDG_CONFIG_HOME").or_else(|| home(env).map(|h| h.join(".config")))
}

/// What `linux/play.sh` needs to put the player's files where the launcher looks for them. Values
/// the launcher decides are set; the script's own defaults stay for everything else.
pub fn play_env(private: &Path, logs: &Path, proton: Option<&Path>) -> Vec<(String, String)> {
    let mut out = vec![
        // `data` and `proton` go under it, as on Windows (`ReZ\data`), and `rez-cache` beside them.
        ("REZ_LINUX_DATA".to_string(), private.display().to_string()),
        ("REZ_LINUX_CACHE".to_string(), private.display().to_string()),
        ("REZ_LINUX_LOGS".to_string(), logs.display().to_string()),
    ];
    if let Some(p) = proton {
        out.push(("PROTONPATH".to_string(), p.display().to_string()));
    }
    out
}

/// The arguments of `linux/play.sh` after the script: the mode, the console and the game folder.
/// `console` is the engine package's own (`series-x` or `series-s`); anything else is left out.
pub fn play_args(script: &Path, game: &str, console: Option<&str>, prepare: bool, intro: bool) -> Vec<String> {
    let mut args = vec![script.display().to_string()];
    if prepare {
        args.push("--prepare".into());
    }
    if intro {
        args.push("--intro".into());
    }
    if let Some(c) = console.filter(|c| matches!(*c, "series-x" | "series-s")) {
        args.extend(["--console".to_string(), c.to_string()]);
    }
    args.push(game.to_string());
    args
}

/// The script of a version's package, when it carries the Linux run path.
pub fn play_script(version_dir: &Path) -> Option<PathBuf> {
    Some(version_dir.join("linux").join("play.sh")).filter(|p| p.is_file())
}

// ---- Proton ---------------------------------------------------------------------------------

/// `GE-Proton11-16` -> (11, 16).
pub fn ge_version(name: &str) -> Option<(u32, u32)> {
    let rest = name.strip_prefix("GE-Proton")?;
    let (major, tail) = rest.split_once('-')?;
    let minor: String = tail.chars().take_while(char::is_ascii_digit).collect();
    let after = &tail[minor.len()..];
    // `GE-Proton11-16`, `GE-Proton11-16-rc1`, `GE-Proton11-16.1` are fine; `GE-Proton11-16x` is not.
    if !(after.is_empty() || after.starts_with('-') || after.starts_with('.')) {
        return None;
    }
    Some((major.parse().ok()?, minor.parse().ok()?))
}

pub const GE_MINIMUM: (u32, u32) = (11, 16);

/// What the Proton choice found. `path` is a folder with an executable `proton` in it.
#[derive(Clone, Debug, PartialEq)]
pub struct ProtonPick {
    pub path: PathBuf,
    pub name: String,
    /// GE-Proton older than 11-16 and no Proton Experimental: it may not work.
    pub old: bool,
}

/// The choice `linux/play.sh` makes (kept the same, so the launcher can show it): the newest
/// GE-Proton from 11-16 on, else Proton Experimental, else the newest GE-Proton (flagged).
/// `ge`: the GE-Proton folders found; `experimental`: Proton Experimental's folder, if any.
pub fn choose_proton(ge: &[PathBuf], experimental: Option<&Path>) -> Option<ProtonPick> {
    let best = ge
        .iter()
        .filter_map(|p| Some((ge_version(p.file_name()?.to_str()?)?, p)))
        .max_by_key(|(v, _)| *v);
    let pick = |p: &Path, old: bool| ProtonPick { path: p.to_path_buf(), name: p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()), old };
    match (best, experimental) {
        (Some((v, p)), _) if v >= GE_MINIMUM => Some(pick(p, false)),
        (_, Some(e)) => Some(pick(e, false)),
        (Some((_, p)), None) => Some(pick(p, true)),
        _ => None,
    }
}

/// Where Steam keeps its compatibility tools and Proton, as `linux/common.sh` looks.
pub fn steam_roots(env: Lookup) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(h) = home(env) {
        out.push(h.join(".local").join("share").join("Steam"));
        out.push(h.join(".steam").join("root"));
        out.push(h.join(".var").join("app").join("com.valvesoftware.Steam").join(".local").join("share").join("Steam"));
    }
    out.push(PathBuf::from("/usr/share/steam"));
    out
}

// ---- Graphics cards ---------------------------------------------------------------------------

/// One card of `vulkaninfo --summary`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VkGpu {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub cpu: bool,
    pub driver_version: String,
}

fn hex_id(text: &str) -> Option<u32> {
    u32::from_str_radix(text.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

/// The cards `vulkaninfo --summary` lists (`GPU0:` blocks of `key = value` lines).
pub fn parse_vulkaninfo(text: &str) -> Vec<VkGpu> {
    let mut out: Vec<VkGpu> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("GPU") && t.ends_with(':') && t[3..t.len() - 1].chars().all(|c| c.is_ascii_digit()) && t.len() > 4 {
            out.push(VkGpu::default());
            open = true;
            continue;
        }
        let (Some((key, value)), true) = (t.split_once('='), open) else { continue };
        let (key, value) = (key.trim(), value.trim());
        let Some(g) = out.last_mut() else { continue };
        match key {
            "vendorID" => g.vendor_id = hex_id(value).unwrap_or(0),
            "deviceID" => g.device_id = hex_id(value).unwrap_or(0),
            "deviceName" => g.name = value.to_string(),
            "deviceType" => g.cpu = value.contains("CPU"),
            "driverVersion" => g.driver_version = value.to_string(),
            _ => {}
        }
    }
    out.retain(|g| g.vendor_id != 0);
    out
}

/// The cards `lspci -nn -d ::03xx` lists: `... [Radeon RX 9060 XT] [1002:7590] (rev c0)`.
pub fn parse_lspci(text: &str) -> Vec<Adapter> {
    text.lines()
        .filter_map(|line| {
            let end = line.rfind(']')?;
            let start = line[..end].rfind('[')?;
            let (vendor, device) = line[start + 1..end].split_once(':')?;
            let (vendor_id, device_id) = (u32::from_str_radix(vendor, 16).ok()?, u32::from_str_radix(device, 16).ok()?);
            // The name is what follows the class's `]: ` up to the id; the vendor's `[AMD/ATI]` tag is dropped.
            let after_class = line.split_once("]: ").map_or(&line[..start], |(_, r)| &r[..r.len().saturating_sub(line.len() - start)]);
            let name = after_class.trim().trim_end_matches('[').trim().to_string();
            Some(Adapter { name, vendor_id, device_id, vram_mb: 0 })
        })
        .collect()
}

/// One display controller of `/sys/class/drm/card*/device`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SysCard {
    pub vendor_id: u32,
    pub device_id: u32,
    /// `mem_info_vram_total` in bytes (AMD's driver), when the file is there.
    pub vram_bytes: Option<u64>,
}

/// A card from the text of its sysfs files (`vendor`, `device`, `class`, `mem_info_vram_total`);
/// `None` unless it is a display controller (class `0x03....`).
pub fn sys_card(vendor: &str, device: &str, class: &str, vram: Option<&str>) -> Option<SysCard> {
    if !class.trim().to_ascii_lowercase().starts_with("0x03") {
        return None;
    }
    Some(SysCard { vendor_id: hex_id(vendor)?, device_id: hex_id(device)?, vram_bytes: vram.and_then(|v| v.trim().parse().ok()) })
}

/// `nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits`: name and MiB per card.
pub fn parse_nvidia_smi(text: &str) -> Vec<(String, u64)> {
    text.lines()
        .filter_map(|l| {
            let (name, mb) = l.rsplit_once(',')?;
            Some((name.trim().to_string(), mb.trim().parse().ok()?))
        })
        .collect()
}

pub const VENDOR_AMD: u32 = 0x1002;
pub const VENDOR_NVIDIA: u32 = 0x10DE;
const VENDOR_INTEL: u32 = 0x8086;

/// The adapters the launcher shows, from what the system says: sysfs gives the cards and AMD's
/// VRAM, Vulkan or lspci the names, `nvidia-smi` NVIDIA's name and VRAM. Software renderers and
/// virtual cards are left out; a card stays listed once.
pub fn merge_adapters(cards: &[SysCard], vulkan: &[VkGpu], lspci: &[Adapter], smi: &[(String, u64)]) -> Vec<Adapter> {
    let mut out: Vec<Adapter> = Vec::new();
    let mut nvidia_seen = 0usize;
    for c in cards.iter().filter(|c| matches!(c.vendor_id, VENDOR_AMD | VENDOR_NVIDIA | VENDOR_INTEL)) {
        let by_vk = vulkan.iter().find(|g| !g.cpu && g.vendor_id == c.vendor_id && g.device_id == c.device_id).map(|g| g.name.clone());
        let by_pci = lspci.iter().find(|a| a.vendor_id == c.vendor_id && a.device_id == c.device_id).map(|a| a.name.clone());
        let mut name = by_vk.or(by_pci).unwrap_or_default();
        let mut vram_mb = c.vram_bytes.map_or(0, |b| b >> 20);
        if c.vendor_id == VENDOR_NVIDIA {
            // The cards of one vendor come in the order nvidia-smi lists them (bus order).
            if let Some((n, mb)) = smi.get(nvidia_seen) {
                if name.is_empty() {
                    name.clone_from(n);
                }
                vram_mb = *mb;
            }
            nvidia_seen += 1;
        }
        if name.is_empty() {
            name = format!("GPU {:04x}:{:04x}", c.vendor_id, c.device_id);
        }
        let a = Adapter { name, vendor_id: c.vendor_id, device_id: c.device_id, vram_mb };
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

// ---- Memory and disk ----------------------------------------------------------------------------

/// `/proc/meminfo`: (total MiB, available MiB, free swap MiB).
pub fn parse_meminfo(text: &str) -> Option<(u64, u64, u64)> {
    let kib = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim_start_matches(':').split_whitespace().next()?.parse::<u64>().ok());
    Some((kib("MemTotal")? >> 10, kib("MemAvailable")? >> 10, kib("SwapFree").unwrap_or(0) >> 10))
}

/// The free space in GiB from `df -Pk <path>` (POSIX output: the figures are KiB blocks).
pub fn parse_df_free_gb(text: &str) -> Option<u64> {
    let line = text.lines().nth(1)?;
    let fields: Vec<&str> = line.split_whitespace().collect();
    // Filesystem 1024-blocks Used Available Capacity Mounted-on: the mount point may hold spaces.
    let kib: u64 = fields.get(3)?.parse().ok()?;
    Some(kib >> 20)
}

/// `model name` of the first processor in `/proc/cpuinfo`.
pub fn parse_cpu_name(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix("model name")?.split_once(':').map(|(_, v)| v.trim().to_string()))
}

/// (physical cores, logical processors) from `/proc/cpuinfo`: cores are the distinct
/// (`physical id`, `core id`) pairs, else the logical count.
pub fn parse_cpu_counts(text: &str) -> (u32, u32) {
    let mut threads = 0u32;
    let mut cores = std::collections::BTreeSet::new();
    let (mut package, mut core) = (None::<String>, None::<String>);
    let mut flush = |package: &mut Option<String>, core: &mut Option<String>| {
        if let Some(c) = core.take() {
            cores.insert((package.take().unwrap_or_default(), c));
        }
        *package = None;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            flush(&mut package, &mut core);
            continue;
        };
        match k.trim() {
            "processor" => threads += 1,
            "physical id" => package = Some(v.trim().to_string()),
            "core id" => core = Some(v.trim().to_string()),
            _ => {}
        }
    }
    flush(&mut package, &mut core);
    (if cores.is_empty() { threads } else { cores.len() as u32 }, threads)
}

/// A display mode from `xrandr --current`'s starred line: (width, height, refresh Hz).
pub fn parse_xrandr_mode(text: &str) -> Option<(u32, u32, u32)> {
    text.lines().find_map(|l| {
        let t = l.trim_start();
        let (size, rest) = t.split_once(char::is_whitespace)?;
        let (w, h) = size.split_once('x')?;
        let (w, h): (u32, u32) = (w.parse().ok()?, h.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?);
        let rate = rest.split_whitespace().find(|f| f.contains('*'))?;
        let hz: f64 = rate.trim_matches(|c| c == '*' || c == '+').parse().ok()?;
        Some((w, h, hz.round() as u32))
    })
}

/// `date +%z` ("+0530", "-0800") as seconds east of UTC.
pub fn parse_utc_offset(text: &str) -> Option<i64> {
    let t = text.trim();
    let sign = match t.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &t[1..];
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (i64, i64) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    Some(sign * (h * 3600 + m * 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn should_use_xdg_homes_then_the_home_folder() {
        let e = env_of(&[("HOME", "/home/ana")]);
        assert_eq!(data_home(&e), Some(PathBuf::from("/home/ana/.local/share")));
        assert_eq!(config_home(&e), Some(PathBuf::from("/home/ana/.config")));
        let e = env_of(&[("HOME", "/home/ana"), ("XDG_DATA_HOME", "/data/x"), ("XDG_CONFIG_HOME", "/cfg")]);
        assert_eq!(data_home(&e), Some(PathBuf::from("/data/x")));
        assert_eq!(config_home(&e), Some(PathBuf::from("/cfg")));
    }

    #[test]
    fn should_ignore_relative_or_missing_homes() {
        assert_eq!(data_home(&env_of(&[("HOME", "/home/ana"), ("XDG_DATA_HOME", "rel/dir")])), Some(PathBuf::from("/home/ana/.local/share")));
        assert_eq!(data_home(&env_of(&[("HOME", "relative")])), None);
        assert_eq!(data_home(&env_of(&[])), None);
    }

    #[test]
    fn should_name_the_files_play_sh_is_told_about() {
        let env = play_env(Path::new("/d/ReZ"), Path::new("/d/ReZ/amd-preload-v1/logs"), Some(Path::new("/p/GE-Proton11-16")));
        assert!(env.contains(&("REZ_LINUX_DATA".into(), "/d/ReZ".into())));
        assert!(env.contains(&("REZ_LINUX_CACHE".into(), "/d/ReZ".into())));
        assert!(env.contains(&("REZ_LINUX_LOGS".into(), "/d/ReZ/amd-preload-v1/logs".into())));
        assert!(env.contains(&("PROTONPATH".into(), "/p/GE-Proton11-16".into())));
        assert!(!play_env(Path::new("/d"), Path::new("/l"), None).iter().any(|(k, _)| k == "PROTONPATH"));
    }

    #[test]
    fn should_build_the_play_sh_arguments() {
        let s = Path::new("/v/linux/play.sh");
        assert_eq!(play_args(s, "/g", None, false, false), ["/v/linux/play.sh", "/g"]);
        assert_eq!(play_args(s, "/g", Some("series-s"), true, true), ["/v/linux/play.sh", "--prepare", "--intro", "--console", "series-s", "/g"]);
        // An unknown console is not passed on (the script would refuse it).
        assert_eq!(play_args(s, "/g", Some("ps5"), false, false), ["/v/linux/play.sh", "/g"]);
    }

    #[test]
    fn should_read_ge_proton_versions() {
        assert_eq!(ge_version("GE-Proton11-16"), Some((11, 16)));
        assert_eq!(ge_version("GE-Proton10-4-rc1"), Some((10, 4)));
        assert_eq!(ge_version("GE-Proton11-16.1"), Some((11, 16)));
        assert_eq!(ge_version("GE-Proton11-16x"), None);
        assert_eq!(ge_version("Proton - Experimental"), None);
        assert_eq!(ge_version("GE-Proton9"), None);
    }

    #[test]
    fn should_choose_proton_as_the_script_does() {
        let ge = |n: &str| PathBuf::from(format!("/t/{n}"));
        let exp = PathBuf::from("/s/Proton - Experimental");
        // The newest GE-Proton from 11-16 on wins over Experimental, and 11-20 over 11-16 and 10-30.
        let list = [ge("GE-Proton10-30"), ge("GE-Proton11-20"), ge("GE-Proton11-16")];
        assert_eq!(choose_proton(&list, Some(&exp)).unwrap(), ProtonPick { path: ge("GE-Proton11-20"), name: "GE-Proton11-20".into(), old: false });
        // Too old a GE-Proton: Experimental.
        let p = choose_proton(&[ge("GE-Proton10-30")], Some(&exp)).unwrap();
        assert_eq!((p.name.as_str(), p.old), ("Proton - Experimental", false));
        // Only an old one: used, flagged.
        let p = choose_proton(&[ge("GE-Proton10-30")], None).unwrap();
        assert_eq!((p.name.as_str(), p.old), ("GE-Proton10-30", true));
        assert_eq!(choose_proton(&[], None), None);
        // Folders whose names are not GE-Proton versions do not count.
        assert_eq!(choose_proton(&[ge("Boxtron")], None), None);
    }

    const VK: &str = "Devices:\n========\nGPU0:\n\tapiVersion         = 1.4.311\n\tdriverVersion      = 25.1.0\n\tvendorID           = 0x1002\n\tdeviceID           = 0x7590\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU\n\tdeviceName         = AMD Radeon RX 9060 XT (RADV GFX1200)\nGPU1:\n\tvendorID           = 0x10005\n\tdeviceID           = 0x0000\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_CPU\n\tdeviceName         = llvmpipe (LLVM 19.1.1, 256 bits)\n";

    #[test]
    fn should_read_vulkaninfo() {
        let g = parse_vulkaninfo(VK);
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].name.as_str(), g[0].vendor_id, g[0].device_id, g[0].cpu), ("AMD Radeon RX 9060 XT (RADV GFX1200)", 0x1002, 0x7590, false));
        assert_eq!(g[0].driver_version, "25.1.0");
        assert!(g[1].cpu);
        assert!(parse_vulkaninfo("no vulkan here").is_empty());
    }

    #[test]
    fn should_read_lspci() {
        let t = "03:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Navi 44 [Radeon RX 9060 XT] [1002:7590] (rev c0)\n\
                 01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GA104 [GeForce RTX 3070] [10de:2484] (rev a1)\n";
        let a = parse_lspci(t);
        assert_eq!(a.len(), 2);
        assert_eq!((a[0].vendor_id, a[0].device_id), (0x1002, 0x7590));
        assert!(a[0].name.contains("Navi 44"), "{}", a[0].name);
        assert_eq!((a[1].vendor_id, a[1].device_id), (0x10de, 0x2484));
        assert!(a[1].name.contains("GA104"), "{}", a[1].name);
        assert!(parse_lspci("garbage").is_empty());
    }

    #[test]
    fn should_read_sysfs_cards() {
        let c = sys_card("0x1002\n", "0x7590\n", "0x030000\n", Some("17163091968\n")).unwrap();
        assert_eq!((c.vendor_id, c.device_id, c.vram_bytes), (0x1002, 0x7590, Some(17_163_091_968)));
        assert!(sys_card("0x1002", "0x1", "0x060400", None).is_none());
        assert!(sys_card("zz", "0x1", "0x030000", None).is_none());
    }

    #[test]
    fn should_read_nvidia_smi() {
        assert_eq!(parse_nvidia_smi("NVIDIA GeForce RTX 3070, 8192\nNVIDIA GeForce RTX 4090, 24564\n"), [("NVIDIA GeForce RTX 3070".to_string(), 8192), ("NVIDIA GeForce RTX 4090".to_string(), 24564)]);
        assert!(parse_nvidia_smi("No devices were found").is_empty());
    }

    #[test]
    fn should_merge_the_adapters() {
        let cards = [
            SysCard { vendor_id: 0x1002, device_id: 0x7590, vram_bytes: Some(16 << 30) },
            SysCard { vendor_id: 0x10de, device_id: 0x2484, vram_bytes: None },
            SysCard { vendor_id: 0x1af4, device_id: 0x1050, vram_bytes: None },
            SysCard { vendor_id: 0x1002, device_id: 0x7590, vram_bytes: Some(16 << 30) },
        ];
        let vk = parse_vulkaninfo(VK);
        let a = merge_adapters(&cards, &vk, &[], &[("NVIDIA GeForce RTX 3070".into(), 8192)]);
        assert_eq!(a.len(), 2, "virtual card left out, repeated card once: {a:?}");
        assert_eq!((a[0].name.as_str(), a[0].vram_mb), ("AMD Radeon RX 9060 XT (RADV GFX1200)", 16384));
        assert_eq!((a[1].name.as_str(), a[1].vram_mb, a[1].vendor_id), ("NVIDIA GeForce RTX 3070", 8192, 0x10de));
        // Without any tool the card is still listed, by its ids.
        let a = merge_adapters(&cards[..1], &[], &[], &[]);
        assert_eq!(a[0].name, "GPU 1002:7590");
    }

    #[test]
    fn should_read_meminfo_and_df() {
        let m = "MemTotal:       32768000 kB\nMemFree:  100 kB\nMemAvailable:   16384000 kB\nSwapFree:        2097152 kB\n";
        assert_eq!(parse_meminfo(m), Some((32000, 16000, 2048)));
        assert_eq!(parse_meminfo("nothing"), None);
        assert_eq!(parse_df_free_gb("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/nvme0n1p2 976490576 100000000 52428800 66% /home\n"), Some(50));
        assert_eq!(parse_df_free_gb("df: no"), None);
    }

    #[test]
    fn should_read_the_utc_offset() {
        assert_eq!(parse_utc_offset("+0530\n"), Some(19_800));
        assert_eq!(parse_utc_offset("-0800"), Some(-28_800));
        assert_eq!(parse_utc_offset("CET"), None);
        assert_eq!(parse_utc_offset("+02"), None);
    }

    #[test]
    fn should_read_cpuinfo_and_xrandr() {
        let c = "processor\t: 0\nmodel name\t: AMD Ryzen 5 3600X 6-Core Processor\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 5 3600X 6-Core Processor\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 2\nphysical id\t: 0\ncore id\t\t: 1\n";
        assert_eq!(parse_cpu_name(c).as_deref(), Some("AMD Ryzen 5 3600X 6-Core Processor"));
        assert_eq!(parse_cpu_counts(c), (2, 3));
        assert_eq!(parse_cpu_counts("processor : 0\nprocessor : 1\n"), (2, 2));
        let x = "Screen 0: minimum 16 x 16, current 2560 x 1440\nDP-1 connected primary 2560x1440+0+0\n   2560x1440    164.80*+  143.97\n   1920x1080     60.00\n";
        assert_eq!(parse_xrandr_mode(x), Some((2560, 1440, 165)));
        assert_eq!(parse_xrandr_mode("nothing"), None);
    }
}
