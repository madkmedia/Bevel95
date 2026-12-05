//! What a restore of Windows' taskbar found, in the log's words (2026-12-06, a person's report on
//! 0.1.13: the watchdog wrote "Windows taskbar restored" whatever had happened, and their taskbar
//! did not come back). After Windows' taskbar windows are asked to show, the Windows side looks
//! (`explorer::restore_checked`): is Explorer's taskbar there, are its windows visible, is it set to
//! hide itself; the line says what was found. Nothing private: Bevel95's own words and numbers.

/// What the restore itself did about the setting (`explorer::Restored`, without Windows types).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// No record: Bevel95 had not changed the setting (or its record is gone).
    NoRecord,
    /// Put back as recorded and read back; the record is gone.
    PutBack,
    /// The record stays: Explorer's taskbar was not there.
    KeptNoTaskbar,
    /// The record stays: Bevel95's own notification area (or another program's taskbar) was in the
    /// way, so the setting was only asked for.
    KeptInTheWay,
    /// The record stays: Windows' taskbar did not take the setting.
    KeptNotTaken,
}

/// What was seen after the windows were asked to show (the last of a few looks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looked {
    /// Explorer's own taskbar window is there.
    pub explorer: bool,
    /// Every one of Windows' taskbar windows is visible.
    pub visible: bool,
    /// Windows' taskbar is set to hide itself (auto-hide), when it could be read.
    pub autohide: Option<bool>,
}

/// The outcome, as the log names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Restored and seen: the setting put back as recorded, the windows visible.
    RestoredAndSeen,
    /// Nothing to restore: no record, the windows visible, not set to hide itself.
    NothingToRestore,
    /// Asked, but not seen as it should be, and why.
    NotSeen(Why),
}

/// Why a restore was not seen as it should be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Explorer's taskbar is not there (Explorer not running, or restarting).
    ExplorerNotRunning,
    /// The windows were asked to show but are not visible.
    WindowsNotVisible,
    /// Set to hide itself, and Bevel95 holds no record of having switched that on: left as it is.
    AutoHideWithoutRecord,
    /// The record stays (`Setting::Kept...`).
    RecordKept(Setting),
}

/// Whether what was seen is as it should be (the looks stop then).
pub fn settled(setting: Setting, looked: Looked) -> bool {
    matches!(outcome(setting, looked), Outcome::RestoredAndSeen | Outcome::NothingToRestore)
}

/// The outcome of a restore that did `setting` and then saw `looked`.
pub fn outcome(setting: Setting, looked: Looked) -> Outcome {
    if !looked.explorer {
        return Outcome::NotSeen(Why::ExplorerNotRunning);
    }
    match setting {
        Setting::KeptNoTaskbar | Setting::KeptInTheWay | Setting::KeptNotTaken => return Outcome::NotSeen(Why::RecordKept(setting)),
        Setting::NoRecord | Setting::PutBack => {}
    }
    if !looked.visible {
        return Outcome::NotSeen(Why::WindowsNotVisible);
    }
    match setting {
        Setting::PutBack => Outcome::RestoredAndSeen,
        _ if looked.autohide == Some(true) => Outcome::NotSeen(Why::AutoHideWithoutRecord),
        _ => Outcome::NothingToRestore,
    }
}

/// The words for the log.
pub fn words(o: Outcome) -> String {
    match o {
        Outcome::RestoredAndSeen => "restored and seen (its own setting put back and read back, its windows visible)".into(),
        Outcome::NothingToRestore => "nothing to restore (no record of a change by Bevel95), and its windows are visible".into(),
        Outcome::NotSeen(why) => format!("asked to show, but not seen: {}", why_words(why)),
    }
}

fn why_words(why: Why) -> &'static str {
    match why {
        Why::ExplorerNotRunning => "Windows Explorer's taskbar is not there (Explorer is not running, or restarting); a restart of Windows Explorer in Task Manager brings it back",
        Why::WindowsNotVisible => "its windows are not visible; a restart of Windows Explorer in Task Manager brings them back",
        Why::AutoHideWithoutRecord => {
            "it is set to hide itself (auto-hide), and Bevel95 holds no record of having switched that on, so it is left as it is: it shows when the pointer touches the screen's edge. To show it always: Settings > Personalization > Taskbar > Taskbar behaviors, untick \"Automatically hide the taskbar\""
        }
        Why::RecordKept(Setting::KeptNoTaskbar) => "Windows Explorer's taskbar was not there, so its setting was not put back; the record stays for the next restore",
        Why::RecordKept(Setting::KeptInTheWay) => "a notification area was in the way, so its setting was only asked for; the record stays for the next restore",
        Why::RecordKept(_) => "Windows' taskbar did not take its setting; the record stays for the next restore",
    }
}

/// The watchdog's words for a bar whose window went before its process ended: what is true of
/// the process (the person's report: "still finishes a file job" was written on every ordinary
/// exit that took more than one look to end).
pub fn process_words(finishing_file_job: bool) -> &'static str {
    if finishing_file_job { "its process is finishing a copy or move of files and ends by itself" } else { "its process had not ended yet" }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEEN: Looked = Looked { explorer: true, visible: true, autohide: Some(false) };

    /// Each outcome the log tells.
    #[test]
    fn each_outcome_has_its_words() {
        assert_eq!(outcome(Setting::PutBack, SEEN), Outcome::RestoredAndSeen);
        assert_eq!(outcome(Setting::PutBack, Looked { autohide: Some(true), ..SEEN }), Outcome::RestoredAndSeen, "the person's own auto-hide, put back");
        assert_eq!(outcome(Setting::NoRecord, SEEN), Outcome::NothingToRestore);
        assert_eq!(outcome(Setting::NoRecord, Looked { autohide: None, ..SEEN }), Outcome::NothingToRestore);
        assert_eq!(outcome(Setting::NoRecord, Looked { autohide: Some(true), ..SEEN }), Outcome::NotSeen(Why::AutoHideWithoutRecord));
        assert_eq!(outcome(Setting::NoRecord, Looked { explorer: false, visible: false, autohide: None }), Outcome::NotSeen(Why::ExplorerNotRunning));
        assert_eq!(outcome(Setting::PutBack, Looked { visible: false, ..SEEN }), Outcome::NotSeen(Why::WindowsNotVisible));
        assert_eq!(outcome(Setting::KeptNoTaskbar, Looked { explorer: false, ..SEEN }), Outcome::NotSeen(Why::ExplorerNotRunning));
        for kept in [Setting::KeptInTheWay, Setting::KeptNotTaken] {
            assert_eq!(outcome(kept, SEEN), Outcome::NotSeen(Why::RecordKept(kept)));
        }
        assert!(settled(Setting::PutBack, SEEN) && settled(Setting::NoRecord, SEEN));
        assert!(!settled(Setting::PutBack, Looked { visible: false, ..SEEN }));
        assert!(words(Outcome::RestoredAndSeen).starts_with("restored and seen"));
        assert!(words(Outcome::NothingToRestore).starts_with("nothing to restore"));
        let auto = words(Outcome::NotSeen(Why::AutoHideWithoutRecord));
        assert!(auto.starts_with("asked to show, but not seen: it is set to hide itself") && auto.contains("untick \"Automatically hide the taskbar\""), "{auto}");
        assert!(words(Outcome::NotSeen(Why::ExplorerNotRunning)).contains("Explorer is not running"));
        assert!(words(Outcome::NotSeen(Why::WindowsNotVisible)).contains("not visible"));
        assert!(!words(Outcome::RestoredAndSeen).contains("file job"));
        assert_eq!(process_words(false), "its process had not ended yet");
        assert!(process_words(true).contains("copy or move"));
    }
}
