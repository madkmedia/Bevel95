//! The bar's decisions about the Windows 3.1 style as a whole (the review of the 3.1 commits,
//! 2026-12-10, findings 2, 4 and 5): when Program Manager is started, whether the style came up
//! (judged by facts, with patience for a slow start), and what a fallback does to the settings
//! (nothing: it falls back in memory).

use crate::theme::Era;

/// Whether the bar starts this copy's Program Manager now: the 3.1 style is the bar's style, the
/// bar is in charge (not switched to Windows' taskbar), it was not started yet in this stretch of the
/// style (a switch to Windows' taskbar ends the stretch), and its window is not there anyway.
pub fn should_start_progman(style_31: bool, ours: bool, started: bool, window_present: bool) -> bool {
    style_31 && ours && !started && !window_present
}

/// What became of the Program Manager the bar started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgmanProcess {
    /// Not started (or Windows did not hand back its process).
    NotStarted,
    Alive,
    Ended,
}

/// What is known some seconds after the style came up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub desktop_up: bool,
    /// progman.exe is in this copy's programs folder.
    pub progman_file: bool,
    pub process: ProgmanProcess,
    /// Program Manager's window was seen (now or at an earlier look).
    pub window_seen: bool,
    /// Seconds since the style came up.
    pub seconds: u32,
}

/// The first look, and the patience for a Program Manager that is alive but slow.
pub const FIRST_LOOK_S: u32 = 10;
pub const PATIENCE_S: u32 = 30;

/// The verdict of a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Up: no more looks.
    Fine,
    /// Look again later.
    Wait,
    /// The style cannot be shown whole: why (fixed words for the log).
    Fail(&'static str),
}

/// Whether the 3.1 style came up: the desktop window must be there; Program Manager's window must
/// have been seen, unless its program file is missing (at once a failure), its process ended
/// without showing a window (a failure), or it was not started (a failure after the patience); a
/// process alive but slow gets `PATIENCE_S` seconds.
pub fn judge(f: Facts) -> Verdict {
    if f.seconds < FIRST_LOOK_S {
        return Verdict::Wait;
    }
    if !f.desktop_up {
        return Verdict::Fail("its desktop did not come up");
    }
    if f.window_seen {
        return Verdict::Fine;
    }
    if !f.progman_file {
        return Verdict::Fail("Program Manager's program file is missing");
    }
    match f.process {
        ProgmanProcess::Ended => Verdict::Fail("Program Manager ended without showing its window"),
        _ if f.seconds < PATIENCE_S => Verdict::Wait,
        ProgmanProcess::Alive => Verdict::Fail("Program Manager showed no window in 30 s"),
        ProgmanProcess::NotStarted => Verdict::Fail("Program Manager could not be started"),
    }
}

/// The look a fallback shows: the person's OWN look as settings.txt has it (under 3.1 `era` there is
/// the classic look they had), in the classic style, for this run only; settings.txt is not written
/// (finding 4).
pub fn fallback_era(settings_text: &str) -> Era {
    crate::config::parse(settings_text).0.era
}

/// The message after a fallback: while the 3.1 look is not offered in the menus it does not send
/// the person there (PROVISIONAL words). Offered (since 2026-12-10), it names the Theme menu too;
/// both say the classic taskbar (the person's own era, `fallback_era`) and that the next start
/// tries 3.1 again (no failure mark is left).
pub fn fallback_message(offered: bool) -> &'static str {
    if offered {
        "The Windows 3.1 look could not be shown whole, so Bevel95 shows its classic taskbar for now.\n\nThe next start tries the Windows 3.1 look again. To stop using it, choose another look under the taskbar's Bevel95 menu > Theme, or in Bevel95 Settings."
    } else {
        "The Windows 3.1 look could not be shown whole, so Bevel95 shows its classic taskbar for now.\n\nThe next start tries the Windows 3.1 look again. To stop using it, choose another look in Bevel95 Settings."
    }
}

/// What a Task List row or an icon's system menu acts on, remembered whole (finding 10): the window's
/// handle, its process and that process's start time (a handle Windows gave again to another window
/// of another program, or a process number reused, is not the same window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub window: u64,
    pub process: u32,
    pub started: u64,
}

/// Whether the window acted on now is the one remembered (`now`: what is read of the handle now;
/// `None`: it is gone). Anything else: nothing is done.
pub fn same_target(remembered: Target, now: Option<Target>) -> bool {
    now == Some(remembered) && remembered.process != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_acted_on_only_while_it_is_the_same() {
        let t = Target { window: 42, process: 7, started: 1000 };
        assert!(same_target(t, Some(t)));
        assert!(!same_target(t, None), "gone");
        assert!(!same_target(t, Some(Target { process: 8, ..t })), "the handle given to another program");
        assert!(!same_target(t, Some(Target { started: 2000, ..t })), "the process number reused");
        let unknown = Target { process: 0, ..t };
        assert!(!same_target(unknown, Some(unknown)), "a process that could not be read");
    }

    #[test]
    fn program_manager_is_started_once_a_stretch_with_the_bar_in_charge() {
        assert!(should_start_progman(true, true, false, false));
        assert!(!should_start_progman(false, true, false, false), "not under another style");
        assert!(!should_start_progman(true, false, false, false), "not while switched to Windows' taskbar");
        assert!(!should_start_progman(true, true, true, false), "once a stretch");
        assert!(!should_start_progman(true, true, false, true), "its window is there already");
    }

    fn facts(seconds: u32) -> Facts {
        Facts { desktop_up: true, progman_file: true, process: ProgmanProcess::Alive, window_seen: false, seconds }
    }

    #[test]
    fn the_style_is_judged_by_facts_with_patience() {
        assert_eq!(judge(facts(5)), Verdict::Wait, "before the first look");
        assert_eq!(judge(Facts { window_seen: true, ..facts(10) }), Verdict::Fine);
        assert_eq!(judge(facts(10)), Verdict::Wait, "alive but slow");
        assert_eq!(judge(facts(29)), Verdict::Wait);
        assert!(matches!(judge(facts(30)), Verdict::Fail(_)), "the patience spent");
        assert!(matches!(judge(Facts { desktop_up: false, ..facts(10) }), Verdict::Fail(_)));
        assert!(matches!(judge(Facts { progman_file: false, ..facts(10) }), Verdict::Fail(_)));
        assert!(matches!(judge(Facts { process: ProgmanProcess::Ended, ..facts(10) }), Verdict::Fail(_)));
        assert_eq!(judge(Facts { process: ProgmanProcess::NotStarted, ..facts(12) }), Verdict::Wait);
        assert!(matches!(judge(Facts { process: ProgmanProcess::NotStarted, ..facts(31) }), Verdict::Fail(_)));
        assert_eq!(judge(Facts { process: ProgmanProcess::Ended, window_seen: true, ..facts(10) }), Verdict::Fine, "closed after it showed");
    }

    #[test]
    fn the_fallback_keeps_the_persons_own_look_and_writes_nothing() {
        let text = "era = win98\nbar_style = win31\n";
        assert_eq!(fallback_era(text), Era::Win98);
        assert_eq!(fallback_era(""), Era::Win95, "the default");
    }

    #[test]
    fn the_message_does_not_send_the_person_to_a_look_not_offered() {
        assert!(!fallback_message(false).contains("Theme"));
        assert!(fallback_message(true).contains("Theme"));
        for offered in [false, true] {
            let m = fallback_message(offered);
            assert!(m.contains("classic taskbar") && m.contains("The next start tries the Windows 3.1 look again"), "{offered}");
        }
    }
}
