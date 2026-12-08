//! What the bar and its watcher share (2026-12-08): the watcher is `restore-taskbar.exe --watch
//! <bar pid> <bar window>`, started by the bar at its start (through a short-lived launcher, so it is
//! not the bar's child). It waits for the bar's process to end and then brings Windows' taskbar back
//! unless the bar did so itself or a new bar has taken over (`programs/taskbar-restore/src/decide.rs`,
//! the table). It never starts anything, and nothing restarts it.
//!
//! The command line holds numbers and one fixed word only: nothing private.

use crate::taskbar_record::Restored;

/// The fixed word that puts restore-taskbar.exe in its watch mode.
pub const WATCH: &str = "--watch";

/// The bar's exit code after an ordinary end in which it gave Windows' taskbar back itself (its own
/// restore put the record back, or found none): the watcher then does nothing. Any other end (killed,
/// crashed, a record its restore had to keep) leaves the restore to the watcher. A number no other
/// end of the bar gives (0 after a stuck panic or a refused start, 1 when ended by Task Manager or
/// `--restore`, Windows' exception codes after a crash).
pub const GAVE_BACK: u32 = 950;

/// The exit code a bar ends with after its own restore did `restored`: `GAVE_BACK` unless the record
/// had to be kept (Explorer not there, the setting not taken, a notification area in the way).
pub fn exit_code_after(restored: Restored) -> u32 {
    match restored {
        Restored::Kept { .. } => 0,
        Restored::Nothing | Restored::PutBack => GAVE_BACK,
    }
}

/// What the watcher is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    /// The bar's process id.
    pub bar_pid: u32,
    /// The bar's window, as a number (its strip is given back by it: ABM_REMOVE).
    pub bar_window: usize,
}

/// The arguments the launcher gives restore-taskbar.exe.
pub fn arguments(w: Watch) -> String {
    format!("{WATCH} {} {}", w.bar_pid, w.bar_window)
}

/// The watch mode's arguments: `None` when the first argument is not `WATCH` (the person's start:
/// the other mode, arguments ignored); `Some(None)` when it is but the rest is not exactly two
/// numbers, the pid not 0 (the watcher then does nothing at all); `Some(Some(watch))` otherwise.
pub fn parse(args: &[String]) -> Option<Option<Watch>> {
    if args.first().map(String::as_str) != Some(WATCH) {
        return None;
    }
    let rest = &args[1..];
    if rest.len() != 2 {
        return Some(None);
    }
    let pid = rest[0].parse::<u32>().ok().filter(|&p| p != 0);
    let window = rest[1].parse::<usize>().ok();
    Some(pid.zip(window).map(|(bar_pid, bar_window)| Watch { bar_pid, bar_window }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taskbar_record::Kept;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn the_watch_arguments_are_numbers_and_one_word() {
        let w = Watch { bar_pid: 4242, bar_window: 0x1_0a2c };
        assert_eq!(arguments(w), "--watch 4242 68140");
        assert_eq!(parse(&args(&arguments(w))), Some(Some(w)));
        assert_eq!(parse(&[]), None, "the person's start");
        assert_eq!(parse(&args("--restore")), None);
        assert_eq!(parse(&args("x --watch 1 2")), None);
        for bad in ["--watch", "--watch 12", "--watch 12 34 56", "--watch 0 34", "--watch -1 34", "--watch a 34", "--watch 12 b"] {
            assert_eq!(parse(&args(bad)), Some(None), "{bad}");
        }
        assert_eq!(parse(&args("--watch 12 0")), Some(Some(Watch { bar_pid: 12, bar_window: 0 })));
    }

    #[test]
    fn the_bar_says_it_gave_the_taskbar_back_only_when_it_did() {
        assert_eq!(exit_code_after(Restored::PutBack), GAVE_BACK);
        assert_eq!(exit_code_after(Restored::Nothing), GAVE_BACK);
        for why in [Kept::NoTaskbar, Kept::NotTaken, Kept::StandIn] {
            for autohide in [false, true] {
                assert_eq!(exit_code_after(Restored::Kept { why, autohide }), 0, "{why:?}");
            }
        }
        // Not a code another end of the bar gives.
        for other in [0, 1, 2, 3, 95, 101, 0xC000_0409] {
            assert_ne!(GAVE_BACK, other);
        }
    }
}
