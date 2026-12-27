//! Launcher session status and graceful close for a managed game window.
use serde::Serialize;

use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static LAUNCHED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn started(at: SystemTime) -> u64 {
    let stamp = at.duration_since(UNIX_EPOCH).map_or(0, |v| v.as_millis() as u64);
    LAUNCHED.store(stamp, Ordering::Release);
    stamp
}

pub(crate) fn ended(stamp: u64) {
    let _ = LAUNCHED.compare_exchange(stamp, 0, Ordering::AcqRel, Ordering::Acquire);
}

#[derive(Serialize, Debug, PartialEq)]
struct Memory {
    used_mb: u64,
    budget_mb: u64,
    target_mb: u64,
    pools: Vec<u64>,
}

#[derive(Serialize)]
pub(crate) struct Status {
    running: bool,
    can_stop: bool,
    started_ms: Option<u64>,
    memory: Option<Memory>,
}

fn memory_line(line: &str) -> Option<Memory> {
    if !line.contains("card memory summary") {
        return None;
    }
    let field = |name: &str| line.split_ascii_whitespace().find_map(|word| word.strip_prefix(name))?.parse::<u64>().ok();
    let budget_mb = field("budget_mb=")?;
    if budget_mb == 0 {
        return None;
    }
    let pools = line.split_once("pools=").and_then(|(_, end)| end.split_once(" free_in_layer_heaps_mb="))
        .map(|(values, _)| values.trim_matches('"').split(',')
            .filter_map(|value| value.split_ascii_whitespace().last()?.parse().ok()).collect())
        .unwrap_or_default();
    Some(Memory { used_mb: field("card_mb=")?, budget_mb, target_mb: field("target_mb=")?, pools })
}

fn runtime_memory(stamp: u64) -> Option<Memory> {
    let since = UNIX_EPOCH.checked_add(Duration::from_millis(stamp))?;
    let log = crate::newest_log_since(&crate::runtime_logs_dir().ok()?, since)?;
    let mut file = std::fs::File::open(log).ok()?;
    let metadata = file.metadata().ok()?;
    // The launcher reads only a log created for this start. A modified log
    // from an earlier session must not supply a new session's memory stats.
    if metadata.created().ok()? < since {
        return None;
    }
    const LIMIT: u64 = 256 * 1024;
    file.seek(SeekFrom::Start(metadata.len().saturating_sub(LIMIT))).ok()?;
    let mut bytes = Vec::new();
    file.take(LIMIT).read_to_end(&mut bytes).ok()?;
    String::from_utf8_lossy(&bytes).lines().rev().find_map(memory_line)
}

#[tauri::command(async)]
pub(crate) fn session_status() -> Status {
    let running = !crate::prepare::running() && crate::prepare::game_running();
    let stamp = LAUNCHED.load(Ordering::Acquire);
    let started_ms = (running && stamp != 0).then_some(stamp);
    let memory = started_ms.and_then(runtime_memory);
    Status { running, can_stop: running && cfg!(launcher_windows), started_ms, memory }
}

#[derive(Serialize)]
pub(crate) struct Capabilities {
    avx2: Option<bool>,
    dx12_sm66: Option<bool>,
}

#[tauri::command(async)]
pub(crate) fn launch_capabilities() -> Capabilities {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    let avx2 = Some(std::arch::is_x86_feature_detected!("avx2"));
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let avx2 = None;
    Capabilities { avx2, dx12_sm66: crate::pcinfo::shader_model_66() }
}

#[tauri::command(async)]
pub(crate) fn stop_game() -> Result<(), String> {
    if crate::prepare::running() {
        return Err("Shader preparation is active. Use Cancel in the launcher.".into());
    }
    #[cfg(launcher_windows)]
    return windows_close::request();
    #[cfg(not(launcher_windows))]
    Err("Close the game from its own menu on this platform.".into())
}

#[cfg(launcher_windows)]
mod windows_close {
    use std::path::{Path, PathBuf};
    use windows::Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER, PostMessageW, WM_CLOSE},
    };
    use windows::core::PWSTR;

    fn image(pid: u32) -> Option<PathBuf> {
        let mut name = vec![0u16; 32768];
        let mut len = name.len() as u32;
        // SAFETY: the handle is owned here and the buffer is writable for len UTF-16 units.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len);
            let _ = CloseHandle(process);
            result.ok()?;
        }
        use std::os::windows::ffi::OsStringExt;
        Some(std::ffi::OsString::from_wide(&name[..len as usize]).into())
    }

    fn managed(pid: u32, versions: &Path) -> bool {
        image(pid).is_some_and(|path| {
            path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(std::ffi::OsStr::new("rez-engine.exe")))
                && path.canonicalize().is_ok_and(|p| p.starts_with(versions))
        })
    }

    struct Search {
        versions: PathBuf,
        windows: Vec<(HWND, u32)>,
    }

    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        // SAFETY: EnumWindows invokes the callback synchronously with our live Search pointer.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut pid = 0;
        // SAFETY: hwnd comes from EnumWindows and pid is writable.
        if unsafe {
            !IsWindowVisible(hwnd).as_bool() || GetWindow(hwnd, GW_OWNER).is_ok()
                || GetWindowThreadProcessId(hwnd, Some(&mut pid)) == 0
        } {
            return true.into();
        }
        if managed(pid, &search.versions) {
            search.windows.push((hwnd, pid));
        }
        true.into()
    }

    pub(super) fn request() -> Result<(), String> {
        let mut search = Search { versions: crate::versions_dir()?.canonicalize().map_err(|e| e.to_string())?, windows: Vec::new() };
        // SAFETY: search stays alive and the callback borrows it only during this call.
        unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) }.map_err(|e| e.to_string())?;
        let [(window, pid)] = search.windows.as_slice() else {
            return Err("Could not identify one managed game window. Close the game from its own menu.".into());
        };
        let mut owner = 0;
        // SAFETY: verify the HWND still belongs to the identified process before requesting a normal close.
        unsafe {
            if GetWindowThreadProcessId(*window, Some(&mut owner)) == 0 || owner != *pid {
                return Err("The game window has already changed.".into());
            }
            PostMessageW(Some(*window), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|e| e.to_string())
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_card_summary_samples() {
        assert_eq!(
            memory_line("INFO card memory summary pools=Textures 4096, Geometry 1024 free_in_layer_heaps_mb=20 card_mb=7500 budget_mb=12000 target_mb=10500"),
            Some(Memory { used_mb: 7500, budget_mb: 12000, target_mb: 10500, pools: vec![4096, 1024] })
        );
        assert!(memory_line("INFO card_mb=7500 budget_mb=12000 target_mb=10500").is_none());
        assert!(memory_line("INFO card memory summary card_mb=0 budget_mb=0 target_mb=0").is_none());
    }
}
