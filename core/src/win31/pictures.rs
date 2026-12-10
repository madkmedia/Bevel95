//! Which of 3.1's own pictures a program of today's Windows shows under the 3.1 look (2026-12-10, the
//! person: "Was there no notepad icon that already came with 3.1?"): a program that 3.1 had, or that
//! stands where a 3.1 program stood, gets that program's picture, cut from the 3.1 Reference PC's
//! files (`art/src/win31.rs`). Recognised as the classic looks recognise windows (`window_icons`): by
//! the program's file name, the window's class, the Store app's identity (its package family: today's
//! Notepad, Calculator, Paint, Clock, Sound Recorder, Media Player and Settings are Store apps), or the
//! kind of place a File Explorer window shows (`ClassicWindow`); never by the window's title.
//!
//! 3.1 had no folder windows: every folder window (`ClassicWindow::Folder`, My Computer, My Documents,
//! the Recycle Bin) gets File Manager's file cabinet, the picture that stood for "files" in 3.1. Its
//! folder pictures were only the small ones inside File Manager's own window, never program icons.
//! Task Manager, and every program 3.1 did not have, keeps its own picture (reduced: `reduce`).

use crate::window_icons::ClassicWindow;

/// What is known of a window (all optional; the file name and class as Windows gives them).
#[derive(Clone, Copy, Debug, Default)]
pub struct Known<'a> {
    /// The program's file name ("notepad.exe"), or its whole path.
    pub program: &'a str,
    /// The window's class ("ConsoleWindowClass").
    pub class: &'a str,
    /// A Store app's identity ("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App").
    pub app: Option<&'a str>,
    /// The classic looks' kind of a File Explorer window, Notepad's and Control Panel's.
    pub kind: Option<ClassicWindow>,
}

/// Program files of today's Windows and the 3.1 picture each shows.
const BY_FILE: &[(&str, &str)] = &[
    ("notepad.exe", "program/notepad"),
    ("calc.exe", "program/calc"),
    ("calculatorapp.exe", "program/calc"),
    ("win32calc.exe", "program/calc"),
    ("mspaint.exe", "program/pbrush"),
    ("pbrush.exe", "program/pbrush"),
    ("cmd.exe", "program/msdos"),
    ("powershell.exe", "program/msdos"),
    ("powershell_ise.exe", "program/msdos"),
    ("pwsh.exe", "program/msdos"),
    ("conhost.exe", "program/msdos"),
    ("openconsole.exe", "program/msdos"),
    ("windowsterminal.exe", "program/msdos"),
    ("wt.exe", "program/msdos"),
    ("control.exe", "program/control"),
    ("systemsettings.exe", "program/control"),
    ("charmap.exe", "program/charmap"),
    ("soundrecorder.exe", "program/soundrec"),
    ("soundrec.exe", "program/soundrec"),
    ("wmplayer.exe", "program/mplayer"),
    ("mplayer2.exe", "program/mplayer"),
    ("microsoft.media.player.exe", "program/mplayer"),
    ("wordpad.exe", "program/write"),
    ("write.exe", "program/write"),
    ("regedit.exe", "program/regedit"),
    ("regedt32.exe", "program/regedit"),
    ("hh.exe", "program/winhelp"),
    ("winhlp32.exe", "program/winhelp"),
    ("winhelp.exe", "program/winhelp"),
    ("clipbrd.exe", "program/clipbrd"),
    ("packager.exe", "program/packager"),
    ("hypertrm.exe", "program/terminal"),
];

/// Window classes that say what the window is whatever its program file.
const BY_CLASS: &[(&str, &str)] = &[("ConsoleWindowClass", "program/msdos"), ("CASCADIA_HOSTING_WINDOW_CLASS", "program/msdos")];

/// Store apps by their package family's name (the identity's part before "_").
const BY_APP: &[(&str, &str)] = &[
    ("Microsoft.WindowsNotepad", "program/notepad"),
    ("Microsoft.WindowsCalculator", "program/calc"),
    ("Microsoft.Paint", "program/pbrush"),
    ("Microsoft.MSPaint", "program/pbrush"),
    ("Microsoft.WindowsTerminal", "program/msdos"),
    ("Microsoft.WindowsTerminalPreview", "program/msdos"),
    ("Microsoft.WindowsAlarms", "program/clock"),
    ("Microsoft.WindowsSoundRecorder", "program/soundrec"),
    ("Microsoft.ZuneMusic", "program/mplayer"),
    ("windows.immersivecontrolpanel", "program/control"),
];

/// The 3.1 picture a window of today's Windows shows, if 3.1 had its program (`program/...`).
pub fn for_window(k: Known) -> Option<&'static str> {
    match k.kind {
        Some(ClassicWindow::Folder | ClassicWindow::MyComputer | ClassicWindow::MyDocuments | ClassicWindow::RecycleBin) => {
            return Some("program/winfile");
        }
        Some(ClassicWindow::ControlPanel) => return Some("program/control"),
        Some(ClassicWindow::Notepad) => return Some("program/notepad"),
        None => {}
    }
    if let Some(app) = k.app {
        let app = app.strip_prefix(crate::programs::APP_PREFIX).unwrap_or(app);
        let family = app.split('!').next().unwrap_or("").split('_').next().unwrap_or("");
        if let Some((_, p)) = BY_APP.iter().find(|(f, _)| f.eq_ignore_ascii_case(family)) {
            return Some(p);
        }
    }
    let file = k.program.rsplit(['\\', '/']).next().unwrap_or("");
    if let Some((_, p)) = BY_FILE.iter().find(|(f, _)| f.eq_ignore_ascii_case(file)) {
        return Some(p);
    }
    BY_CLASS.iter().find(|(c, _)| *c == k.class).map(|(_, p)| *p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(p: &str) -> Option<&'static str> {
        for_window(Known { program: p, ..Known::default() })
    }

    fn app(id: &str) -> Option<&'static str> {
        for_window(Known { program: "C:\\Windows\\System32\\ApplicationFrameHost.exe", app: Some(id), ..Known::default() })
    }

    #[test]
    fn programs_3_1_had_get_3_1s_picture() {
        assert_eq!(file("C:\\Windows\\System32\\notepad.exe"), Some("program/notepad"));
        assert_eq!(file("C:\\Program Files\\WindowsApps\\Microsoft.WindowsNotepad_11.2410.21.0_x64__8wekyb3d8bbwe\\Notepad\\Notepad.exe"), Some("program/notepad"));
        assert_eq!(file("C:\\Program Files\\WindowsApps\\Microsoft.Paint_11.2410.28.0_x64__8wekyb3d8bbwe\\PaintApp\\mspaint.exe"), Some("program/pbrush"));
        assert_eq!(file("C:\\Windows\\System32\\cmd.exe"), Some("program/msdos"));
        assert_eq!(file("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"), Some("program/msdos"));
        assert_eq!(file("C:\\Program Files\\WindowsApps\\Microsoft.WindowsTerminal_1.21_x64__8wekyb3d8bbwe\\WindowsTerminal.exe"), Some("program/msdos"));
        assert_eq!(file("C:\\Windows\\System32\\control.exe"), Some("program/control"));
        assert_eq!(file("C:\\Windows\\ImmersiveControlPanel\\SystemSettings.exe"), Some("program/control"));
        assert_eq!(file("C:\\Windows\\System32\\charmap.exe"), Some("program/charmap"));
        assert_eq!(file("C:\\Windows\\regedit.exe"), Some("program/regedit"));
        assert_eq!(file("C:\\Windows\\hh.exe"), Some("program/winhelp"));
        assert_eq!(file("C:\\Program Files\\Windows NT\\Accessories\\wordpad.exe"), Some("program/write"));
        assert_eq!(file("C:\\Program Files\\Windows Media Player\\wmplayer.exe"), Some("program/mplayer"));
        // Task Manager: none in 3.1.
        assert_eq!(file("C:\\Windows\\System32\\Taskmgr.exe"), None);
        assert_eq!(file("C:\\Program Files\\Other\\other.exe"), None);
    }

    #[test]
    fn store_apps_by_their_identity() {
        assert_eq!(app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), Some("program/calc"));
        assert_eq!(app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), Some("program/notepad"));
        assert_eq!(app("Microsoft.Paint_8wekyb3d8bbwe!App"), Some("program/pbrush"));
        assert_eq!(app("Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"), Some("program/clock"));
        assert_eq!(app("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe!App"), Some("program/soundrec"));
        assert_eq!(app("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), Some("program/mplayer"));
        assert_eq!(app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"), Some("program/control"));
        assert_eq!(app("Microsoft.WindowsStore_8wekyb3d8bbwe!App"), None);
        // A shortcut to a Store app, in the Programs menu's form.
        assert_eq!(app("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), Some("program/calc"));
    }

    #[test]
    fn folder_windows_get_file_managers_picture() {
        for kind in [ClassicWindow::Folder, ClassicWindow::MyComputer, ClassicWindow::MyDocuments, ClassicWindow::RecycleBin] {
            assert_eq!(for_window(Known { program: "explorer.exe", kind: Some(kind), ..Known::default() }), Some("program/winfile"));
        }
        assert_eq!(for_window(Known { program: "explorer.exe", kind: Some(ClassicWindow::ControlPanel), ..Known::default() }), Some("program/control"));
        // Explorer's other windows keep their own.
        assert_eq!(for_window(Known { program: "explorer.exe", class: "#32770", ..Known::default() }), None);
    }

    #[test]
    fn console_windows_by_their_class() {
        assert_eq!(for_window(Known { program: "", class: "ConsoleWindowClass", ..Known::default() }), Some("program/msdos"));
    }

    #[test]
    fn never_by_the_title_and_every_picture_exists() {
        // The table names only pictures that are there.
        for (_, p) in BY_FILE.iter().chain(BY_CLASS).chain(BY_APP) {
            assert!(crate::win31::program_picture(p).is_some(), "{p}");
        }
    }
}
