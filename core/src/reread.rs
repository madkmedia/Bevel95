//! When a folder is read again: the pacing shared by the folder windows' readers and the desktop's
//! (the review of the hardening round, 2026-12-03, B2). Windows' word that a folder changed only
//! makes a reading come sooner, never more often than once a second: a busy folder (a download being
//! written, a build folder) sends a storm of changes, which is gathered into one reading after the
//! changes stop for a moment or after a second, whichever comes first. Without Windows' word (a
//! drive that is not watched, a watch that failed) the folder is read every `timed` interval.
//!
//! Times are milliseconds from any fixed start; nothing here reads a clock.

/// The least time between two readings, however many changes come.
pub const MIN_GAP: u64 = 1000;
/// How long the folder must be quiet after a change before it is read (unless `MIN_GAP` since the
/// first change came first).
pub const QUIET: u64 = 200;

/// One reader's pacing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    last_read: u64,
    /// The first change since the last reading, and the latest.
    first_change: Option<u64>,
    last_change: u64,
}

impl Pace {
    /// A reading was made at `now`.
    pub fn read_at(&mut self, now: u64) {
        self.last_read = now;
        self.first_change = None;
    }

    /// Windows said at `now` that the folder changed.
    pub fn changed_at(&mut self, now: u64) {
        self.first_change.get_or_insert(now);
        self.last_change = now;
    }

    /// Whether a change is waiting to be read.
    pub fn pending(&self) -> bool {
        self.first_change.is_some()
    }

    /// Whether the folder is to be read again at `now`: a change waits, a second has passed since
    /// the last reading, and the folder has been quiet for `QUIET` or the first change is a second
    /// old; or, changes or not, `timed` has passed since the last reading.
    pub fn due(&self, now: u64, timed: u64) -> bool {
        let since_read = now.saturating_sub(self.last_read);
        if since_read >= timed.max(MIN_GAP) {
            return true;
        }
        match self.first_change {
            Some(first) => {
                since_read >= MIN_GAP && (now.saturating_sub(self.last_change) >= QUIET || now.saturating_sub(first) >= MIN_GAP)
            }
            None => false,
        }
    }

    /// How long from `now` until `due` says yes, if no change comes meanwhile (0: due now). A
    /// reader sleeps that long (or until Windows says the folder changed).
    pub fn wait(&self, now: u64, timed: u64) -> u64 {
        let since_read = now.saturating_sub(self.last_read);
        let mut wait = timed.max(MIN_GAP).saturating_sub(since_read);
        if let Some(first) = self.first_change {
            let gap = MIN_GAP.saturating_sub(since_read);
            let quiet = QUIET.saturating_sub(now.saturating_sub(self.last_change)).min(MIN_GAP.saturating_sub(now.saturating_sub(first)));
            wait = wait.min(gap.max(quiet));
        }
        wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a reader that looks every `step` ms for `total` ms, with a change arriving whenever
    /// `change(now)` says so; gives the times it read.
    fn run(total: u64, step: u64, timed: u64, change: impl Fn(u64) -> bool) -> Vec<u64> {
        let mut pace = Pace::default();
        pace.read_at(0);
        let mut reads = Vec::new();
        let mut now = 0;
        while now < total {
            now += step;
            if change(now) {
                pace.changed_at(now);
            }
            if pace.due(now, timed) {
                pace.read_at(now);
                reads.push(now);
            }
        }
        reads
    }

    /// A storm of changes (one every 10 ms for 10 s) gives one reading a second, never two closer.
    #[test]
    fn a_storm_of_changes_gives_one_reading_a_second() {
        let reads = run(10_000, 10, 30_000, |_| true);
        assert!((9..=10).contains(&reads.len()), "{reads:?}");
        assert!(reads.windows(2).all(|w| w[1] - w[0] >= MIN_GAP), "{reads:?}");
    }

    /// One change is read once the folder has been quiet a moment (not a second later), and
    /// nothing more is read until the next change or the timed reading.
    #[test]
    fn one_change_is_read_after_a_quiet_moment() {
        let reads = run(5_000, 10, 30_000, |now| now == 2_000);
        assert_eq!(reads, [2_000 + QUIET]);
        // A change right after a reading waits for the second to pass.
        let reads = run(3_000, 10, 30_000, |now| now == 100);
        assert_eq!(reads, [MIN_GAP]);
    }

    /// `wait` is exactly the time until `due` says yes (the redraw job of 2026-12-06: a reader sleeps
    /// that long instead of looking every 50 ms).
    #[test]
    fn wait_is_the_time_until_due() {
        for timed in [0, 1_000, 5_000, 30_000] {
            for last_read in [0, 300, 900] {
                for change in [None, Some((100, 100)), Some((100, 950)), Some((950, 990)), Some((50, 1_500))] {
                    let mut pace = Pace::default();
                    pace.read_at(last_read);
                    let mut now = last_read;
                    if let Some((first, last)) = change {
                        pace.changed_at(last_read + first);
                        pace.changed_at(last_read + last);
                        now = last_read + last;
                    }
                    for later in [0, 10, 400] {
                        let at = now + later;
                        let w = pace.wait(at, timed);
                        let case = format!("timed {timed}, read {last_read}, change {change:?}, at {at}: wait {w}");
                        assert!(pace.due(at + w, timed), "{case}: due then");
                        if w > 0 {
                            assert!(!pace.due(at + w - 1, timed), "{case}: not due before");
                        }
                    }
                }
            }
        }
    }

    /// Without Windows' word the folder is read every `timed` interval, and never more often than
    /// once a second whatever `timed` says (a watch that failed falls back to this).
    #[test]
    fn without_changes_the_timed_reading_holds() {
        assert_eq!(run(5_000, 50, 1_000, |_| false), [1_000, 2_000, 3_000, 4_000, 5_000]);
        assert_eq!(run(3_000, 50, 0, |_| false), [1_000, 2_000, 3_000]);
        assert!(run(20_000, 50, 30_000, |_| false).is_empty());
    }
}
