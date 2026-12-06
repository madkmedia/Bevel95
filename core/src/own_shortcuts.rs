//! Bevel95's own desktop shortcuts (the owner, 2026-12-03): their names, in this one place, and
//! the rules by which a shortcut is known as one of them.
//!
//! Two shortcuts: "Bevel95" starts the bar, and the exit shortcut runs `restore-taskbar.exe` beside
//! it (since 2026-12-06: the way back that needs no other file of Bevel95's, `RESTORE_PROGRAM`; a
//! copy without it, and every earlier install, has `bevel95.exe --restore`, which every maker,
//! finder and remover still knows as the exit shortcut, and an update rewrites). The exit shortcut
//! is named "Exit Bevel95 - Return to Windows 11", or "... Windows 10" on a PC whose
//! Windows is 10 (Windows 11 is build 22000 and up; the Windows side reads the true build with
//! RtlGetVersion, `tools\install.ps1` reads Windows' own CurrentBuildNumber). Until 2026-12-03 it
//! was "Restore Windows taskbar" (Bevel95 was only a taskbar then). An update replaces a shortcut of
//! an earlier name by the current one, but only one that is Bevel95's: judged by its target (this
//! copy's bevel95.exe) and its arguments (`--restore`), never by its name alone.
//!
//! The classic desktop leaves out a shortcut that starts what already runs (`starts_the_bar`: this
//! copy's bevel95.exe with no argument, or only the portable flag); the exit shortcut stays on it.
//!
//! `tools\install.ps1` holds the same names and the same build number (a test reads it).

/// The shortcut that starts Bevel95: its name, arguments and description.
pub const START_NAME: &str = crate::product_name!();
pub const START_ARGUMENTS: &str = "";
pub const START_TEXT: &str = "Start the Windows 95-style taskbar";

/// The exit shortcut's arguments and description (what it does is the old "Restore Windows
/// taskbar"'s: it closes Bevel95 and gives Windows' own taskbar back). `EXIT_ARGUMENTS` are its
/// earlier form's, with bevel95.exe as its target.
pub const EXIT_ARGUMENTS: &str = "--restore";

/// The program the exit shortcut starts since 2026-12-06, beside bevel95.exe in the copy's folder,
/// with no arguments (`RESTORE_ARGUMENTS`).
pub const RESTORE_PROGRAM: &str = "restore-taskbar.exe";
pub const RESTORE_ARGUMENTS: &str = "";
pub const EXIT_TEXT: &str = concat!("Exit ", crate::product_name!(), " and bring back the Windows taskbar");

/// How the exit shortcut's name starts; the Windows number follows (`exit_name`).
pub const EXIT_NAME_START: &str = concat!("Exit ", crate::product_name!(), " - Return to Windows ");

/// The first build of Windows 11.
pub const WINDOWS_11_BUILD: u32 = 22000;

/// The names the exit shortcut had before (an update replaces a Bevel95 shortcut of such a name).
pub const OLD_EXIT_NAMES: [&str; 1] = ["Restore Windows taskbar"];

/// What a portable copy adds to both names when the plain ones are taken (`portable_links`).
pub const PORTABLE_SUFFIX: &str = " (portable)";

/// The plain flag a portable copy's programs pass to each other (`bevel_winkit::log::PORTABLE_FLAG`
/// is this one).
pub const PORTABLE_FLAG: &str = "--portable-copy";

/// The Windows the PC runs, by its build: 11 from build 22000 on, else 10 (a build that could not
/// be read counts as 11, today's Windows).
pub fn windows_number(build: Option<u32>) -> u32 {
    match build {
        Some(b) if b < WINDOWS_11_BUILD => 10,
        _ => 11,
    }
}

/// The exit shortcut's name on a PC of Windows build `build`.
pub fn exit_name(build: Option<u32>) -> String {
    format!("{EXIT_NAME_START}{}", windows_number(build))
}

/// Every name the exit shortcut has had or can have, the current one (`exit_name`) first: then the
/// other Windows' (a PC moved from 10 to 11) and the old names.
pub fn exit_names(build: Option<u32>) -> Vec<String> {
    let now = windows_number(build);
    let other = if now == 11 { 10 } else { 11 };
    let mut names = vec![exit_name(build), format!("{EXIT_NAME_START}{other}")];
    names.extend(OLD_EXIT_NAMES.iter().map(|n| n.to_string()));
    names
}

/// The names other than the current one (`exit_names` without its first).
pub fn earlier_exit_names(build: Option<u32>) -> Vec<String> {
    exit_names(build).into_iter().skip(1).collect()
}

/// Whether `stem` (a shortcut's file name without ".lnk") is one of the exit shortcut's names, of
/// any time, with or without the portable copy's suffix (case aside, as Windows' file names).
pub fn is_exit_name(stem: &str) -> bool {
    let lower = stem.to_lowercase();
    let plain = lower.strip_suffix(&PORTABLE_SUFFIX.to_lowercase()).unwrap_or(&lower);
    exit_names(None).iter().any(|n| n.to_lowercase() == plain)
}

/// For a shortcut file named `file_name` that is the current exit shortcut ("Exit Bevel95 - Return
/// to Windows 11.lnk", or its portable twin), the file names it had before (the same suffix);
/// nothing for any other name. The classic desktop carries a saved place over by it.
pub fn earlier_file_names(file_name: &str, build: Option<u32>) -> Vec<String> {
    let lower = file_name.to_lowercase();
    let Some(stem) = lower.strip_suffix(".lnk") else { return Vec::new() };
    let suffix = PORTABLE_SUFFIX.to_lowercase();
    let (plain, portable) = match stem.strip_suffix(&suffix) {
        Some(plain) => (plain, true),
        None => (stem, false),
    };
    if plain != exit_name(build).to_lowercase() {
        return Vec::new();
    }
    earlier_exit_names(build)
        .into_iter()
        .map(|n| format!("{n}{}.lnk", if portable { PORTABLE_SUFFIX } else { "" }))
        .collect()
}

/// Whether a shortcut to this copy's bevel95.exe with these `arguments` starts the bar (no
/// argument, or only the portable flag): it starts what already runs, so the classic desktop leaves
/// it out. The exit shortcut (`--restore`) and any other argument do not.
pub fn starts_the_bar(arguments: &str) -> bool {
    arguments.split_whitespace().all(|a| a.trim_matches('"') == PORTABLE_FLAG)
}

/// Whether a shortcut to this copy's bevel95.exe with these `arguments` is the exit shortcut.
pub fn exits(arguments: &str) -> bool {
    arguments.trim() == EXIT_ARGUMENTS
}

/// Whether a shortcut to this copy's restore-taskbar.exe with these `arguments` is the exit shortcut
/// (no arguments: the program takes none).
pub fn restores(arguments: &str) -> bool {
    arguments.trim() == RESTORE_ARGUMENTS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exit_shortcut_is_named_for_the_windows_it_returns_to() {
        assert_eq!(exit_name(Some(26200)), "Exit Bevel95 - Return to Windows 11");
        assert_eq!(exit_name(Some(22000)), "Exit Bevel95 - Return to Windows 11");
        assert_eq!(exit_name(Some(21999)), "Exit Bevel95 - Return to Windows 10");
        assert_eq!(exit_name(Some(19045)), "Exit Bevel95 - Return to Windows 10");
        assert_eq!(exit_name(None), "Exit Bevel95 - Return to Windows 11");
        assert_eq!(
            exit_names(Some(19045)),
            ["Exit Bevel95 - Return to Windows 10", "Exit Bevel95 - Return to Windows 11", "Restore Windows taskbar"]
        );
        assert_eq!(earlier_exit_names(Some(26200)), ["Exit Bevel95 - Return to Windows 10", "Restore Windows taskbar"]);
        assert_eq!(START_NAME, "Bevel95");
        assert_eq!(EXIT_ARGUMENTS, "--restore");
    }

    #[test]
    fn every_name_of_the_exit_shortcut_is_known_and_no_other() {
        for name in [
            "Restore Windows taskbar",
            "restore windows TASKBAR",
            "Restore Windows taskbar (portable)",
            "Exit Bevel95 - Return to Windows 11",
            "Exit Bevel95 - Return to Windows 10 (portable)",
        ] {
            assert!(is_exit_name(name), "{name}");
        }
        for name in [
            "Bevel95",
            "Bevel95 (portable)",
            "Restore Windows taskbar (2)",
            "Exit Bevel95",
            "Exit Bevel95 - Return to Windows 7",
        ] {
            assert!(!is_exit_name(name), "{name}");
        }
    }

    #[test]
    fn the_current_exit_shortcut_knows_its_earlier_file_names() {
        let build = Some(26200);
        assert_eq!(
            earlier_file_names("Exit Bevel95 - Return to Windows 11.lnk", build),
            ["Exit Bevel95 - Return to Windows 10.lnk", "Restore Windows taskbar.lnk"]
        );
        assert_eq!(
            earlier_file_names("Exit Bevel95 - Return to Windows 11 (portable).lnk", build),
            ["Exit Bevel95 - Return to Windows 10 (portable).lnk", "Restore Windows taskbar (portable).lnk"]
        );
        for other in [
            "Bevel95.lnk",
            "Restore Windows taskbar.lnk",
            "Exit Bevel95 - Return to Windows 10.lnk",
            "Exit Bevel95 - Return to Windows 11",
        ] {
            assert!(earlier_file_names(other, build).is_empty(), "{other}");
        }
    }

    #[test]
    fn only_a_start_without_arguments_starts_the_bar() {
        for args in ["", "  ", "--portable-copy", " --portable-copy ", "\"--portable-copy\""] {
            assert!(starts_the_bar(args), "{args:?}");
        }
        for args in ["--restore", "--setup", "--uninstall", "--portable-copy --restore", "x"] {
            assert!(!starts_the_bar(args), "{args:?}");
        }
        assert!(exits("--restore") && exits(" --restore "));
        assert!(!exits("") && !exits("--restore --setup"));
        assert!(restores("") && restores("  "));
        assert!(!restores("--restore") && !restores("x"));
        assert_eq!(RESTORE_PROGRAM, "restore-taskbar.exe");
    }

    /// tools\install.ps1 makes the same two shortcuts on the owner's PC: the same names, the same
    /// build number for Windows 11, the same old name it replaces.
    #[test]
    fn install_ps1_names_the_shortcuts_the_same() {
        let script = include_str!("../../tools/install.ps1");
        assert!(script.contains(&format!("\"{EXIT_NAME_START}$windows\"")), "the exit shortcut's name");
        assert!(script.contains(&format!("-ge {WINDOWS_11_BUILD}")), "Windows 11's first build");
        assert!(script.contains(&format!("\"{}\"", OLD_EXIT_NAMES[0])), "the old name it replaces");
        assert!(script.contains(&format!("\"{EXIT_TEXT}\"")) && script.contains(&format!("\"{START_TEXT}\"")));
        assert!(script.contains(&format!("\"{EXIT_ARGUMENTS}\"")));
        assert!(script.contains(&format!("\"{RESTORE_PROGRAM}\"")), "the exit shortcut's program since 2026-12-06");
    }
}
