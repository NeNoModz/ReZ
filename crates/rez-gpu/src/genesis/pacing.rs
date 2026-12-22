//! CPU waits for blocking title frame events. The frame clock owns the
//! deadline, tick and token. Generated pictures have their own pacers.

use std::time::{Duration, Instant};

/// The launcher's "unlimited" value is 240. Leave title defaults, very
/// short intervals and immediate catch-up events alone.
pub(crate) fn use_deadline(
    fps: Option<u32>,
    interval: Duration,
    wait: Duration,
) -> bool {
    matches!(fps, Some(1..=120)) && interval >= Duration::from_micros(8_333) && !wait.is_zero()
}

const MIN_TAIL: Duration = Duration::from_micros(350);
const GUARD: Duration = Duration::from_micros(200);
const DECAY: Duration = Duration::from_micros(25);

/// Track the recent peak wake-up delay plus a guard. Reduce spin time
/// gradually on a quiet machine, restore the full margin on a missed tick.
fn next_tail(tail: Duration, late: Duration, maximum: Duration) -> Duration {
    if late >= tail {
        return maximum;
    }
    tail.saturating_sub(DECAY)
        .max(late.saturating_add(GUARD))
        .max(MIN_TAIL)
        .min(maximum)
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, SYNCHRONIZATION_SYNCHRONIZE,
        SetWaitableTimer, TIMER_MODIFY_STATE, WaitForSingleObject,
    };

    const MIN_PARK: Duration = Duration::from_micros(100);

    /// An auto-reset timer belongs to one waiting thread. Concurrent event
    /// kinds cannot rearm another thread's timer or take its wakeup.
    struct Timer {
        handle: HANDLE,
        tail: Cell<Option<Duration>>,
    }

    impl Timer {
        fn new() -> Self {
            // SAFETY: unnamed timer with no caller-owned pointers. Unsupported
            // systems return null and use the original sleep margin.
            let handle = unsafe {
                CreateWaitableTimerExW(
                    std::ptr::null(),
                    std::ptr::null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    SYNCHRONIZATION_SYNCHRONIZE | TIMER_MODIFY_STATE,
                )
            };
            Self {
                handle,
                tail: Cell::new(None),
            }
        }

        fn park(&self, deadline: Instant, maximum: Duration) -> bool {
            if self.handle.is_null() {
                return false;
            }
            let tail = self.tail.get().unwrap_or(maximum);
            let start = Instant::now();
            let park = deadline
                .saturating_duration_since(start)
                .saturating_sub(tail);
            if park < MIN_PARK {
                return true;
            }
            // Relative due time, rounded down to 100 ns units. Keep a finite
            // fallback timeout even if the OS fails to deliver a timer signal.
            let due = -((park.as_nanos() / 100).min(i64::MAX as u128) as i64);
            let timeout = (park.as_millis() + 2).min(u128::from(u32::MAX - 1)) as u32;
            // SAFETY: live thread-local timer, one-shot, no callback. The
            // kernel consumes the due time before SetWaitableTimer returns.
            let fired = unsafe {
                SetWaitableTimer(self.handle, &due, 0, None, std::ptr::null(), 0) != 0
                    && WaitForSingleObject(self.handle, timeout) == WAIT_OBJECT_0
            };
            if fired {
                let late = start.elapsed().saturating_sub(park);
                self.tail.set(Some(next_tail(tail, late, maximum)));
            } else {
                self.tail.set(None);
            }
            fired
        }
    }

    impl Drop for Timer {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                // SAFETY: this thread owns the only handle and has finished waiting.
                unsafe { CloseHandle(self.handle) };
            }
        }
    }

    pub(super) fn park(deadline: Instant, maximum: Duration) -> bool {
        thread_local! {
            static TIMER: Timer = Timer::new();
        }
        TIMER
            .try_with(|timer| timer.park(deadline, maximum))
            .unwrap_or(false)
    }
}

pub(crate) fn wait_until(deadline: Instant, maximum: Duration) {
    // Inside the original spin window, avoid timer setup and wake jitter.
    #[cfg(windows)]
    let parked = deadline.saturating_duration_since(Instant::now()) <= maximum
        || native::park(deadline, maximum);
    #[cfg(not(windows))]
    let parked = false;
    if !parked {
        // An unsuccessful wait may have consumed some or all of the budget.
        let left = deadline.saturating_duration_since(Instant::now());
        if left > maximum {
            std::thread::sleep(left - maximum);
        }
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: Duration = Duration::from_micros(1500);

    #[test]
    fn positive_capped_waits_keep_the_tick_deadline() {
        let interval = Duration::from_micros(16_667);
        for fps in [None, Some(0), Some(240)] {
            assert!(!use_deadline(fps, interval, interval));
        }
        for fps in [20, 30, 40, 60, 120] {
            let frame = Duration::from_micros(1_000_000 / fps);
            let cap = Some(fps as u32);
            assert!(use_deadline(cap, frame, frame));
            assert!(!use_deadline(cap, frame, Duration::ZERO));
            for short in [Duration::from_nanos(1), Duration::from_millis(1), MAX] {
                assert!(use_deadline(cap, frame, short));
            }
            assert!(!use_deadline(cap, Duration::from_micros(4167), frame));
        }
    }

    #[test]
    fn reliable_wakes_reduce_spin_and_late_wakes_restore_headroom() {
        let mut tail = MAX;
        for _ in 0..120 {
            tail = next_tail(tail, Duration::from_micros(50), MAX);
        }
        assert_eq!(tail, MIN_TAIL);
        tail = next_tail(tail, Duration::from_micros(300), MAX);
        assert_eq!(tail, Duration::from_micros(500));
        assert_eq!(next_tail(tail, tail, MAX), MAX);
        assert_eq!(next_tail(tail, Duration::MAX, MAX), MAX);
    }

    #[test]
    fn waits_never_release_before_the_original_deadline() {
        let past = Instant::now();
        wait_until(past, MAX);
        for us in [50, 350, 1500, 2500, 4000] {
            let deadline = Instant::now() + Duration::from_micros(us);
            wait_until(deadline, MAX);
            assert!(Instant::now() >= deadline);
        }
    }
}
