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
/// Whether to say once the bar shows that this whole portable copy is in a temporary folder
/// (`Verdict::InTempFolder`).
static TELL_TEMP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
        Verdict::InTempFolder => {
            TELL_TEMP.store(true, std::sync::atomic::Ordering::SeqCst);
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
    let in_temp = TELL_TEMP.swap(false, std::sync::atomic::Ordering::SeqCst);
    let quiet = crate::welcome_window::held() || std::env::var_os("BEVEL95_NO_SETUP").is_some() || std::env::var_os("BEVEL95_SETUP_TEST").is_some();
    if in_temp {
        if let Some(line) = rule::log_line(&Verdict::InTempFolder) {
            log::log(&line);
        }
        if !quiet {
            crate::confirm_window::message(bevel_core::about::NAME, rule::TEMP_FOLDER);
        }
    }
    if names.is_empty() {
        return;
    }
    if let Some(line) = rule::log_line(&Verdict::Tell(names.clone())) {
        log::log(&line);
    }
    if quiet {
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
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
    narrow_only(candidate_temp_folders(), profile.as_deref())
}

/// The temporary folders that are not too broad to mean anything (the review of 2026-12-06, S7): a
/// TEMP or TMP set to a drive's root, to the profile folder or to a folder that holds it would make
/// every copy below it "temporary", so such a folder is left out.
fn narrow_only(list: Vec<PathBuf>, profile: Option<&Path>) -> Vec<PathBuf> {
    list.into_iter()
        .filter(|t| !t.as_os_str().is_empty() && !is_root(&comparable(t)) && !profile.is_some_and(|p| inside(p, t)))
        .collect()
}

/// Whether a folder in `comparable` form is a drive's root (`c:\`) or a share's top
/// (`\\server\share\`, or `unc\server\share\` as a canonical name reads once its prefix is gone).
fn is_root(text: &str) -> bool {
    let t = text.trim_end_matches('\\');
    if let Some(rest) = t.strip_prefix("unc\\").or_else(|| t.strip_prefix("\\\\")) {
        return rest.matches('\\').count() <= 1;
    }
    t.len() <= 2
}

/// Every folder that may be a temporary one, before the broad ones are left out.
fn candidate_temp_folders() -> Vec<PathBuf> {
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
        assert_eq!(verdict(&copy_in(&zip, true, 0), true), Verdict::InTempFolder, "a whole portable copy in a temporary folder starts and says so");
        assert_eq!(verdict(&copy_in(&zip, true, 0), false), Verdict::Whole, "a whole copy there that is not portable goes on to Setup");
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

    /// S7: a TEMP or TMP set to a drive's root, the profile folder or a folder above it is left out,
    /// so it does not make every copy below it "temporary"; an ordinary temporary folder stays.
    #[test]
    fn a_broad_temporary_folder_is_left_out() {
        let profile = Path::new("Q:\\People\\Some One");
        let list = vec![
            PathBuf::from("C:\\"),
            PathBuf::from("Q:\\"),
            PathBuf::from("Q:\\People\\Some One"),
            PathBuf::from("Q:\\People"),
            PathBuf::from(""),
            PathBuf::from("Q:\\People\\Some One\\AppData\\Local\\Temp"),
            PathBuf::from("C:\\Windows\\Temp"),
        ];
        assert_eq!(
            narrow_only(list, Some(profile)),
            [PathBuf::from("Q:\\People\\Some One\\AppData\\Local\\Temp"), PathBuf::from("C:\\Windows\\Temp")]
        );
        assert!(is_root("c:\\") && is_root("unc\\server\\share\\") && is_root("\\\\server\\share\\"));
        assert!(!is_root("c:\\temp\\") && !is_root("unc\\server\\share\\temp\\"));
        // This PC's own temporary folders are all narrow ones.
        assert!(temp_folders().iter().any(|t| inside(&std::env::temp_dir().join("x"), t)));
    }
}
