//! Giving memory back while the window stays hidden (minimized or in the tray).

use std::time::Duration;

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
