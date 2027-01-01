//! Giving memory back: what only drawing needs while the window stays hidden (minimized or in
//! the tray), on Linux what's been freed, and on Windows what's in memory without being used,
//! whenever that has grown.

use std::time::Duration;
#[cfg(any(windows, test))]
use std::time::Instant;

/// How long the window stays hidden before memory is given back: long enough that a quick
/// minimize and restore never pays for reloading covers.
pub const AFTER: Duration = Duration::from_secs(60);

/// Ask the OS to page out what the process isn't using now. Only the working set shrinks:
/// nothing is freed, and what's used again comes back from memory (the standby list), not
/// the disk, unless the PC runs short.
pub fn working_set() {
    #[cfg(windows)]
    {
        use windows::Win32::System::{Memory::{SETPROCESSWORKINGSETSIZEEX_FLAGS, SetProcessWorkingSetSizeEx}, Threading::GetCurrentProcess};
        // (SIZE_T)-1 for both: "removes as many pages as possible from the working set".
        if let Err(e) = unsafe { SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, SETPROCESSWORKINGSETSIZEEX_FLAGS(0)) } {
            log::debug!("trimming the working set: {e}");
        }
    }
}

/// Linux: give the system back the freed memory glibc still keeps, for right after something
/// big was freed. `trim_heap_periodically` gets to the rest, and says why it's kept.
pub fn heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: takes no pointers; glibc locks each heap while it trims it.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Windows Defender reads the whole app some 20 to 30 s after it starts: a trim before that is
/// undone at once.
#[cfg(windows)]
const START: Duration = Duration::from_secs(15);
/// How often the memory in use is looked at.
#[cfg(windows)]
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// Grown by this much since it last settled, it's worth paging out.
#[cfg(any(windows, test))]
const GROWN: usize = 6 << 20;
/// Still changing by more than this from one look to the next, something is loading: later.
#[cfg(any(windows, test))]
const MOVING: usize = 2 << 20;
/// What's really in use is back this long after a trim.
#[cfg(any(windows, test))]
const SETTLE: Duration = Duration::from_secs(20);
/// The least and the most time between two trims. One that didn't help doubles it.
#[cfg(any(windows, test))]
const WAIT: (Duration, Duration) = (Duration::from_secs(30), Duration::from_secs(600));
/// With this much of the PC's memory in use (%), Windows trims every process itself, and
/// what's paged out may really go to the disk.
#[cfg(windows)]
const PC_FULL: u32 = 85;

/// Page out what isn't used each time the memory in use has grown: what starting up, a song
/// change or a page needed only once, and what another program reading the app's memory (a
/// virus scan reads all of it) brought back in. On its own thread, for as long as the app runs.
pub fn watch() {
    #[cfg(windows)]
    {
        let spawned = std::thread::Builder::new().name("memory-trim".into()).spawn(|| {
            std::thread::sleep(START);
            let mut watch = Watch::new(Instant::now());
            loop {
                std::thread::sleep(LOOK_EVERY);
                // Windows before 10 22H2 can't say.
                let Some(used) = in_use() else { return };
                if watch.due(used, Instant::now()) && pc_memory_load().is_some_and(|load| load < PC_FULL) {
                    log::debug!("memory: {:.1} MB in use, trimming", used as f64 / (1 << 20) as f64);
                    working_set();
                    watch.trimmed(used, Instant::now());
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("no memory trimming: {e}");
        }
    }
}

/// When to trim, from the memory in use at each look.
#[cfg(any(windows, test))]
struct Watch {
    /// When it was last trimmed (at first, when the app started).
    last: Instant,
    /// What was in use then, until it has settled.
    before: Option<usize>,
    /// What was in use once it settled after a trim that helped. `None` until one does: a trim
    /// just before a virus scan says nothing about what the app needs.
    settled: Option<usize>,
    /// At the last look.
    seen: usize,
    wait: Duration,
}

#[cfg(any(windows, test))]
impl Watch {
    fn new(now: Instant) -> Self {
        Self { last: now, before: None, settled: None, seen: 0, wait: WAIT.0 }
    }

    fn due(&mut self, used: usize, now: Instant) -> bool {
        let moving = used.abs_diff(self.seen) > MOVING;
        self.seen = used;
        let since = now.duration_since(self.last);
        if since < SETTLE || moving {
            return false;
        }
        if let Some(before) = self.before.take() {
            if used + GROWN / 2 > before {
                // Nearly all of it came back. Either it's in use, or something read it all
                // just then: try again, but ever less often.
                self.wait = (self.wait * 2).min(WAIT.1);
            } else {
                (self.settled, self.wait) = (Some(used), WAIT.0);
            }
        }
        since >= self.wait && self.settled.is_none_or(|settled| used > settled + GROWN)
    }

    fn trimmed(&mut self, used: usize, now: Instant) {
        (self.last, self.before) = (now, Some(used));
    }
}

/// The memory only this process has in RAM: Task Manager's Memory column.
#[cfg(windows)]
fn in_use() -> Option<usize> {
    use windows::Win32::System::{ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2}, Threading::GetCurrentProcess};
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX2 { cb: size, ..Default::default() };
    // SAFETY: the struct is as large as said, and starts as `PROCESS_MEMORY_COUNTERS` does.
    let read = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), size) }.as_bool();
    // Windows before 10 22H2 takes the larger struct too, and leaves this field at 0.
    read.then_some(counters.PrivateWorkingSetSize).filter(|&used| used > 0)
}

/// How much of the PC's memory is in use, in %.
#[cfg(windows)]
fn pc_memory_load() -> Option<u32> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the struct says its own size.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    Some(status.dwMemoryLoad)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks every 5 s at `used(secs, trims so far)` MB: when it was trimmed.
    fn trims(secs: u64, used: impl Fn(u64, usize) -> usize) -> Vec<u64> {
        let start = Instant::now();
        let (mut watch, mut at) = (Watch::new(start), Vec::new());
        for t in (5..=secs).step_by(5) {
            let used = used(t, at.len()) << 20;
            let now = start + Duration::from_secs(t);
            if watch.due(used, now) {
                watch.trimmed(used, now);
                at.push(t);
            }
        }
        at
    }

    #[test]
    fn trims_after_starting_and_then_only_once_it_has_grown() {
        assert_eq!(trims(600, |_, n| if n == 0 { 69 } else { 27 }), [30]);
        // A song at 100 s: 11 MB more, for good.
        assert_eq!(trims(600, |t, n| match n { 0 => 69, 1 if t >= 100 => 38, _ => 27 }), [30, 105]);
    }

    #[test]
    fn tries_again_after_a_scan_brought_it_all_back() {
        // Scanned right after the first trim, and again at 200 s.
        assert_eq!(trims(600, |t, n| match n { 0 | 1 => 80, 2 if t >= 200 => 82, _ => 27 }), [30, 90, 205]);
    }

    #[test]
    fn waits_while_it_is_still_loading() {
        assert_eq!(trims(100, |t, n| if n == 0 { 20 + t as usize } else { 27 }), Vec::<u64>::new());
    }

    #[test]
    fn leaves_what_is_really_in_use_alone() {
        // All of it is back within 20 s, and it goes on growing: fewer and fewer trims.
        let at = trims(3600, |t, _| 80 + t as usize / 20);
        assert!(at.len() < 10, "{at:?}");
    }
}
