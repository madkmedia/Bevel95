//! Starting a program "as administrator" (GitHub issue 51): what today's Windows offers, in every
//! look. Windows 95 and 98 had no such thing and Windows 2000 had "Run as..." only with Shift held;
//! on today's Windows a person on a standard account, or with a program that needs it, has no other
//! way from Bevel95, so these are a deliberate addition in every look, in today's Windows' own words.
//!
//! - Holding Ctrl+Shift while starting an item (Enter, a click, a double-click) starts it with
//!   Windows' "runas" verb: the Start menu's Programs, Quick Search's results, the Run box, the
//!   desktop's icons and the folder windows' items.
//! - "Run as administrator" in the menu on a program file or a shortcut to one (the desktop's and
//!   the folder windows'), right below Open, as today's Windows places it; "Run as different user"
//!   below it only while Shift is held as the menu opens (Windows' "runasuser" verb, an extended
//!   verb), and only on a program file itself.
//!
//! Windows then shows its OWN elevation prompt, or on a standard account its own administrator
//! sign-in box (for a different user its own credential box): Bevel95 never sees or handles a
//! password. A prompt the person cancels (ERROR_CANCELLED) is not an error. The rules are here; the
//! platform's `winkit::elevate` carries them out.

/// How an item is started: its default command, or one of Windows' two verbs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verb {
    /// The item's default command (a null verb to ShellExecute).
    #[default]
    Default,
    /// Windows' "runas": its elevation prompt.
    Admin,
    /// Windows' "runasuser": its box asking for another account.
    OtherUser,
}

impl Verb {
    /// The verb's word for ShellExecuteEx (`None`: the item's default command).
    pub fn word(self) -> Option<&'static str> {
        match self {
            Verb::Default => None,
            Verb::Admin => Some("runas"),
            Verb::OtherUser => Some("runasuser"),
        }
    }
}

/// Today's Windows' words for the two entries (windows.storage.dll's string 8505 and shell32.dll's
/// 50944, read on the person's Windows 11, 2026-12-11), access keys as Windows has them.
pub const RUN_AS_ADMIN: &str = "Run as &administrator";
pub const RUN_AS_OTHER_USER: &str = "Run as di&fferent user";
/// The status bar's words while an entry is lit in a folder window (shell32.dll's 37418 for Run as
/// administrator; Windows has none for the other: Bevel95's, PROVISIONAL).
pub const RUN_AS_ADMIN_HELP: &str = "Run the selected program with full administrator rights.";
pub const RUN_AS_OTHER_USER_HELP: &str = "Run the selected program as another user.";

/// What the start of an item asks for by the keys held (Ctrl+Shift: as administrator, as Windows'
/// Start menu, Run box and Explorer take it; anything else: its default command).
pub fn asked(ctrl: bool, shift: bool) -> Verb {
    if ctrl && shift { Verb::Admin } else { Verb::Default }
}

/// What an item is, for these verbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// A program file Windows can start elevated and as another user (.exe, .bat, .cmd, .msc: the
    /// kinds whose Windows registration has both "runas" and "runasuser").
    Program,
    /// A shortcut whose target is such a program file (Windows forwards "runas" to the target).
    ShortcutToProgram,
    /// Anything else: a document, a folder, a drive, a Store app (and a shortcut to any of them), a
    /// web address, a shortcut that cannot be read. Started its usual way.
    Other,
}

/// The extensions of `Runs::Program`. Not .com: Windows registers neither verb for it (today's
/// Windows' own menu has no Run as administrator on a .com file), so Bevel95 does not offer one.
const PROGRAM_ENDINGS: [&str; 4] = [".exe", ".bat", ".cmd", ".msc"];

/// Whether `path` names a program file of `Runs::Program` (by its ending, as Windows decides it).
pub fn is_program_file(path: &str) -> bool {
    let lower = path.trim().trim_matches('"').to_ascii_lowercase();
    !lower.contains("://") && !lower.starts_with("shell:") && PROGRAM_ENDINGS.iter().any(|e| lower.ends_with(e))
}

/// What the item at `path` is; `link_target` is what a shortcut (.lnk) names as its target, as read
/// from the shortcut (`None`: not read, unreadable, advertised, or no file target, such as a Store
/// app's shortcut).
pub fn runs(path: &str, link_target: Option<&str>) -> Runs {
    if is_program_file(path) {
        return Runs::Program;
    }
    if crate::folder::shortcut::is_shortcut(path) && link_target.is_some_and(is_program_file) {
        return Runs::ShortcutToProgram;
    }
    Runs::Other
}

/// The verb an item is started with when `asked` is wanted: the elevation only for a program file or
/// a shortcut to one, another user only for a program file itself (Windows' "runasuser" is
/// registered for the program kinds, not for shortcuts: through a shortcut it is not reliable, so it
/// is not used); anything else its default command, as if no key had been held.
pub fn verb_for(asked: Verb, runs: Runs) -> Verb {
    match (asked, runs) {
        (Verb::Admin, Runs::Program | Runs::ShortcutToProgram) => Verb::Admin,
        (Verb::OtherUser, Runs::Program) => Verb::OtherUser,
        _ => Verb::Default,
    }
}

/// What the menu on the selected items offers of the two (`shift`: Shift held as the menu opened).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub admin: bool,
    pub other_user: bool,
}

/// The menu's offer for a selection of `items` items, the one of them being `runs`: only for one
/// item (as Rename: a menu for several never starts several prompts at once), that is a program file
/// or a shortcut to one; Run as different user with Shift held, on a program file only.
pub fn offer(items: usize, runs: Runs, shift: bool) -> Offer {
    let admin = items == 1 && runs != Runs::Other;
    Offer { admin, other_user: admin && shift && runs == Runs::Program }
}

/// How a start through one of the verbs ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Started,
    /// The person said No (or closed) in Windows' prompt: not an error, nothing is shown.
    Cancelled,
    /// Windows could not start it (its error number).
    Failed(u32),
}

/// Windows' ERROR_CANCELLED: "The operation was canceled by the user."
pub const ERROR_CANCELLED: u32 = 1223;

/// The end of a start from ShellExecuteEx's answer (`ok`) and, when it failed, its last error.
pub fn ended(ok: bool, error: u32) -> Ended {
    match (ok, error) {
        (true, _) => Ended::Started,
        (false, ERROR_CANCELLED) => Ended::Cancelled,
        (false, e) => Ended::Failed(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_and_shift_ask_for_the_elevation_nothing_else_does() {
        assert_eq!(asked(true, true), Verb::Admin);
        assert_eq!(asked(true, false), Verb::Default);
        assert_eq!(asked(false, true), Verb::Default);
        assert_eq!(asked(false, false), Verb::Default);
        assert_eq!(Verb::Admin.word(), Some("runas"));
        assert_eq!(Verb::OtherUser.word(), Some("runasuser"));
        assert_eq!(Verb::Default.word(), None);
    }

    #[test]
    fn which_items_run_as_administrator() {
        for p in [
            r"C:\Tools\setup.exe",
            r"C:\a\b.BAT",
            r"D:\x.cmd",
            r"C:\Windows\System32\compmgmt.msc",
            "\"C:\\a b\\c.exe\"",
        ] {
            assert_eq!(runs(p, None), Runs::Program, "{p}");
        }
        for p in [
            r"C:\a\notes.txt",
            r"C:\a\old.com",
            r"C:\a\folder",
            "https://example.com/a.exe",
            "shell:AppsFolder\\x.exe",
            r"C:\a\b.exe.txt",
            "",
        ] {
            assert_eq!(runs(p, None), Runs::Other, "{p}");
        }
        // Shortcuts: by their target as the shortcut names it.
        assert_eq!(runs(r"C:\d\Tool.lnk", Some(r"C:\Program Files\Tool\tool.exe")), Runs::ShortcutToProgram);
        assert_eq!(runs(r"C:\d\Script.LNK", Some(r"C:\s\run.cmd")), Runs::ShortcutToProgram);
        assert_eq!(runs(r"C:\d\Letter.lnk", Some(r"C:\d\letter.docx")), Runs::Other, "a document");
        assert_eq!(runs(r"C:\d\Folder.lnk", Some(r"C:\d\folder")), Runs::Other, "a folder");
        assert_eq!(runs(r"C:\d\Store app.lnk", None), Runs::Other, "a Store app's shortcut has no file target");
        assert_eq!(runs(r"C:\d\Not a link.txt", Some(r"C:\x.exe")), Runs::Other);
    }

    #[test]
    fn the_verb_chosen_for_each_item_and_key_state() {
        use Runs::*;
        for r in [Program, ShortcutToProgram, Other] {
            assert_eq!(verb_for(Verb::Default, r), Verb::Default, "{r:?}");
            assert_eq!(verb_for(asked(true, true), r), if r == Other { Verb::Default } else { Verb::Admin }, "{r:?}");
            assert_eq!(verb_for(asked(true, false), r), Verb::Default, "Ctrl alone: {r:?}");
        }
        assert_eq!(verb_for(Verb::OtherUser, Program), Verb::OtherUser);
        assert_eq!(verb_for(Verb::OtherUser, ShortcutToProgram), Verb::Default, "not through a shortcut");
        assert_eq!(verb_for(Verb::OtherUser, Other), Verb::Default);
    }

    #[test]
    fn the_menu_offers_the_entries_for_one_program() {
        use Runs::*;
        assert_eq!(offer(1, Program, false), Offer { admin: true, other_user: false });
        assert_eq!(offer(1, Program, true), Offer { admin: true, other_user: true });
        assert_eq!(offer(1, ShortcutToProgram, false), Offer { admin: true, other_user: false });
        assert_eq!(
            offer(1, ShortcutToProgram, true),
            Offer { admin: true, other_user: false },
            "not through a shortcut"
        );
        assert_eq!(offer(1, Other, true), Offer::default());
        assert_eq!(offer(2, Program, true), Offer::default(), "one item only");
        assert_eq!(offer(0, Program, false), Offer::default());
    }

    #[test]
    fn a_cancelled_prompt_is_not_an_error() {
        assert_eq!(ended(true, 0), Ended::Started);
        assert_eq!(ended(false, ERROR_CANCELLED), Ended::Cancelled);
        assert_eq!(ended(false, 2), Ended::Failed(2));
        assert_eq!(ended(false, 1155), Ended::Failed(1155));
    }
}
