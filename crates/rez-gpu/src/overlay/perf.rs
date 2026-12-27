//! The performance panel, in the output's top left corner
//! ([`super::show_in_corner`]): the title's frame rate and frame time over
//! the last second (with the rate frame generation presents at, while it
//! runs, in brackets after the title's) and a graph of the last frames'
//! times, the same pair
//! for the slowest hundredth and thousandth of the last minute's frames and
//! for its longest frame, how busy the card is and what a frame copies, how
//! busy the processors are (this process and the whole PC), the
//! process's and the card's memory (VRAM use, streaming target and DXGI
//! budget), what of the card's memory each of the layer's
//! pools holds (`crate::hostmem`), and the host pipelines made and being
//! made. Toggled with F9 (`rez_hle`'s
//! gameinput), shown from the start with `REZ_PERF_OVERLAY=1`. The
//! settings menu, in the middle, shows beside it.
//!
//! Hidden, a present reads one atomic here. Shown, each of the title's
//! frames at the host's present notes its time ([`frame`]), and four times a
//! second a worker makes and draws the panel from the recorded times, the
//! frame line's figures ([`second`]), and the system's memory queries.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The panel's size: off, simple (FPS, frame time, 1% low), or full.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Simple = 1,
    Full = 2,
}

impl Size {
    pub fn of(n: u32) -> Size {
        match n % 3 {
            1 => Size::Simple,
            2 => Size::Full,
            _ => Size::Off,
        }
    }
}

/// Presses of F9 so far (`Size::of(TOGGLES)` cycles Off -> Simple -> Full -> Off);
/// [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = match std::env::var("REZ_PERF_OVERLAY").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => Size::Off,
        "mini" | "small" | "simple" => Size::Simple,
        _ => Size::Full,
    };
    let _ = TOGGLES.compare_exchange(UNREAD, start as u32, Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// Cycles the performance overlay: Off -> Simple -> Full -> Off.
pub fn toggle() {
    toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let mut held = sampler::lock();
    let next = TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
    match Size::of(next) {
        Size::Off => {
            *held = None;
            sampler::clear();
            super::hide_corner();
        }
        Size::Simple | Size::Full => {
            // Preserve collected frame history when switching Simple -> Full
            // and force an immediate redraw on the next frame.
            if let Some(s) = held.as_mut() {
                s.switch_session(next);
            }
        }
    }
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn test_presents() -> u64 {
    PRESENTS.load(Ordering::Relaxed)
}

/// Frames shown by a present beyond the one it was given: those AMD or Streamline's
/// frame generation adds to it.
pub(crate) fn presented_more(n: u64) {
    PRESENTS.fetch_add(n, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent, and the megabytes of title
/// memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);
static RENDER_MS: AtomicU32 = AtomicU32::new(u32::MAX);

/// Statistics already collected by the renderer, even with F9 hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderingSample {
    pub gpu_busy: Option<f32>,
    pub rendered_fps: Option<f32>,
    /// Dedicated usage and DXGI budget, in bytes.
    pub vram: Option<[u64; 2]>,
    /// Age of the input pose passed to Frame Warp, when actively measured.
    pub warp_pose_age_ms: Option<f32>,
}

pub fn rendering_sample() -> RenderingSample {
    let busy = f32::from_bits(BUSY.load(Ordering::Relaxed));
    let ms = f32::from_bits(RENDER_MS.load(Ordering::Relaxed));
    RenderingSample {
        rendered_fps: (ms.is_finite() && ms > 0.0).then(|| 1000.0 / ms),
        gpu_busy: busy.is_finite().then(|| busy.clamp(0.0, 100.0)),
        vram: crate::cardmem::fresh_figures().map(|f| [f.used, f.system]).filter(|[_, budget]| *budget > 0),
        warp_pose_age_ms: crate::framewarp::overlay_stats()
            .filter(|f| f.backend != 0 && f.trusted && f.warped_frames != 0 && f.age_ms.is_finite())
            .map(|f| f.age_ms),
    }
}

/// The active D3D12 device's ray tracing tier (10 means 1.0, 11 means 1.1).
pub fn ray_tracing_tier() -> Option<i32> {
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS5,
    };
    let host = crate::host::host()?;
    let mut rt = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();
    // SAFETY: the feature enum expects exactly this writable structure.
    unsafe {
        host.device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS5, (&raw mut rt).cast(), size_of_val(&rt) as u32)
    }.ok()?;
    Some(rt.RaytracingTier.0)
}

/// The frame line's figures of the second just counted (`host`'s meter).
pub(crate) fn second(busy_percent: f64, copied_mb: f64, rendered_ms: f64) {
    BUSY.store((busy_percent as f32).to_bits(), Ordering::Relaxed);
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
    RENDER_MS.store((rendered_ms as f32).to_bits(), Ordering::Relaxed);
}

/// Thread IDs and kernel + user times from a Windows x64 SystemProcessInformation snapshot.
#[cfg(any(test, all(windows, target_arch = "x86_64")))]
fn process_threads(mut buf: &[u8], me: u32) -> Vec<(u32, u64)> {
    const HEADER: usize = 0x100;
    const THREAD: usize = 0x50;
    while buf.len() >= HEADER {
        let next = u32::from_le_bytes(buf[..4].try_into().unwrap()) as usize;
        let end = if next == 0 { buf.len() } else { next };
        if !(HEADER..=buf.len()).contains(&end) {
            break;
        }
        // UniqueProcessId is at +0x50. +0x68 is the process key (#315).
        let pid = u64::from_le_bytes(buf[0x50..0x58].try_into().unwrap());
        if pid == u64::from(me) {
            let count = u32::from_le_bytes(buf[4..8].try_into().unwrap()) as usize;
            let mut out = Vec::with_capacity(count.min((end - HEADER) / THREAD));
            for thread in buf[HEADER..end].chunks_exact(THREAD).take(count) {
                let tid = u64::from_le_bytes(thread[0x30..0x38].try_into().unwrap()) as u32;
                if tid != 0 {
                    let kernel = i64::from_le_bytes(thread[..8].try_into().unwrap()).max(0) as u64;
                    let user = i64::from_le_bytes(thread[8..16].try_into().unwrap()).max(0) as u64;
                    out.push((tid, kernel + user));
                }
            }
            return out;
        }
        buf = &buf[end..];
    }
    Vec::new()
}

#[cfg(test)]
#[test]
fn thread_sample_matches_the_process_id_and_stays_within_its_record() {
    let mut buf = [0u8; 0x350];
    buf[..4].copy_from_slice(&0x100u32.to_le_bytes());
    buf[0x68..0x70].copy_from_slice(&42u64.to_le_bytes()); // Decoy process key.
    let process = &mut buf[0x100..];
    process[..4].copy_from_slice(&0x150u32.to_le_bytes());
    process[4..8].copy_from_slice(&2u32.to_le_bytes()); // Only one complete thread fits.
    process[0x50..0x58].copy_from_slice(&42u64.to_le_bytes());
    process[0x100..0x108].copy_from_slice(&7i64.to_le_bytes());
    process[0x108..0x110].copy_from_slice(&11i64.to_le_bytes());
    process[0x130..0x138].copy_from_slice(&17u64.to_le_bytes());
    process[0x180..0x188].copy_from_slice(&99u64.to_le_bytes()); // In the next process.
    assert_eq!(process_threads(&buf, 42), [(17, 18)]);
    assert!(process_threads(&buf, 43).is_empty());
}

type CpuPercentages = (f32, f32, Option<f32>);

/// CPU use over the last second or more: this process's and the whole PC's,
/// in percent of all the PC's logical processors, and the busiest thread of
/// this process, in percent of one processor (near 100% that thread is what
/// holds the frame rate back). `None` until two readings a second apart.
/// The thread percentage needs at least one thread common to both readings.
fn cpu_percent() -> Option<CpuPercentages> {
    use std::sync::Mutex;
    use std::time::Instant;

    /// One reading: when, this process's kernel + user time, and the PC's
    /// idle and kernel + user time (all in 100 ns units).
    #[derive(Clone, Copy)]
    struct Reading {
        at: Instant,
        process: u64,
        idle: u64,
        total: u64,
    }
    /// The last reading, the figures of the last full second, and each
    /// thread's kernel + user time at the last reading.
    static LAST: Mutex<(Option<Reading>, Option<CpuPercentages>, Vec<(u32, u64)>)> = Mutex::new((None, None, Vec::new()));

    /// Each thread of this process: its id and kernel + user time (100 ns units).
    /// Uses `NtQuerySystemInformation(SystemProcessInformation)` directly instead
    /// of `CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD)` so it avoids mapping and
    /// unmapping a kernel section (`ZwUnmapViewOfSection`) and ~100 OpenThread
    /// syscalls every second while the F9 overlay is open.
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn threads() -> Vec<(u32, u64)> {
        use std::ffi::c_void;
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;

        #[link(name = "ntdll", kind = "raw-dylib")]
        unsafe extern "system" {
            fn NtQuerySystemInformation(
                class: u32,
                info: *mut c_void,
                len: u32,
                ret_len: *mut u32,
            ) -> i32;
        }

        const SYSTEM_PROCESS_INFORMATION: u32 = 5;
        const STATUS_INFO_LENGTH_MISMATCH: i32 = -1073741820; // 0xC0000004
        static BUF: Mutex<Vec<u8>> = Mutex::new(Vec::new());
        let mut buf = BUF.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if buf.len() < 256 * 1024 {
            buf.resize(256 * 1024, 0);
        }
        let mut ret_len = 0u32;
        for _ in 0..4 {
            // SAFETY: querying SystemProcessInformation into a reusable buffer.
            let st = unsafe {
                NtQuerySystemInformation(
                    SYSTEM_PROCESS_INFORMATION,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut ret_len,
                )
            };
            if st >= 0 {
                // SAFETY: plain process ID query.
                let me = unsafe { GetCurrentProcessId() };
                return process_threads(&buf[..ret_len as usize], me);
            }
            if st == STATUS_INFO_LENGTH_MISMATCH {
                let next_len = (ret_len as usize).max(buf.len() * 2).min(32 * 1024 * 1024);
                buf.resize(next_len, 0);
            } else {
                break;
            }
        }
        Vec::new()
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    fn threads() -> Vec<(u32, u64)> {
        Vec::new()
    }

    #[cfg(windows)]
    fn read() -> Option<Reading> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
        let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        let (mut idle, mut sys_kernel, mut sys_user) = (zero, zero, zero);
        // SAFETY: plain queries filling the FILETIMEs given.
        let ok = unsafe {
            GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) != 0
                && GetSystemTimes(&mut idle, &mut sys_kernel, &mut sys_user) != 0
        };
        // The PC's kernel time includes its idle time.
        ok.then(|| Reading {
            at: Instant::now(),
            process: ticks(kernel) + ticks(user),
            idle: ticks(idle),
            total: ticks(sys_kernel) + ticks(sys_user),
        })
    }
    #[cfg(not(windows))]
    fn read() -> Option<Reading> {
        None
    }

    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = read()?;
    match last.0 {
        Some(before) if now.at.duration_since(before.at).as_secs_f32() >= 1.0 => {
            let total = now.total.saturating_sub(before.total);
            let wall = now.at.duration_since(before.at).as_secs_f64() * 1e7;
            let threads = threads();
            if total > 0 {
                let busy = total.saturating_sub(now.idle.saturating_sub(before.idle));
                let process = now.process.saturating_sub(before.process);
                let pct = |part: u64| (part as f64 * 100.0 / total as f64).clamp(0.0, 100.0) as f32;
                let busiest = threads
                    .iter()
                    .filter_map(|&(id, t)| last.2.iter().find(|p| p.0 == id).map(|p| t.saturating_sub(p.1)))
                    .max();
                let one_core = busiest.map(|t| (t as f64 * 100.0 / wall).clamp(0.0, 100.0) as f32);
                last.1 = Some((pct(process), pct(busy), one_core));
            }
            last.0 = Some(now);
            last.2 = threads;
        }
        Some(_) => {}
        None => {
            last.0 = Some(now);
            last.2 = threads();
        }
    }
    last.1
}

pub(crate) use sampler::frame;
pub(super) use sampler::{drawn, off_present};

/// Frame times (ms) for the 1% low, 0.1% low, and longest frame. Uses
/// `select_nth_unstable_by` for the mean duration of the slowest fraction.
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    let mut samples: Vec<_> = times.collect();
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    samples.select_nth_unstable_by(one - 1, descending);
    let tail = &mut samples[..one];
    tail.sort_unstable_by(descending);
    Some([
        tail.iter().sum::<f32>() / one as f32,
        tail[..tenth].iter().sum::<f32>() / tenth as f32,
        tail[0],
    ])
}

#[cfg(test)]
#[test]
fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
    for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
        let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = frame_lows(times.iter().copied());
        if n < 100 {
            assert_eq!(got, None);
            continue;
        }
        times.sort_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
        assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
    use std::time::{Duration, Instant};

    use super::super::scene::{Align, Paint, Part, Rgb, Weight, area};
    use super::super::theme::neon;
    use super::super::{Content, CornerOutput, Place as OverlayPlace, Prepared, Scene, mark_shown, prepare_corner};
    use crate::hostmem::{Place, Pool};
    use super::{BUSY, COPIED, Ordering, PRESENTS, Size, TOGGLES, toggles};

    /// The frames the graph shows, a bar each.
    const GRAPH: usize = 128;
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the rate and the time are of: the last second's.
    const RATE_OVER_MS: f32 = 1000.0;
    /// The frames the lows and the longest frame are of: the last minute's.
    const LOWS_OVER_MS: f32 = 60_000.0;
    /// The samples of the presents' count the presented rate is over (the
    /// last second's, at [`REFRESH`]).
    const PRESENT_SAMPLES: usize = 5;

    /// What the panel is made from, kept while it shows.
    pub(super) struct Sampler {
        /// The [`TOGGLES`] it was started at: shown again, it starts anew.
        toggles: u32,
        last: Instant,
        /// The last frames' times, milliseconds, oldest first.
        times: VecDeque<f32>,
        /// The times of the last [`LOWS_OVER_MS`] of frames, oldest first,
        /// and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        /// The presents' count at the last refreshes, oldest first.
        presents: VecDeque<(Instant, u64)>,
    }

    impl Sampler {
        fn new(toggles: u32, now: Instant) -> Self {
            Self {
                toggles,
                last: now,
                times: VecDeque::with_capacity(GRAPH + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
            }
        }

        pub(super) fn switch_session(&mut self, toggles: u32) {
            self.toggles = toggles;
            // Force refresh on the very next present without discarding samples.
            self.refreshed = Some(self.last.checked_sub(REFRESH).unwrap_or(self.last));
        }

        /// Copies into previously used buffers when the worker has returned them.
        fn copy_from(&mut self, from: &Self) {
            self.toggles = from.toggles;
            self.last = from.last;
            self.minute_ms = from.minute_ms;
            self.refreshed = from.refreshed;
            self.times.clone_from(&from.times);
            self.minute.clone_from(&from.minute);
            self.presents.clone_from(&from.presents);
        }
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The latest work and last prepared upload for the current show of F9.
    /// Rasterization, memory queries, and D3D12 allocation all run outside
    /// this lock.
    #[derive(Default)]
    struct Work {
        session: u32,
        output: Option<CornerOutput>,
        pending: Option<Sampler>,
        spare: Option<Sampler>,
        drawn: Option<Prepared>,
        changed: bool,
    }

    static WORK: Mutex<Work> = Mutex::new(Work {
        session: 0,
        output: None,
        pending: None,
        spare: None,
        drawn: None,
        changed: false,
    });
    static WAKE: Condvar = Condvar::new();
    static WORKER: OnceLock<bool> = OnceLock::new();

    pub(in crate::overlay) fn off_present() -> bool {
        WORKER.get().copied().unwrap_or(false)
    }

    fn start_worker() -> bool {
        *WORKER.get_or_init(|| {
            match std::thread::Builder::new().name("rez-perf-overlay".into()).spawn(draw_panels) {
                Ok(_) => true,
                Err(error) => {
                    tracing::warn!(%error, "performance overlay: falling back to drawing on present");
                    false
                }
            }
        })
    }

    pub(in crate::overlay) fn drawn(output: CornerOutput) -> Option<Prepared> {
        let mut work = WORK.lock().unwrap_or_else(|e| e.into_inner());
        if Size::of(work.session) == Size::Off {
            return None;
        }
        if work.output == Some(output) {
            return work.drawn.clone();
        }
        work.output = Some(output);
        let previous = work.drawn.take();
        work.changed = true;
        WAKE.notify_one();
        drop(work);
        drop(previous);
        None
    }

    pub(super) fn clear() {
        let previous = {
            let mut work = WORK.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *work)
        };
        drop(previous);
    }

    fn stage(sampler: &Sampler) {
        let mut work = WORK.lock().unwrap_or_else(|e| e.into_inner());
        let new_session = work.session != sampler.toggles;
        work.session = sampler.toggles;
        let mut figures = work.pending.take().or_else(|| work.spare.take())
            .unwrap_or_else(|| Sampler::new(sampler.toggles, sampler.last));
        figures.copy_from(sampler);
        work.pending = Some(figures);
        work.changed = true;
        WAKE.notify_one();
        drop(work);
        if new_session {
            mark_shown(OverlayPlace::Corner);
        }
    }

    fn draw_panels() {
        let mut panel = None;
        loop {
            let (session, output, figures) = {
                let work = WORK.lock().unwrap_or_else(|e| e.into_inner());
                let mut work = WAKE.wait_while(work, |work| !work.changed).unwrap_or_else(|e| e.into_inner());
                work.changed = false;
                (work.session, work.output, work.pending.take())
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if let Some(figures) = &figures {
                    panel = Some((session, Content::Scene(std::sync::Arc::new(figures.panel()))));
                }
                let (made_for, panel) = panel.as_ref()?;
                if *made_for != session {
                    return None;
                }
                prepare_corner(panel, output?)
            }));
            let ready = result.unwrap_or_else(|_| {
                tracing::warn!("performance overlay: drawing panicked");
                None
            });
            let previous = {
                let mut work = WORK.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(figures) = figures
                    && work.spare.is_none()
                {
                    work.spare = Some(figures);
                }
                // A larger panel can fail to fit at the same output size.
                // Clear the previous upload even when preparation returns None.
                if work.session == session && work.output == output {
                    std::mem::replace(&mut work.drawn, ready)
                } else {
                    ready
                }
            };
            drop(previous);
        }
    }

    /// One of the title's frames reached the host's present (on either
    /// path).
    pub(crate) fn frame() {
        if Size::of(toggles()) == Size::Off {
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        if Size::of(t) == Size::Off {
            return;
        }
        let now = Instant::now();
        if held.as_ref().is_none_or(|s| s.toggles != t) {
            *held = Some(Sampler::new(t, now));
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            if s.times.len() > GRAPH {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        s.presents.push_back((now, PRESENTS.load(Ordering::Relaxed)));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        if start_worker() {
            stage(s);
        } else {
            super::super::show_in_corner(s.panel());
        }
    }

    /// A label in the overlay's language (`locales/`), English without one.
    fn tr(key: &str, en: &'static str) -> &'static str {
        rez_core::i18n::lookup(key).unwrap_or(en)
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    /// The card memory's figure (used, and the target) and whether it is over
    /// the budget.
    fn vram_text(used: u64, target: Option<u64>, budget: u64) -> (String, bool) {
        let over = used > budget;
        let used = gb(used);
        let text = match target.map(gb) {
            Some(target) => format!("{used:.1} GB  /  {} {target:.1}", tr("perf.target", "target")),
            None => format!("{used:.1} GB"),
        };
        (text, over)
    }

    /// A size as the pools give it: GB with a decimal from 1 GB on, else MB.
    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
    }

    /// A pool's colour on the neon panel.
    fn colour(pool: Pool) -> Rgb {
        match pool {
            Pool::Streamed => neon::GOLD,
            Pool::Textures => neon::PINK,
            Pool::Copies => neon::MINT,
            Pool::FedHeap => neon::CYAN,
            Pool::Geometry => neon::VIOLET,
            Pool::RayTracing => neon::RED,
            Pool::Bind => [45, 212, 191],
            Pool::FrameGen => [244, 114, 182],
            Pool::Sharpen => [134, 239, 172],
            Pool::RayReconstruction => [129, 140, 248],
            Pool::Upload => [163, 230, 53],
            Pool::ReadBack => [214, 178, 138],
            Pool::Diagnostics => [168, 159, 150],
            Pool::AliasPool => [253, 224, 71],
        }
    }

    /// A pool with less than this on the card has no entry of its own.
    const ROW_LEAST: u64 = 64 << 20;
    /// Entries of the pool legend (two to a line).
    const MOST_POOLS: usize = 8;

    /// The card's memory: used, the target, the budget, and it by the layer's
    /// pools, largest first.
    pub(super) struct Vram {
        used: u64,
        target: Option<u64>,
        budget: u64,
        /// Name, bytes and colour; the smaller ones are one entry.
        parts: Vec<(&'static str, u64, Rgb)>,
    }

    /// The pools of `used` bytes: the named ones of [`ROW_LEAST`] or more
    /// (with the heaps' free space), what no pool names, and the rest as one.
    fn pool_parts(mut parts: Vec<(&'static str, u64, Rgb)>, used: u64) -> Vec<(&'static str, u64, Rgb)> {
        let named: u64 = parts.iter().map(|p| p.1).sum();
        let unnamed = used.saturating_sub(named);
        if unnamed > 0 {
            parts.push((tr("perf.unnamed", "other"), unnamed, neon::LINE));
        }
        parts.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));
        let mut small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if parts.len() >= MOST_POOLS {
            small += parts.split_off(MOST_POOLS - 1).iter().map(|p| p.1).sum::<u64>();
        }
        if small > 0 {
            parts.push((tr("perf.smaller", "smaller ones"), small, neon::DIM));
        }
        parts
    }

    fn pools(used: u64) -> Vec<(&'static str, u64, Rgb)> {
        let a = crate::hostmem::now();
        let mut parts: Vec<(&'static str, u64, Rgb)> =
            a.largest(Place::Card).into_iter().map(|(p, bytes)| (p.name(), bytes, colour(p))).collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push((tr("perf.free", "heaps' free space"), a.free[Place::Card as usize], [74, 68, 92]));
        }
        pool_parts(parts, used)
    }

    /// Everything one drawing of the panel shows.
    #[derive(Default)]
    pub(super) struct Readout {
        full: bool,
        /// The title's rate and frame time over the last second.
        rate: Option<(f32, f32)>,
        /// The presented rate while frame generation runs.
        shown: Option<f64>,
        /// Render width and height, then output width and height.
        sizes: Option<[u32; 4]>,
        /// The graph's bars: height (0 to 1) and whether it is a hitch.
        bars: Vec<(f32, bool)>,
        /// The graph's top, milliseconds.
        top_ms: f32,
        /// 1% low, 0.1% low and longest frame, milliseconds.
        lows: Option<[f32; 3]>,
        passes: Option<crate::cardzones::pass_times::Snapshot>,
        /// Card busy percent and megabytes copied a frame.
        gpu: Option<(f32, f32)>,
        /// This process, the whole PC, and the busiest thread.
        cpu: Option<(f32, f32, Option<f32>)>,
        ram: u64,
        vram: Option<Vram>,
        /// Shared memory used and its budget, once it is used.
        shared: Option<(u64, u64)>,
        /// Label, value and colour (Reflex 2 Frame Warp, pipelines).
        extra: Vec<(&'static str, String, Rgb)>,
    }

    const WIDTH: f32 = 460.0;
    const PAD: f32 = 18.0;
    const INNER: f32 = WIDTH - 2.0 * PAD;

    fn card(scene: &mut Scene, y: f32, h: f32) {
        let a = area(10.0, y, WIDTH - 20.0, h);
        scene.rect(a, 10.0, Paint::Solid(neon::CARD));
        scene.border(a, 10.0, neon::LINE, 1.0);
    }

    fn meter(scene: &mut Scene, y: f32, label: &str, value: String, share: f32, from: Rgb, to: Rgb) {
        scene.text(PAD + 4.0, y, label, 15.0, Weight::Semibold, neon::DIM, Align::Left);
        scene.text(WIDTH - PAD - 4.0, y, value, 15.0, Weight::Mono, neon::IVORY, Align::Right);
        scene.rect(area(PAD + 4.0, y + 12.0, INNER - 8.0, 5.0), 2.5, Paint::Solid(neon::LINE));
        let w = (INNER - 8.0) * share.clamp(0.0, 1.0);
        if w >= 1.0 {
            scene.rect(area(PAD + 4.0, y + 12.0, w, 5.0), 2.5, Paint::Horizontal(from, to));
        }
    }

    fn sparkline(scene: &mut Scene, a: super::super::scene::Area, bars: &[(f32, bool)]) {
        let step = a.w / (GRAPH - 1) as f32;
        let point = |i: usize, height: f32| {
            [a.x + a.w - step * (bars.len() - 1 - i) as f32, a.y + a.h * (1.0 - height.clamp(0.0, 1.0))]
        };
        if let Some(&(height, hitch)) = bars.first() {
            let p = point(0, height);
            scene.segment(p, p, 1.8, if hitch { neon::RED } else { neon::PINK });
        }
        for (i, pair) in bars.windows(2).enumerate() {
            let from = point(i, pair[0].0);
            let to = point(i + 1, pair[1].0);
            scene.segment(from, to, 1.7, if pair[0].1 || pair[1].1 { neon::RED } else { neon::PINK });
        }
    }

    /// The panel of `r`.
    pub(super) fn draw(r: &Readout) -> Scene {
        let mut s = Scene::new(WIDTH, 100.0);
        s.text(PAD, 24.0, tr("perf.title", "Performance"), 21.0, Weight::Display, neon::IVORY, Align::Left);
        s.flow(WIDTH - PAD, 24.0, Align::Right, 0.0, vec![Part::Chip { text: "F9".into(), size: 13.0, colour: neon::PINK }]);
        let (rate, ms) = r.rate.map_or_else(
            || ("—".into(), "—".into()),
            |(rate, ms)| (format!("{rate:.0}"), format!("{ms:.1}")),
        );
        let low = r.lows.map_or_else(|| "—".into(), |l| format!("{:.0}", 1000.0 / l[0].max(0.001)));
        let headline = area(10.0, 44.0, WIDTH - 20.0, 61.0);
        s.rect(headline, 8.0, Paint::Horizontal(neon::CARD_LIFT, neon::CARD));
        s.border(headline, 8.0, neon::LINE, 0.85);
        s.text(PAD + 3.0, 58.0, "RENDERED FPS", 11.0, Weight::Bold, neon::DIM, Align::Left);
        s.text(PAD + 3.0, 84.0, rate, 34.0, Weight::Mono, neon::IVORY, Align::Left);

        let mut metrics = vec![
            (tr("perf.frame_ms", "Frame (ms)"), ms, neon::CYAN),
            (tr("perf.low1", "1% low"), low, neon::GOLD),
        ];
        if let Some(shown) = r.shown {
            metrics.push(("Output FPS", format!("{shown:.0}"), neon::MINT));
        }
        let details_x = 142.0;
        let width = (WIDTH - 10.0 - details_x) / metrics.len() as f32;
        for (i, (label, value, colour)) in metrics.into_iter().enumerate() {
            let x = details_x + width * i as f32;
            s.rect(area(x, 54.0, 1.0, 41.0), 0.0, Paint::Solid(neon::LINE));
            s.text_max(x + 10.0, 60.0, label, 11.0, Weight::Semibold, neon::DIM, width - 18.0);
            s.text_max(x + 10.0, 84.0, value, 21.0, Weight::Mono, colour, width - 18.0);
        }
        let mut y = 105.0;
        if let Some([rw, rh, ow, oh]) = r.sizes {
            s.text(PAD, y + 13.0, format!("{}  {rw}×{rh}  →  {ow}×{oh}", tr("perf.render", "RENDER")), 13.0, Weight::Mono, neon::TEXT, Align::Left);
            y += 23.0;
        }
        if !r.full {
            let chart = area(PAD + 2.0, y + 8.0, INNER - 4.0, 27.0);
            sparkline(&mut s, chart, &r.bars);
            let cpu = r.cpu.map_or_else(|| "—".into(), |(process, _, _)| format!("{process:.0}%"));
            let gpu = r.gpu.map_or_else(|| "—".into(), |(busy, _)| format!("{busy:.0}%"));
            let vram = r.vram.as_ref().map_or_else(|| "—".into(), |v| format!("{:.1} GB", gb(v.used)));
            for (i, (label, value)) in [("CPU", cpu), ("GPU", gpu), ("VRAM", vram)].into_iter().enumerate() {
                let x = PAD + i as f32 * (INNER / 3.0);
                s.flow(x, y + 54.0, Align::Left, 6.0, vec![
                    Part::Text { text: label.into(), size: 11.0, weight: Weight::Bold, colour: neon::DIM, spacing: 0.0 },
                    Part::Text { text: value, size: 13.0, weight: Weight::Mono, colour: neon::IVORY, spacing: 0.0 },
                ]);
            }
            return framed(s, y + 68.0);
        }
        y += 6.0;
        // Keep the distribution figures alongside the graph they describe.
        card(&mut s, y, 137.0);
        let graph_width = 277.0;
        let graph_right = PAD + graph_width;
        s.text(PAD + 4.0, y + 16.0, tr("perf.frame_time", "Frame time"), 14.0, Weight::Semibold, neon::TEXT, Align::Left);
        s.text(graph_right, y + 16.0, format!("{:.0} ms", r.top_ms), 13.0, Weight::Mono, neon::DIM, Align::Right);
        let base = y + 123.0;
        let plot_height = 88.0;
        let threshold_ms = 1000.0 / 30.0;
        if r.top_ms >= threshold_ms {
            let line = base - plot_height * threshold_ms / r.top_ms;
            s.rect(area(PAD, line, graph_width, 1.0), 0.0, Paint::Solid(neon::LINE));
        }
        sparkline(&mut s, area(PAD, base - plot_height, graph_width, plot_height), &r.bars);
        let stats_x = graph_right + 20.0;
        s.rect(area(graph_right + 9.0, y + 12.0, 1.0, 113.0), 0.0, Paint::Solid(neon::LINE));
        for (i, (label, colour)) in [
            (tr("perf.low1", "1% low"), neon::GOLD),
            (tr("perf.low01", "0.1% low"), neon::PINK),
            (tr("perf.longest", "longest"), neon::VIOLET),
        ].into_iter().enumerate() {
            let at = y + 17.0 + 41.0 * i as f32;
            let value = r.lows.map_or_else(|| "—".into(), |l| {
                let ms = l[i];
                format!("{:.0} fps  ·  {ms:.0} ms", 1000.0 / ms.max(0.001))
            });
            let width = WIDTH - PAD - stats_x;
            s.text_max(stats_x, at, label, 12.0, Weight::Semibold, neon::DIM, width);
            s.text_max(stats_x, at + 15.0, value, 13.0, Weight::Mono, colour, width);
        }
        y += 143.0;
        if let Some(sample) = &r.passes {
            let dropped = sample.dropped_queries.saturating_add(sample.dropped_labels);
            let missed = dropped != 0 || sample.unavailable_lists != 0;
            let show_cpu = sample.present.calls != 0;
            let detail_rows = usize::from(missed) + usize::from(show_cpu);
            let height = 34.0 + 19.0 * (sample.rows.len().max(1) + detail_rows) as f32;
            card(&mut s, y, height);
            s.text(PAD + 4.0, y + 15.0, tr("perf.passes", "GPU passes"), 14.0, Weight::Bold, neon::IVORY, Align::Left);
            let unit = if sample.partial {
                tr("perf.partial_ms", "Partial · ms/frame")
            } else {
                tr("perf.pass_ms", "ms / rendered frame")
            };
            s.text(WIDTH - PAD - 4.0, y + 15.0, unit, 12.0, Weight::Mono,
                   if sample.partial { neon::AMBER } else { neon::DIM }, Align::Right);
            if sample.rows.is_empty() {
                s.text(PAD + 4.0, y + 35.0, tr("perf.no_pass", "No completed GPU samples"),
                       13.0, Weight::Regular, neon::DIM, Align::Left);
            }
            for (i, (q, label, ms)) in sample.rows.iter().enumerate() {
                let row = y + 36.0 + i as f32 * 19.0;
                let (tag, colour) = if *q == 0 { ("G", neon::PINK) } else { ("C", neon::VIOLET) };
                s.text(PAD + 4.0, row, tag, 13.0, Weight::Mono, colour, Align::Left);
                s.text_max(PAD + 24.0, row, label.as_str(), 13.0, Weight::Regular, neon::TEXT, INNER - 112.0);
                s.text(WIDTH - PAD - 4.0, row, format!("{ms:.2}"), 14.0, Weight::Mono, neon::IVORY, Align::Right);
            }
            let mut detail = y + 36.0 + 19.0 * sample.rows.len().max(1) as f32;
            if show_cpu {
                s.text(PAD + 4.0, detail, tr("perf.cpu_present", "CPU Present avg / max"), 13.0, Weight::Regular, neon::DIM, Align::Left);
                s.text(WIDTH - PAD - 4.0, detail, format!("{:.2} / {:.2} ms", sample.present.average_ms(),
                    sample.present.longest_us as f64 / 1000.0),
                    13.0, Weight::Mono, neon::IVORY, Align::Right);
                detail += 19.0;
            }
            if missed {
                s.text(PAD + 4.0, detail, tr("perf.dropped_pass", "Dropped marks / lists"), 13.0, Weight::Regular, neon::AMBER, Align::Left);
                s.text(WIDTH - PAD - 4.0, detail, format!("{} / {}", dropped, sample.unavailable_lists),
                    13.0, Weight::Mono, neon::IVORY, Align::Right);
            }
            y += height + 6.0;
        }
        // Processors.
        let mut meters: Vec<(&str, String, f32, bool)> = Vec::new();
        if let Some((busy, copied)) = r.gpu {
            meters.push(("GPU", format!("{busy:.0}%   {copied:.0} MB/frame"), busy / 100.0, false));
        }
        if let Some((own, pc, busiest)) = r.cpu {
            meters.push(("CPU", format!("{own:.0}%   PC {pc:.0}%"), pc / 100.0, pc >= 90.0));
            if let Some(b) = busiest {
                meters.push((tr("perf.busiest", "busiest thread"), format!("{b:.0}%"), b / 100.0, b >= 90.0));
            }
        }
        if !meters.is_empty() {
            card(&mut s, y, 10.0 + 32.0 * meters.len() as f32);
            let mut at = y + 17.0;
            for (label, value, share, hot) in meters {
                let (from, to) = if hot { (neon::AMBER, neon::RED) } else { (neon::VIOLET, neon::CYAN) };
                meter(&mut s, at, label, value, share, from, to);
                at += 32.0;
            }
            y += 16.0 + 32.0 * ((r.gpu.is_some() as u8 + r.cpu.map_or(0, |c| 1 + c.2.is_some() as u8)) as f32);
        }
        // Memory: the card's by pools, the process's, and what is shared.
        if let Some(v) = &r.vram {
            let lines = v.parts.len().div_ceil(2) as f32;
            let h = 76.0 + 19.0 * lines;
            card(&mut s, y, h);
            let (text, over) = vram_text(v.used, v.target, v.budget);
            s.text(PAD + 4.0, y + 17.0, "VRAM", 15.0, Weight::Bold, neon::GOLD, Align::Left);
            s.text(WIDTH - PAD - 4.0, y + 17.0, text, 14.0, Weight::Mono, if over { neon::RED } else { neon::IVORY }, Align::Right);
            let scale = v.budget.max(v.used).max(1) as f32;
            let bar = area(PAD + 4.0, y + 31.0, INNER - 8.0, 9.0);
            s.rect(bar, 4.0, Paint::Solid(neon::LINE));
            let mut x = bar.x;
            for &(_, bytes, c) in &v.parts {
                let w = (bytes as f32 / scale * bar.w).min(bar.x + bar.w - x);
                if w > 0.3 {
                    s.rect(area(x, bar.y, w, bar.h), 0.0, Paint::Solid(c));
                    x += w;
                }
            }
            let mark = bar.x + (v.budget as f32 / scale).min(1.0) * bar.w - 1.0;
            s.rect(area(mark, bar.y - 3.0, 2.0, bar.h + 6.0), 0.0, Paint::Solid(neon::AMBER));
            s.text(PAD + 4.0, y + 54.0, format!("{} {:.1} GB", tr("perf.budget", "DXGI budget"), gb(v.budget)), 13.0, Weight::Mono, neon::DIM, Align::Left);
            s.text(WIDTH - PAD - 4.0, y + 54.0, format!("RAM {:.1} GB", gb(r.ram)), 13.0, Weight::Mono, neon::TEXT, Align::Right);
            for (i, &(name, bytes, c)) in v.parts.iter().enumerate() {
                let x = PAD + 4.0 + (i % 2) as f32 * (INNER / 2.0);
                let row = y + 74.0 + 19.0 * (i / 2) as f32;
                s.rect(area(x, row - 4.0, 8.0, 8.0), 4.0, Paint::Solid(c));
                s.text_max(x + 13.0, row, name, 13.0, Weight::Regular, neon::TEXT, INNER / 2.0 - 78.0);
                s.text(x + INNER / 2.0 - 14.0, row, size(bytes), 13.0, Weight::Mono, neon::DIM, Align::Right);
            }
            y += h + 6.0;
        }
        // The rest, one line each.
        let mut rows = r.extra.clone();
        if let Some((used, budget)) = r.shared {
            let c = if used > budget { neon::RED } else { neon::IVORY };
            rows.insert(0, (tr("perf.shared", "shared"), format!("{:.1} / {:.1} GB", gb(used), gb(budget)), c));
        }
        if r.vram.is_none() {
            rows.insert(0, ("RAM", format!("{:.1} GB", gb(r.ram)), neon::IVORY));
        }
        if !rows.is_empty() {
            let h = 12.0 + 22.0 * rows.len() as f32;
            card(&mut s, y, h);
            for (i, (label, value, c)) in rows.into_iter().enumerate() {
                let row = y + 17.0 + 22.0 * i as f32;
                s.text(PAD + 4.0, row, label, 14.0, Weight::Regular, neon::DIM, Align::Left);
                s.text(WIDTH - PAD - 4.0, row, value, 14.0, Weight::Mono, c, Align::Right);
            }
            y += h;
        }
        framed(s, y)
    }

    /// The scene `body` ending at `bottom`, with its ground and neon edge.
    fn framed(body: Scene, bottom: f32) -> Scene {
        let mut s = Scene::new(WIDTH, (bottom + 10.0).ceil());
        let all = area(0.0, 0.0, s.width, s.height);
        s.rect(all, 0.0, Paint::Vertical(neon::GROUND_TOP, neon::GROUND));
        s.border(all, 0.0, neon::LINE, 1.0);
        s.rect(area(1.0, 1.0, s.width - 2.0, 1.0), 0.0, Paint::Horizontal(neon::PINK, neon::MAGENTA));
        s.items.extend(body.items);
        s
    }

    impl Sampler {
        fn readout(&self) -> Readout {
            // The title's frames: the last second's rate and frame time, and
            // what the swap chain was given while frame generation runs.
            let each = crate::dlssfg::generated_each();
            let xess = crate::xefg::status().map(|(_, shown_each)| shown_each);
            let shown = match (self.presents.front(), self.presents.back()) {
                (Some(&(t0, c0)), Some(&(t1, c1))) if (each > 0 || xess.is_some()) && t1 > t0 => {
                    let rate = (c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64();
                    Some(match xess {
                        Some(shown_each) => rate * f64::from(shown_each),
                        None => rate,
                    })
                }
                _ => None,
            };
            let (mut n, mut sum) = (0u32, 0.0f32);
            // At high frame rates the graph covers less than one second.
            for &ms in self.minute.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            let mut r = Readout {
                full: Size::of(self.toggles) == Size::Full,
                rate: (n > 0).then(|| (n as f32 * 1000.0 / sum, sum / n as f32)),
                shown,
                sizes: crate::dlss::dispatch_sizes(),
                lows: super::frame_lows(self.minute.iter().copied()),
                ..Readout::default()
            };
            // The graph, its top the longest frame (at least 33.3 ms, a frame
            // at 30 fps); a bar half again as long as the median is a hitch.
            let mut sorted: Vec<f32> = self.times.iter().copied().collect();
            sorted.sort_by(f32::total_cmp);
            let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
            r.top_ms = sorted.last().copied().unwrap_or(0.0).max(1000.0 / 30.0);
            r.bars = self.times.iter().map(|&ms| ((ms / r.top_ms).clamp(0.0, 1.0), ms > 1.5 * median)).collect();
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            r.gpu = (!busy.is_nan()).then_some((busy, copied));
            r.cpu = super::cpu_percent();
            r.ram = crate::host::private_resident();
            if let Some(g) = crate::host::host().and_then(|h| h.video_memory_groups()) {
                let target = crate::cardmem::figures().map(|f| f.target());
                r.vram = Some(Vram { used: g[0][1], target, budget: g[0][0], parts: if r.full { pools(g[0][1]) } else { Vec::new() } });
                r.shared = (g[1][1] >= 1 << 29).then_some((g[1][1], g[1][0]));
            }
            if !r.full {
                return r;
            }
            r.passes = crate::cardzones::pass_times::read();
            // Reflex 2 Frame Warp metrics (only when enabled).
            if let Some(fw) = crate::framewarp::overlay_stats() {
                r.extra.extend(framewarp_rows(fw));
            }
            // Host pipelines made and loaded so far; while any is being made,
            // those being made now and those queued behind them.
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            r.extra.push((tr("perf.pipelines", "pipelines"), format!("{}", made + loaded), neon::IVORY));
            // Made after the start's queue drained: all, and those a title
            // thread waited for.
            if let Some((in_play, by_title)) = crate::pipeline::made_in_play() {
                let c = if in_play == 0 { neon::MINT } else { neon::AMBER };
                r.extra.push((tr("perf.in_play", "made in play"), format!("{in_play} ({by_title} waited)"), c));
            }
            if waiting > 0 {
                r.extra.push((
                    tr("perf.compiling", "compiling"),
                    format!("{making} now, {} queued", waiting.saturating_sub(making)),
                    neon::AMBER,
                ));
            }
            r
        }

        fn panel(&self) -> Scene {
            draw(&self.readout())
        }
    }

    /// The Reflex 2 Frame Warp lines.
    fn framewarp_rows(fw: crate::framewarp::OverlayStats) -> Vec<(&'static str, String, Rgb)> {
        let mut out = Vec::with_capacity(2);
        if fw.missing_dll {
            out.push(("frame warp", "no latewarp DLL".into(), neon::AMBER));
            return out;
        }
        if !fw.trusted {
            out.push(("frame warp", "calibrating".into(), neon::DIM));
            return out;
        }
        if fw.backend == 0 && fw.warped_frames == 0 {
            out.push(("frame warp", "Reflex 2 ready".into(), neon::DIM));
            return out;
        }
        out.push(("frame warp", "Reflex 2".into(), neon::MINT));
        out.push(("input age", format!("{:.1} ms", fw.age_ms), neon::IVORY));
        let gpu_ms = fw.gpu_us as f64 / 1000.0;
        out.push(("warp gpu", format!("{gpu_ms:.2} ms  {:.1} deg", fw.warp_deg), neon::IVORY));
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::framewarp::OverlayStats;

        #[test]
        fn vram_text_distinguishes_the_target_from_the_budget() {
            assert_eq!(vram_text(10 << 30, Some(8 << 30), 9 << 30), ("10.0 GB  /  target 8.0".into(), true));
            assert!(!vram_text(9 << 30, Some(8 << 30), 9 << 30).1);
            assert_eq!(vram_text(8 << 30, None, 9 << 30).0, "8.0 GB");
        }

        #[test]
        fn pool_parts_keep_the_large_ones_and_add_up_the_rest() {
            let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
            let mut parts: Vec<_> = names.iter().map(|&n| (n, 1u64 << 30, neon::GOLD)).collect();
            parts.push(("tiny", 1 << 20, neon::GOLD));
            let used = (10u64 << 30) + (1 << 20);
            let out = pool_parts(parts, used);
            assert_eq!(out.len(), MOST_POOLS);
            assert_eq!(out.iter().map(|p| p.1).sum::<u64>(), used);
        }

        #[test]
        fn headline_uses_a_second_even_when_the_graph_holds_less() {
            let mut s = Sampler::new(Size::Simple as u32, Instant::now());
            // A 100 ms outlier immediately before the window must stay out.
            s.minute.push_back(100.0);
            s.minute.extend([10.0; 40]);
            s.minute.extend([5.0; 120]);
            s.times.extend([5.0; GRAPH]);
            let (rate, ms) = s.readout().rate.unwrap();
            assert_eq!((format!("{rate:.0}"), format!("{ms:.1}")), ("160".into(), "6.2".into()));

            // At startup only the available intervals contribute.
            s.minute = VecDeque::from([20.0, 30.0]);
            s.times.clone_from(&s.minute);
            assert_eq!(s.readout().rate.unwrap().0.round(), 40.0);
            assert!(s.panel().texts().contains("F9"));
        }

        /// The panel with made-up figures, written to `REZ_UI_SNAPSHOT`.
        #[test]
        fn snapshot_of_the_performance_panel() {
            let readout = |full| Readout {
                full,
                rate: Some((58.4, 17.1)),
                shown: Some(116.0),
                sizes: Some([1707, 960, 2560, 1440]),
                bars: (0..GRAPH).map(|i| if i % 37 == 36 { (0.92, true) } else { (0.42 + (i * 13 % 17) as f32 * 0.008, false) }).collect(),
                top_ms: 40.0,
                lows: Some([24.0, 31.0, 38.0]),
                passes: full.then(|| crate::cardzones::pass_times::Snapshot {
                    partial: false,
                    rows: (0..5).map(|i| (i % 2, format!("phase {i}: example pass"), 5.0 - i as f64)).collect(),
                    ..Default::default()
                }),
                gpu: Some((97.0, 12.0)),
                cpu: Some((41.0, 55.0, Some(93.0))),
                ram: 9 << 30,
                vram: Some(Vram {
                    used: 11 << 30,
                    target: Some(13 << 30),
                    budget: 15 << 30,
                    parts: pool_parts(
                        [Pool::Streamed, Pool::Textures, Pool::Geometry, Pool::RayTracing, Pool::Copies, Pool::FrameGen]
                            .into_iter()
                            .enumerate()
                            .map(|(i, p)| (p.name(), (4u64 << 30) >> i.min(4), colour(p)))
                            .collect(),
                        11 << 30,
                    ),
                }),
                shared: None,
                extra: vec![("pipelines", "4821".into(), neon::IVORY), ("made in play", "0 (0 waited)".into(), neon::MINT)],
            };
            for full in [false, true] {
                let scene = draw(&readout(full));
                assert!(scene.height < 900.0, "{}", scene.height);
                if let Ok(dir) = std::env::var("REZ_UI_SNAPSHOT") {
                    let name = if full { "f9-full.png" } else { "f9-simple.png" };
                    std::fs::write(std::path::Path::new(&dir).join(name), super::super::super::scene::snapshot(&scene, 1.0)).unwrap();
                }
            }
        }

        #[test]
        fn framewarp_overlay_rows_cover_every_state() {
            let stats = |backend, missing_dll, trusted, warped_frames| OverlayStats {
                backend,
                missing_dll,
                trusted,
                gpu_us: 120,
                age_ms: 21.6,
                warp_deg: 1.4,
                warped_frames,
            };
            assert_eq!(framewarp_rows(stats(0, true, false, 0))[0].1, "no latewarp DLL");
            assert_eq!(framewarp_rows(stats(0, false, false, 0))[0].1, "calibrating");
            assert_eq!(framewarp_rows(stats(1, false, true, 100)).len(), 3);
        }
    }
}
