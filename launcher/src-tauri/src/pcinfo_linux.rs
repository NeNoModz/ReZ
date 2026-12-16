// SPDX-License-Identifier: GPL-3.0-or-later
//! The PC as the Linux build reads it (experimental): /sys and /proc, plus `vulkaninfo`, `lspci`,
//! `nvidia-smi`, `xrandr` and `df` when they are installed. The same functions as `pcinfo.rs`
//! (Windows' own APIs), so the rest of the launcher does not tell the systems apart; what has
//! no Linux counterpart answers "not known" (`None`). Parsing is in `platform.rs`.
//! Hardware reading after the Linux layer of skuza-oss/vodka v0.7.3 (GPL-3.0): see NOTICE.md.
#![allow(dead_code)] // the Windows build compiles this file for its checks only

use crate::advice::PcInfo;
use crate::nvidia::Adapter;
use crate::platform;
use std::path::Path;
use std::process::{Command, Stdio};

/// What a program prints, or nothing when it is not installed or fails.
fn output_of(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn slurp(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// The display controllers of /sys/class/drm (one entry per card, `card0`, `card1`...).
fn sys_cards() -> Vec<platform::SysCard> {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else { return Vec::new() };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        // `card0`, not `card0-DP-1` (an output of the card).
        .filter(|n| n.strip_prefix("card").is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())))
        .collect();
    names.sort();
    names
        .iter()
        .filter_map(|n| {
            let dev = Path::new("/sys/class/drm").join(n).join("device");
            platform::sys_card(&slurp(&dev.join("vendor"))?, &slurp(&dev.join("device"))?, &slurp(&dev.join("class"))?, slurp(&dev.join("mem_info_vram_total")).as_deref())
        })
        .collect()
}

struct Gpus {
    adapters: Vec<Adapter>,
    vulkan: Vec<platform::VkGpu>,
}

/// Read once: the cards do not change while the launcher runs, and each reading starts programs.
fn gpus() -> &'static Gpus {
    static GPUS: std::sync::OnceLock<Gpus> = std::sync::OnceLock::new();
    GPUS.get_or_init(|| {
        let vulkan = platform::parse_vulkaninfo(&output_of("vulkaninfo", &["--summary"]));
        let lspci_text = output_of("lspci", &["-nn"]);
        let lspci_gpu: String = lspci_text
            .lines()
            .filter(|l| l.contains("VGA compatible controller") || l.contains("3D controller") || l.contains("Display controller"))
            .collect::<Vec<_>>()
            .join("\n");
        let smi = platform::parse_nvidia_smi(&output_of("nvidia-smi", &["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"]));
        let adapters = platform::merge_adapters(&sys_cards(), &vulkan, &platform::parse_lspci(&lspci_gpu), &smi);
        Gpus { adapters, vulkan }
    })
}

pub fn adapters() -> Vec<Adapter> {
    gpus().adapters.clone()
}

/// Windows has registry services; there is nothing to ask on Linux.
pub fn service_present(_name: &str) -> bool {
    false
}

pub fn windows_build() -> Option<u32> {
    None
}

pub fn shader_model_66() -> Option<bool> {
    None
}

/// What the card would let the engine do is not asked on Linux (no Direct3D 12 there: vkd3d-proton
/// translates it); the check before a start leaves the card's verdict out.
pub struct GpuSupport {
    pub name: String,
    pub vendor: u32,
    pub mesh_shaders: Option<bool>,
}

/// The card with the most VRAM, as the Play page names it.
pub fn gpu_support() -> Option<GpuSupport> {
    let a = gpus().adapters.iter().max_by_key(|a| a.vram_mb)?;
    Some(GpuSupport { name: a.name.clone(), vendor: a.vendor_id, mesh_shaders: None })
}

/// The graphics drivers now installed (Vulkan's driver version per card), as Windows' version of
/// this names them: a driver update changes it and, with it, the preparation's identity.
pub fn driver_identity() -> String {
    let mut parts: Vec<String> = gpus()
        .vulkan
        .iter()
        .filter(|g| !g.cpu)
        .map(|g| format!("{:04x}:{:04x}={}", g.vendor_id, g.device_id, g.driver_version))
        .collect();
    parts.sort();
    parts.dedup();
    parts.join(";")
}

pub fn driver_part(vendor: u32, device: u32, v: u64) -> String {
    format!("{vendor:04x}:{device:04x}={}.{}.{}.{}", v >> 48, (v >> 32) & 0xffff, (v >> 16) & 0xffff, v & 0xffff)
}

/// Free and committable memory in MiB: available RAM, and that plus the free swap.
pub fn memory_now() -> Option<(u64, u64)> {
    let (_, available, swap) = platform::parse_meminfo(&slurp(Path::new("/proc/meminfo"))?)?;
    Some((available, available + swap))
}

/// Whether a card with a Vulkan driver answers: `Some(false)` when only a software renderer does.
pub fn driver_present() -> Option<bool> {
    let g = gpus();
    if g.vulkan.is_empty() {
        // No vulkaninfo (or no Vulkan): not known.
        return None;
    }
    Some(g.vulkan.iter().any(|v| !v.cpu))
}

pub fn free_gb(path: &Path) -> Option<u64> {
    // The nearest folder that exists (the cache folder is made at the first start).
    let mut at = path;
    while !at.exists() {
        at = at.parent()?;
    }
    platform::parse_df_free_gb(&output_of("df", &["-Pk", &at.display().to_string()]))
}

pub fn read() -> PcInfo {
    let cpuinfo = slurp(Path::new("/proc/cpuinfo")).unwrap_or_default();
    let (cores, threads) = platform::parse_cpu_counts(&cpuinfo);
    let mut info = PcInfo { cpu: platform::parse_cpu_name(&cpuinfo).unwrap_or_default(), cores, threads, ..Default::default() };
    if let Some(a) = gpus().adapters.iter().max_by_key(|a| a.vram_mb) {
        info.gpu.clone_from(&a.name);
        info.gpu_vendor = a.vendor_id;
        info.vram_mb = a.vram_mb;
    }
    info.driver = driver_identity();
    info.ram_mb = slurp(Path::new("/proc/meminfo")).and_then(|t| platform::parse_meminfo(&t)).map_or(0, |m| m.0);
    if let Some((w, h, hz)) = platform::parse_xrandr_mode(&output_of("xrandr", &["--current"])) {
        (info.width, info.height, info.refresh) = (w, h, hz);
    }
    info.free_disk_gb = crate::local_app_data().ok().and_then(|p| free_gb(&p));
    info.windows_build = slurp(Path::new("/proc/sys/kernel/osrelease")).map(|s| format!("Linux {}", s.trim())).unwrap_or_default();
    info
}

/// Windows HDR is a Windows setting: not asked on Linux.
pub fn windows_hdr() -> Option<bool> {
    None
}

#[test]
fn should_name_a_driver_by_card_and_version() {
    assert_eq!(driver_part(0x1002, 0x7590, (32 << 48) | (21025 << 16) | 1010), "1002:7590=32.0.21025.1010");
}
