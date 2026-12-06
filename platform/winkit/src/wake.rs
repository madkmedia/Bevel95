//! A thread's wake-up call: an event another thread sets so that a thread asleep in a wait wakes at
//! once (the review of 2026-12-06, finding 4: a folder reader told to stop slept on, holding its
//! folder open, for up to half a second). Auto-reset: one set wakes one wait, or the next one.

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

/// One wake-up event, until dropped.
pub struct Wake {
    event: HANDLE,
}

// SAFETY: an event handle may be set, waited on and closed from any thread.
unsafe impl Send for Wake {}
// SAFETY: as above; nothing else is shared.
unsafe impl Sync for Wake {}

impl Wake {
    /// A new event, not set. None when Windows gives none (then the caller sleeps as before).
    pub fn new() -> Option<Wake> {
        // SAFETY: an unnamed auto-reset event, not set.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        (!event.is_null()).then_some(Wake { event })
    }

    /// Wakes the thread waiting on it (or its next wait).
    pub fn set(&self) {
        // SAFETY: our own event, open while `self` lives.
        unsafe { SetEvent(self.event) };
    }

    /// The event, for a wait on several things at once.
    pub fn handle(&self) -> HANDLE {
        self.event
    }

    /// Sleeps up to `ms`, less when set meanwhile; true when it was set.
    pub fn sleep(&self, ms: u32) -> bool {
        // SAFETY: our own event.
        unsafe { WaitForSingleObject(self.event, ms) == WAIT_OBJECT_0 }
    }
}

impl Drop for Wake {
    fn drop(&mut self) {
        // SAFETY: our own handle, closed once.
        unsafe { CloseHandle(self.event) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A set from another thread ends a long sleep at once; an unset one sleeps its time.
    #[test]
    fn a_set_ends_the_sleep_at_once() {
        let wake = std::sync::Arc::new(Wake::new().unwrap());
        let other = wake.clone();
        let started = std::time::Instant::now();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            other.set();
        });
        assert!(wake.sleep(5_000));
        assert!(started.elapsed() < std::time::Duration::from_millis(2_000));
        t.join().unwrap();
        assert!(!wake.sleep(20), "auto-reset: the set was used up");
    }
}
