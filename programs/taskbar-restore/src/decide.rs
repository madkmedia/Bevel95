//! What restore-taskbar.exe does, decided without Windows: the table (`main.rs` carries it out with
//! thin Windows calls). The record's own rows (what is put back, when the record goes) are the
//! core's `taskbar_record::restore_with`, the same code as the bar's exit, the watchdog and
//! `bevel95.exe --restore`; the outcome's rows are the core's `taskbar_report::outcome`.
//!
//! | Bevel95's bar runs | bevel95.exe beside | it ends with | record left | then                         |
//! |--------------------|--------------------|--------------|-------------|------------------------------|
//! | yes                | yes                | 0            | no          | ask the bar to end, run it; done |
//! | no                 | yes                | 0            | no          | run it; done                 |
//! | either             | yes                | 0            | yes         | restore here                 |
//! | either             | yes                | other / cannot start / no end in time | - | restore here |
//! | yes                | no                 | -            | -           | ask the bar to end; restore here |
//! | no                 | no                 | -            | -           | restore here                 |
//!
//! "Restore here": under the record's lock, the record put back as the bar does (`restore_with`),
//! Windows' taskbar windows shown, then looked at. One message box only when the taskbar was not
//! seen back (`tell_person`).
#![forbid(unsafe_code)]

use bevel_core::taskbar_report::{Outcome, Why};

/// What comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Ask Bevel95's running bar (any copy's) to give the taskbar back and end, the way
    /// `bevel95.exe --restore` asks it (WM_CLOSE to the window of `BAR_CLASS`); wait a short,
    /// bounded time; never end a process.
    AskBarToEnd,
    /// Run `bevel95.exe --restore` beside this program and wait for it, bounded.
    RunProgram,
}

/// The steps before anything is decided about the record.
pub fn opening(bar_running: bool, program_there: bool) -> Vec<Step> {
    let mut steps = Vec::new();
    if bar_running {
        steps.push(Step::AskBarToEnd);
    }
    if program_there {
        steps.push(Step::RunProgram);
    }
    steps
}

/// What came of `bevel95.exe --restore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// No bevel95.exe beside this program (an antivirus may have removed it).
    Missing,
    /// It is there but Windows would not start it.
    CouldNotStart,
    /// It ended with this exit code.
    Ended(u32),
    /// It did not end within the time allowed (it goes on; it is never ended by force).
    TimedOut,
}

/// After the program's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// `bevel95.exe --restore` did the whole work: nothing more, no window.
    Done,
    /// Do the minimal restore here.
    RestoreHere,
}

/// Whether the program's work is enough: it ended with 0 and no record of Bevel95's is left (a
/// record still there means its restore kept it: the setting is not back).
pub fn after_program(program: Program, records_left: bool) -> Then {
    match program {
        Program::Ended(0) if !records_left => Then::Done,
        _ => Then::RestoreHere,
    }
}

/// Whether the person is told, after the restore here, that Windows' taskbar could not be brought
/// back: when Explorer's taskbar is not there, its windows are not visible, or the record had to be
/// kept (the setting could not be put back). Not for an auto-hide found on with no record: by the
/// bar's rule that is the person's own setting, left as it is, and the taskbar does show (it slides
/// in at the screen's edge).
pub fn tell_person(outcome: Outcome) -> bool {
    matches!(outcome, Outcome::NotSeen(Why::ExplorerNotRunning | Why::WindowsNotVisible | Why::RecordKept(_)))
}

/// The one message box's words. PROVISIONAL.
pub const COULD_NOT: &str = "Windows' taskbar could not be brought back automatically. Restart Windows Explorer or sign \
                             out and in again; if the taskbar still hides itself, switch off 'Automatically hide the \
                             taskbar' in Settings > Personalization > Taskbar.";

#[cfg(test)]
mod tests {
    use super::*;
    use bevel_core::taskbar_record::{self as record, AUTOHIDE, Kept, Restored, STATE_FILE, Taskbar, places_for, restore_with};
    use bevel_core::taskbar_report::{self as report, Known, LOOKS, Setting, View, look_with};
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn the_opening_steps() {
        assert_eq!(opening(true, true), [Step::AskBarToEnd, Step::RunProgram]);
        assert_eq!(opening(false, true), [Step::RunProgram]);
        assert_eq!(opening(true, false), [Step::AskBarToEnd]);
        assert_eq!(opening(false, false), []);
    }

    #[test]
    fn the_program_is_enough_only_when_it_ended_well_and_left_no_record() {
        assert_eq!(after_program(Program::Ended(0), false), Then::Done);
        assert_eq!(after_program(Program::Ended(0), true), Then::RestoreHere, "its restore kept the record");
        for other in [Program::Ended(1), Program::Ended(101), Program::CouldNotStart, Program::TimedOut, Program::Missing] {
            for left in [false, true] {
                assert_eq!(after_program(other, left), Then::RestoreHere, "{other:?} {left}");
            }
        }
    }

    #[test]
    fn the_person_is_told_only_when_the_taskbar_is_not_back() {
        for quiet in [
            Outcome::RestoredAndSeen,
            Outcome::RestoredOwnAutoHide,
            Outcome::NothingToRestore,
            Outcome::NotSeen(Why::AutoHideWithoutRecord),
        ] {
            assert!(!tell_person(quiet), "{quiet:?}");
        }
        for told in [
            Outcome::NotSeen(Why::ExplorerNotRunning),
            Outcome::NotSeen(Why::WindowsNotVisible),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptNoTaskbar)),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptInTheWay)),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptNotTaken)),
        ] {
            assert!(tell_person(told), "{told:?}");
        }
        assert!(COULD_NOT.starts_with("Windows' taskbar could not be brought back automatically.") && COULD_NOT.contains("'Automatically hide the taskbar'"));
    }

    /// A taskbar for the restore here (the seam): there or not, in the way or not, taking a change
    /// or not, its windows shown or not.
    struct Fake {
        present: bool,
        in_the_way: bool,
        takes: bool,
        shows: bool,
        state: Cell<u32>,
    }

    impl Fake {
        fn new(state: u32) -> Fake {
            Fake { present: true, in_the_way: false, takes: true, shows: true, state: Cell::new(state) }
        }
    }

    impl Taskbar for Fake {
        fn present(&self) -> bool {
            self.present
        }
        fn stand_in_in_the_way(&self) -> bool {
            self.in_the_way
        }
        fn state(&self) -> u32 {
            self.state.get()
        }
        fn set_state(&self, value: u32) {
            if self.takes && !self.in_the_way {
                self.state.set(value);
            }
        }
    }

    impl View for Fake {
        fn explorer(&self) -> bool {
            self.present
        }
        fn visible(&self) -> bool {
            self.shows
        }
        fn autohide(&self) -> Option<bool> {
            Some(self.state.get() & AUTOHIDE != 0)
        }
    }

    /// A scratch per-user folder and a copy's folder beside it.
    fn scratch(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("bevel95-restore-taskbar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (installed, copy) = (base.join("Bevel95"), base.join("copy"));
        fs::create_dir_all(&installed).unwrap();
        fs::create_dir_all(&copy).unwrap();
        (base, installed, copy)
    }

    /// The restore here, as main.rs does it: the record put back through the seam, then looked at.
    fn here(taskbar: &Fake, installed: &std::path::Path, copy: &std::path::Path, known: Known) -> (Restored, Outcome) {
        let places = places_for(Some(copy), installed, false);
        let restored = restore_with(taskbar, &places, &|_| {});
        let setting = record::setting_of(restored);
        (restored, report::outcome(setting, look_with(taskbar, setting, known, LOOKS), known))
    }

    /// Every row of the restore here: the record's content and auto-hide's state now, Explorer there
    /// or not, the windows shown or not; what is put back, whether the record goes, and whether the
    /// person is told.
    #[test]
    fn the_restore_here_for_every_record_and_state() {
        let (base, installed, copy) = scratch("rows");
        let record = installed.join(STATE_FILE);
        let none = Known::default();
        // The record says auto-hide was off; Bevel95 left it on: put back, the record gone, no box.
        fs::write(&record, "0\n").unwrap();
        let t = Fake::new(AUTOHIDE);
        assert_eq!(here(&t, &installed, &copy, none), (Restored::PutBack, Outcome::RestoredAndSeen));
        assert_eq!(t.state.get(), 0);
        assert!(!record.exists());
        // The person's own auto-hide was on (the record says so): put back as on, no box.
        fs::write(&record, format!("{AUTOHIDE}\n")).unwrap();
        let t = Fake::new(AUTOHIDE);
        assert_eq!(here(&t, &installed, &copy, none), (Restored::PutBack, Outcome::RestoredAndSeen));
        assert_eq!(t.state.get(), AUTOHIDE);
        // A record that cannot be understood: auto-hide off, the other bits kept, the record gone.
        fs::write(&record, "").unwrap();
        let t = Fake::new(AUTOHIDE | 2);
        assert_eq!(here(&t, &installed, &copy, none).0, Restored::PutBack);
        assert_eq!(t.state.get(), 2);
        assert!(!record.exists());
        // No record, auto-hide off: nothing changed, the windows shown, no box.
        let t = Fake::new(0);
        assert_eq!(here(&t, &installed, &copy, none), (Restored::Nothing, Outcome::NothingToRestore));
        // No record, auto-hide on: left as it is (the person's own), no box; with the note that it is
        // theirs, "restored and seen".
        let t = Fake::new(AUTOHIDE);
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!((restored, outcome), (Restored::Nothing, Outcome::NotSeen(Why::AutoHideWithoutRecord)));
        assert_eq!(t.state.get(), AUTOHIDE, "never switched off without a record");
        assert!(!tell_person(outcome));
        assert_eq!(here(&t, &installed, &copy, Known { own_autohide: true }).1, Outcome::RestoredOwnAutoHide);
        // An old record in the copy's own folder (an older portable copy's) counts and goes too.
        fs::write(copy.join(STATE_FILE), "0\n").unwrap();
        let t = Fake::new(AUTOHIDE);
        assert_eq!(here(&t, &installed, &copy, none).0, Restored::PutBack);
        assert!(!copy.join(STATE_FILE).exists());
        // Explorer not there: the record kept, the person told.
        fs::write(&record, "0\n").unwrap();
        let t = Fake { present: false, shows: false, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::Kept { why: Kept::NoTaskbar, autohide: false });
        assert_eq!(outcome, Outcome::NotSeen(Why::ExplorerNotRunning));
        assert!(tell_person(outcome) && record.exists());
        // A bar still in the way (it did not end): only asked, the record kept, told.
        let t = Fake { in_the_way: true, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::Kept { why: Kept::StandIn, autohide: false });
        assert!(tell_person(outcome) && record.exists());
        // A taskbar that does not take the setting: kept, told.
        let t = Fake { takes: false, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::Kept { why: Kept::NotTaken, autohide: false });
        assert!(tell_person(outcome) && record.exists());
        // Put back, but the windows do not show: told.
        let t = Fake { shows: false, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!((restored, outcome), (Restored::PutBack, Outcome::NotSeen(Why::WindowsNotVisible)));
        assert!(tell_person(outcome));
        fs::remove_dir_all(base).unwrap();
    }
}
