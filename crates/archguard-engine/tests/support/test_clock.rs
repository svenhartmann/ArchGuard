//! CPU time of the calling thread, so growth-ratio tests do not depend on machine load.
//! One file: the engine (`src/lib.rs`, integration targets) and archguard-search, -analysis, -core
//! include it by `#[path]`; flow-common and report carry the dev-dependencies for it.
//! Only the calling thread counts: do not measure code that starts worker threads.
#![allow(dead_code)]

use std::time::Duration;

#[cfg(unix)]
fn now() -> Duration {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

#[cfg(windows)]
fn now() -> Duration {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentThread, GetThreadTimes},
    };
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut c, mut e, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: the pseudo handle of the current thread and four valid out pointers.
    let ok = unsafe { GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut kernel, &mut user) };
    assert_ne!(ok, 0, "GetThreadTimes failed");
    let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    Duration::from_nanos((ticks(kernel) + ticks(user)) * 100) // 100 ns units
}

/// CPU time the calling thread spends in `f`.
pub fn cpu(f: impl FnOnce()) -> Duration {
    let start = now();
    f();
    now() - start
}

/// Seconds of CPU time of the fastest of `runs` runs of `f`.
pub fn fastest(runs: usize, mut f: impl FnMut()) -> f64 {
    (0..runs)
        .map(|_| cpu(&mut f).as_secs_f64())
        .fold(f64::MAX, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spin(n: u64) -> u64 {
        (0..n).fold(0, |a, i| std::hint::black_box(a ^ i.wrapping_mul(31)))
    }

    #[test]
    fn busy_work_counts_in_proportion_and_sleeping_does_not() {
        let small = fastest(3, || {
            spin(20_000_000);
        });
        let large = fastest(3, || {
            spin(40_000_000);
        });
        let ratio = large / small;
        assert!((1.5..2.7).contains(&ratio), "ratio {ratio}");
        let slept = cpu(|| std::thread::sleep(Duration::from_millis(200)));
        assert!(slept < Duration::from_millis(20), "{slept:?}");
    }
}
