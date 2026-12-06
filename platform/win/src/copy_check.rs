//! Whether this copy may start as a bar where it is (`bevel_core::copy_check`, which holds the rule
//! and what Windows does with a program started from inside a zip). Asked by `main` for the
//! person's own starts of the bar (no argument, `--setup`) right after the data folder is decided,
//! before the art file, Setup or anything of Windows' taskbar: a refused start shows one plain box
//! (`start_failure::refuse`) and ends, having written nothing, and nothing at all in a temporary
//! folder. `--restore`, `--uninstall`, the watchdog and the installer's own steps never ask it, so
//! they work without the companions exactly as they work without the art file.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use bevel_core::copy_check::{self as rule, Facts, Verdict};

use crate::log;

/// Whether the job named by the first argument is a start of the bar by the person (checked).
pub fn checks(first: Option<&str>) -> bool {
    matches!(first, None | Some("--setup"))
}

/// The programs to name once the bar shows (`Verdict::Tell`).
static TO_TELL: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The check at the start: true when the bar's start goes on. A refused start has shown its box
/// (none in Bevel95's test modes) and logged a line only where that cannot be a temporary folder.
pub fn at_start() -> bool {
    let Ok(exe) = std::env::current_exe() else { return true };
    let facts = facts_for(&exe, &log::installed_dir(), log::is_portable_run(), &temp_folders(), crate::install::is_one_file(&exe));
    let verdict = rule::verdict(&facts);
    match &verdict {
        Verdict::Whole => true,
        Verdict::Tell(names) => {
            if let Ok(mut list) = TO_TELL.lock() {
                *list = names.clone();
            }
            true
        }
        Verdict::FromZip | Verdict::Incomplete => {
            // A line only into a log that is not in a temporary folder and that exists already (a
            // first start from a zip leaves no folder behind).
            let data_in_temp = facts.in_temp && facts.portable;
            if !data_in_temp && log::data_dir_exists() && let Some(line) = rule::log_line(&verdict) {
                log::log(&line);
            }
            let text = if verdict == Verdict::FromZip { rule::FROM_ZIP } else { rule::INCOMPLETE_COPY };
            crate::start_failure::refuse(text);
            false
        }
    }
}

/// Once the bar shows: names the missing programs once, in the bar's own message window (and the
/// log). Not while the first-launch welcome holds the screen: then the log only.
pub fn tell_once_shown() {
    let names = TO_TELL.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
    if names.is_empty() {
        return;
    }
    if let Some(line) = rule::log_line(&Verdict::Tell(names.clone())) {
        log::log(&line);
    }
    if crate::welcome_window::held() || std::env::var_os("BEVEL95_NO_SETUP").is_some() || std::env::var_os("BEVEL95_SETUP_TEST").is_some() {
        return;
    }
    crate::confirm_window::message(bevel_core::about::NAME, &rule::missing_message(&names));
}

/// What the rule needs to know of the copy whose bar is `exe`. `installed`: the installed folder;
/// `portable`: this run keeps its data beside the copy; `temps`: the temporary folders.
fn facts_for(exe: &Path, installed: &Path, portable: bool, temps: &[PathBuf], one_file: bool) -> Facts {
    let root = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let all: Vec<(&str, &str)> = crate::start_menu::companions().collect();
    let missing = all
        .iter()
        .filter(|(_, file)| crate::start_menu::companion_file(&root, file).is_none())
        .map(|(name, file)| format!("{name} ({file})"))
        .collect();
    Facts {
        installed: same_folder(&root, installed),
        one_file,
        portable,
        in_temp: temps.iter().any(|t| inside(&root, t)),
        art_beside: root.join(bevel_core::package::ART).is_file(),
        missing,
        companions: all.len(),
    }
}

/// The temporary folders a zip program unpacks into: the user's (Windows' `GetTempPath`, TEMP,
/// TMP, `%LOCALAPPDATA%\Temp`) and Windows' own.
fn temp_folders() -> Vec<PathBuf> {
    let mut list = vec![std::env::temp_dir()];
    for name in ["TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(name) {
            list.push(PathBuf::from(v));
        }
    }
    if let Some(v) = std::env::var_os("LOCALAPPDATA") {
        list.push(PathBuf::from(v).join("Temp"));
    }
    if let Some(v) = std::env::var_os("SystemRoot") {
        let windows = PathBuf::from(v);
        list.push(windows.join("Temp"));
        list.push(windows.join("SystemTemp"));
    }
    list
}

/// A folder's full, long form for comparing (short 8.3 names and links resolved where Windows can),
/// lower case, with one ending backslash.
fn comparable(p: &Path) -> String {
    let full = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let text = full.to_string_lossy().to_lowercase();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    format!("{}\\", text.trim_end_matches('\\'))
}

/// Whether folder `dir` is `parent` or lies inside it.
fn inside(dir: &Path, parent: &Path) -> bool {
    if parent.as_os_str().is_empty() {
        return false;
    }
    comparable(dir).starts_with(&comparable(parent))
}

fn same_folder(a: &Path, b: &Path) -> bool {
    comparable(a) == comparable(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch copy: `root` with bevel95.exe, the art file when `art`, and every program but
    /// `leave_out` of them in programs\.
    fn copy_in(root: &Path, art: bool, leave_out: usize) -> PathBuf {
        let _ = std::fs::remove_dir_all(root);
        std::fs::create_dir_all(root.join("programs")).unwrap();
        std::fs::write(root.join("bevel95.exe"), b"bar").unwrap();
        if art {
            std::fs::write(root.join("bevel95.dat"), b"art").unwrap();
        }
        let all: Vec<_> = crate::start_menu::companions().collect();
        for (_, file) in all.iter().skip(leave_out) {
            std::fs::write(root.join("programs").join(file), b"program").unwrap();
        }
        root.join("bevel95.exe")
    }

    /// The copies of the rule on disk, as `main` meets them: complete, the art file missing, one
    /// program missing, all programs missing; installed, portable, in a temporary folder; and the
    /// jobs that never ask (`--restore`, `--uninstall`, the watchdog, the installer's steps), which
    /// therefore work in each of these copies.
    #[test]
    fn each_copy_on_disk() {
        let base = std::env::temp_dir().join(format!("bevel95-copy-check-{}", std::process::id()));
        let temp = base.join("temp");
        let installed = base.join("installed");
        let elsewhere = base.join("tools").join("Bevel95");
        let zip = temp.join("cebf14ea-2a74-40bd-a964-c17b12c56f01_Bevel95-0.1.13-portable.zip.f01");
        let temps = [temp.clone()];
        let all = crate::start_menu::companions().count();
        let verdict = |exe: &Path, portable: bool| rule::verdict(&facts_for(exe, &installed, portable, &temps, false));
        // Complete.
        assert_eq!(verdict(&copy_in(&installed, true, 0), false), Verdict::Whole);
        assert_eq!(verdict(&copy_in(&elsewhere, true, 0), true), Verdict::Whole);
        assert_eq!(verdict(&copy_in(&zip, true, 0), true), Verdict::FromZip, "a whole portable copy in a temporary folder");
        // The art file missing.
        assert_eq!(verdict(&copy_in(&installed, false, 0), false), Verdict::Whole, "the art file's own message follows");
        assert_eq!(verdict(&copy_in(&elsewhere, false, 0), true), Verdict::Incomplete);
        // One program missing: the installed copy and a portable one start and tell.
        let tell = verdict(&copy_in(&installed, true, 1), false);
        let first = crate::start_menu::companions().next().unwrap();
        assert_eq!(tell, Verdict::Tell(vec![format!("{} ({})", first.0, first.1)]));
        assert!(matches!(verdict(&copy_in(&elsewhere, true, 1), true), Verdict::Tell(n) if n.len() == 1));
        assert_eq!(verdict(&copy_in(&zip, true, 1), false), Verdict::FromZip);
        // All programs missing.
        assert!(matches!(verdict(&copy_in(&installed, true, all), false), Verdict::Tell(n) if n.len() == all));
        assert_eq!(verdict(&copy_in(&elsewhere, true, all), true), Verdict::Incomplete);
        // What Windows' "Run" leaves: bevel95.exe alone in the temporary folder.
        let _ = std::fs::remove_dir_all(&zip);
        std::fs::create_dir_all(&zip).unwrap();
        std::fs::write(zip.join("bevel95.exe"), b"bar").unwrap();
        assert_eq!(verdict(&zip.join("bevel95.exe"), false), Verdict::FromZip);
        // Only the person's starts of the bar ask; every other job works in any of these copies.
        assert!(checks(None) && checks(Some("--setup")));
        for job in ["--restore", "--uninstall", "--prepare-uninstall", "--watchdog", "--watchdog-launch", "--after", "--prepare-install", "--finish-install", "--art-fits", "--list-status", "--welcome"] {
            assert!(!checks(Some(job)), "{job}");
        }
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn folders_compare_by_their_whole_names() {
        let t = std::env::temp_dir();
        assert!(inside(&t.join("x"), &t));
        assert!(inside(&t, &t));
        assert!(!inside(Path::new("C:\\Tempest\\x"), Path::new("C:\\Temp")));
        assert!(inside(Path::new("C:\\TEMP\\x\\"), Path::new("c:\\temp")));
        assert!(!inside(Path::new("C:\\x"), Path::new("")));
    }
}
