//! Whether a copy of Bevel95 may start as a bar where it is (2026-12-06, a person's report on
//! 0.1.13: they double-clicked bevel95.exe inside the portable zip). Decided at the bar's start,
//! before anything of Windows is touched, from facts the Windows side gathers
//! (`platform/win/src/copy_check.rs`).
//!
//! What Windows does with a program started from inside a zip (tried on Windows 11, build 26300,
//! with a harmless probe of our own): Explorer first asks "This application may depend on other
//! compressed files in this folder ... Extract all / Run / Cancel". "Run" copies ONLY the program
//! itself into a new folder of the temporary folder, named `<a new GUID>_<zip name>.zip.<3 hex
//! digits>` (older Windows used `Temp1_<zip name>.zip`), a new one at every start, and deletes it
//! again later. So such a copy has no `bevel95.dat`, no `programs\` and no settings.txt beside it.
//! Other zip programs (WinRAR, for one) unpack the whole archive into a temporary folder of their
//! own and delete it when they are closed: a whole portable copy, in a folder that goes away.
//!
//! The rule (`verdict`), conservative: a copy refuses only where the bar cannot run as it should,
//! or where its data (the taskbar record among it) would live in a folder that can vanish:
//! - The installed copy is never refused here: a program of it that is missing (an antivirus may
//!   have quarantined one) is named once at the start, and the bar runs without it. (Its art file
//!   missing is the art file's own message, as before.)
//! - The released one file is Setup's (it carries every program itself).
//! - A copy in the temporary folder that misses anything of its own: "started from inside a zip
//!   file, or from a temporary folder without the rest of its files" (`FROM_ZIP`).
//! - A WHOLE portable copy in the temporary folder may start (the review of 2026-12-06, S7: it was
//!   refused as "started from inside the zip file", which was untrue for a person who unzipped it
//!   there; and since the taskbar record has its one per-user place, nothing of Windows' taskbar is
//!   lost with that folder any more), but only after the person chose so: BEFORE anything is
//!   changed, one box says what is wrong (`TEMP_FOLDER`) with the buttons "Launch Anyway" and
//!   "Exit" (`LAUNCH_ANYWAY`, `EXIT`; Exit the default, closing the box is Exit, which changes
//!   nothing and ends). At each such start; no state is kept for it (the person's decision,
//!   2026-12-06). Nothing in Bevel95 moves or copies itself: the box only advises.
//! - A portable copy elsewhere without its art file or without every one of its programs: "missing
//!   some of its programs". One with some programs missing starts, and names them once.
//! - Any other copy (one that Setup would install) goes on to Setup, which refuses an incomplete
//!   copy as before.
//! - restore-taskbar.exe (`Facts::named_only`) is named once when it is missing, but never stops a
//!   copy, never counts toward "incomplete", and is not "anything missing" in a temporary folder.

/// What the Windows side found about the copy that is starting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The copy is the installed one (`%LOCALAPPDATA%\Bevel95`).
    pub installed: bool,
    /// The running program is the released one file (it carries everything itself).
    pub one_file: bool,
    /// This run keeps its data beside the copy (a portable copy).
    pub portable: bool,
    /// The copy's folder lies inside a temporary folder (the user's or Windows' own).
    pub in_temp: bool,
    /// `bevel95.dat` is there beside the copy's bevel95.exe.
    pub art_beside: bool,
    /// The copy's own programs that are not there, as "Name (file.exe)".
    pub missing: Vec<String>,
    /// Files that are named once at the start when they are not there but never stop a copy and
    /// never count toward "incomplete" (restore-taskbar.exe: the review of 2026-12-06, finding 5).
    pub named_only: Vec<String>,
    /// How many programs a whole copy has beside its bar.
    pub companions: usize,
}

/// What the start does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Go on.
    Whole,
    /// Go on, and name these missing programs once the bar shows.
    Tell(Vec<String>),
    /// Ask first (`TEMP_FOLDER`, `LAUNCH_ANYWAY` / `EXIT`): this whole portable copy is in a
    /// temporary folder.
    InTempFolder,
    /// Refuse: started from inside a zip, or from a temporary folder without the rest of its files
    /// (`FROM_ZIP`).
    FromZip,
    /// Refuse: the copy is missing what it needs (`INCOMPLETE_COPY`).
    Incomplete,
}

/// The rule (see the module's text).
pub fn verdict(f: &Facts) -> Verdict {
    let some_missing = !f.missing.is_empty();
    let all_missing = f.companions > 0 && f.missing.len() >= f.companions;
    let told: Vec<String> = f.missing.iter().chain(&f.named_only).cloned().collect();
    if f.installed {
        return if told.is_empty() { Verdict::Whole } else { Verdict::Tell(told) };
    }
    if f.one_file {
        return Verdict::Whole;
    }
    if f.in_temp && (some_missing || !f.art_beside) {
        return Verdict::FromZip;
    }
    if f.in_temp && f.portable {
        return Verdict::InTempFolder;
    }
    if f.portable {
        if !f.art_beside || all_missing {
            return Verdict::Incomplete;
        }
        if !told.is_empty() {
            return Verdict::Tell(told);
        }
    }
    Verdict::Whole
}

/// The words when a copy was started from inside a zip file, or from a temporary folder without the
/// rest of its files (both look the same from here), in the tone of `TEMP_FOLDER`. PROVISIONAL.
pub const FROM_ZIP: &str = concat!(
    crate::product_name!(),
    " was started from inside a zip file, or from a temporary folder without the rest of its files. It cannot run \
     there.\n\nExtract all files to a folder of their own first, then start bevel95.exe from that folder.\n\nNothing was \
     changed."
);

/// The box's words before a whole portable copy starts from a temporary folder (the person's words,
/// 2026-12-06).
pub const TEMP_FOLDER: &str = concat!(
    crate::product_name!(),
    " was started from a temporary folder, as happens when it is opened from inside a zip file. It may not work \
     correctly there, and Windows may delete the folder later.\n\nExtract all files to a folder of their own first, \
     then start bevel95.exe from that folder."
);

/// The box's two buttons (`TEMP_FOLDER`): go on, or end without changing anything (the default).
pub const LAUNCH_ANYWAY: &str = "Launch Anyway";
pub const EXIT: &str = "Exit";

/// The words when a copy is missing its art file or all of its programs. PROVISIONAL wording.
pub const INCOMPLETE_COPY: &str = concat!(
    "This copy of ",
    crate::product_name!(),
    " is missing some of its programs: its folder should hold bevel95.exe, bevel95.dat and a programs folder. \
     Download it again, or run the installer.\n\nNothing was changed."
);

/// The words once the bar shows, when some of its programs are missing (`names`). PROVISIONAL.
pub fn missing_message(names: &[String]) -> String {
    let (what, it) = if names.len() == 1 { ("This program is", "it") } else { ("These programs are", "them") };
    format!(
        "{what} missing from {}'s folder: {}.\n\nAn antivirus program may have removed {it}: see Windows Security > \
         Protection history. {} runs without {it}; running the installer again (or unzipping the portable copy again) \
         puts {it} back.",
        crate::product_name!(),
        names.join(", "),
        crate::product_name!(),
    )
}

/// The log's line for a verdict (Bevel95's own program names only).
pub fn log_line(v: &Verdict) -> Option<String> {
    match v {
        Verdict::Whole => None,
        Verdict::Tell(names) => Some(format!("start: this copy is missing {}; the bar starts without them and says so once", names.join(", "))),
        Verdict::InTempFolder => Some("start: this whole portable copy is in a temporary folder; the box asked whether to launch anyway".into()),
        Verdict::FromZip => Some("start refused: started from inside a zip file, or from a temporary folder without the rest of its files; said so, nothing was changed".into()),
        Verdict::Incomplete => Some("start refused: this portable copy is missing its art file or all of its programs; said so, nothing was changed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(installed: bool, portable: bool, in_temp: bool, art: bool, missing: usize) -> Facts {
        Facts {
            installed,
            one_file: false,
            portable,
            in_temp,
            art_beside: art,
            missing: (0..missing).map(|i| format!("Program {i} (p{i}.exe)")).collect(),
            named_only: Vec::new(),
            companions: 10,
        }
    }

    /// Every case of the rule: a whole copy, its art file missing, one program missing, every
    /// program missing; installed, portable, in a temporary folder, and a copy Setup decides.
    #[test]
    fn the_rule_for_each_kind_of_copy() {
        // Whole copies start wherever they are, except a portable one in a temporary folder.
        assert_eq!(verdict(&facts(true, false, false, true, 0)), Verdict::Whole);
        assert_eq!(verdict(&facts(false, true, false, true, 0)), Verdict::Whole);
        assert_eq!(verdict(&facts(false, false, false, true, 0)), Verdict::Whole);
        assert_eq!(verdict(&facts(false, true, true, true, 0)), Verdict::InTempFolder, "a whole portable copy in a temporary folder asks first");
        assert_eq!(verdict(&facts(false, false, true, true, 0)), Verdict::Whole, "a whole copy Setup offers to install");
        // Windows' own "Run" from inside the zip: only bevel95.exe, in a temporary folder.
        assert_eq!(verdict(&facts(false, false, true, false, 10)), Verdict::FromZip);
        // The art file missing.
        assert_eq!(verdict(&facts(true, false, false, false, 0)), Verdict::Whole, "the art file's own message, as before");
        assert_eq!(verdict(&facts(false, true, false, false, 0)), Verdict::Incomplete);
        assert_eq!(verdict(&facts(false, true, true, false, 0)), Verdict::FromZip);
        assert_eq!(verdict(&facts(false, false, false, false, 0)), Verdict::Whole, "Setup refuses it, as before");
        // One program missing (an antivirus took it): the installed and a portable copy start and tell.
        let one = facts(true, false, false, true, 1);
        assert_eq!(verdict(&one), Verdict::Tell(one.missing.clone()));
        assert_eq!(verdict(&facts(false, true, false, true, 1)), Verdict::Tell(vec!["Program 0 (p0.exe)".into()]));
        assert_eq!(verdict(&facts(false, true, true, true, 1)), Verdict::FromZip);
        assert_eq!(verdict(&facts(false, false, true, true, 1)), Verdict::FromZip);
        // Every program missing.
        assert!(matches!(verdict(&facts(true, false, false, true, 10)), Verdict::Tell(n) if n.len() == 10));
        assert_eq!(verdict(&facts(false, true, false, true, 10)), Verdict::Incomplete);
        assert_eq!(verdict(&facts(false, true, true, true, 10)), Verdict::FromZip);
        // The one file is Setup's, wherever it is.
        assert_eq!(verdict(&Facts { one_file: true, ..facts(false, false, true, false, 10) }), Verdict::Whole);
    }

    /// restore-taskbar.exe missing (the review of 2026-12-06, finding 5): named once wherever the
    /// copy starts and tells, never a refusal, never counted among the programs.
    #[test]
    fn a_file_named_only_never_stops_a_copy() {
        let only = |installed, portable, in_temp, art, missing| Facts { named_only: vec!["Restore (r.exe)".into()], ..facts(installed, portable, in_temp, art, missing) };
        let named = vec!["Restore (r.exe)".to_string()];
        assert_eq!(verdict(&only(true, false, false, true, 0)), Verdict::Tell(named.clone()));
        assert_eq!(verdict(&only(false, true, false, true, 0)), Verdict::Tell(named.clone()));
        assert_eq!(verdict(&only(false, true, true, true, 0)), Verdict::InTempFolder, "the ordinary temporary-folder box, not the zip's refusal");
        assert_eq!(verdict(&only(false, false, false, true, 0)), Verdict::Whole, "Setup's copy, as before");
        // Every program but one missing, and this one: still not "incomplete"; named with the rest.
        let nine = only(false, true, false, true, 9);
        let Verdict::Tell(n) = verdict(&nine) else { panic!("{:?}", verdict(&nine)) };
        assert_eq!(n.len(), 10);
        assert_eq!(n.last(), Some(&named[0]));
        // What stops a copy still does.
        assert_eq!(verdict(&only(false, true, false, true, 10)), Verdict::Incomplete);
        assert_eq!(verdict(&only(false, true, false, false, 0)), Verdict::Incomplete);
        assert_eq!(verdict(&only(false, true, true, true, 1)), Verdict::FromZip);
    }

    #[test]
    fn the_words() {
        assert_eq!(
            FROM_ZIP,
            "Bevel95 was started from inside a zip file, or from a temporary folder without the rest of its files. It cannot run there.\n\nExtract all files to a folder of their own first, then start bevel95.exe from that folder.\n\nNothing was changed."
        );
        // The person's words, exactly (2026-12-06), and the two buttons.
        assert_eq!(
            TEMP_FOLDER,
            "Bevel95 was started from a temporary folder, as happens when it is opened from inside a zip file. It may not work correctly there, and Windows may delete the folder later.\n\nExtract all files to a folder of their own first, then start bevel95.exe from that folder."
        );
        assert_eq!((LAUNCH_ANYWAY, EXIT), ("Launch Anyway", "Exit"));
        assert!(log_line(&Verdict::InTempFolder).unwrap().starts_with("start: "));
        assert!(INCOMPLETE_COPY.contains("Download it again, or run the installer."));
        let one = missing_message(&["Internet Explorer (explorer-web.exe)".into()]);
        assert!(one.starts_with("This program is missing from Bevel95's folder: Internet Explorer (explorer-web.exe)."), "{one}");
        assert!(one.contains("Windows Security > Protection history") && one.contains("removed it"));
        let two = missing_message(&["A (a.exe)".into(), "B (b.exe)".into()]);
        assert!(two.starts_with("These programs are missing from Bevel95's folder: A (a.exe), B (b.exe).") && two.contains("removed them"), "{two}");
        assert_eq!(log_line(&Verdict::Whole), None);
        assert!(log_line(&Verdict::FromZip).unwrap().starts_with("start refused"));
    }
}
