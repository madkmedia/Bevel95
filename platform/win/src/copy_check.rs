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

/// The box before a whole portable copy starts from a temporary folder (`Verdict::InTempFolder`):
/// Windows' own message box (the art file and the look are not read yet, as for `FROM_ZIP`), its two
/// buttons named "Launch Anyway" and "Exit" by a hook on this thread alone while it opens (OK and
/// Cancel underneath, so Esc and the box's X are Exit; Exit the default). True: Launch Anyway.
fn ask_launch_anyway() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT,
    };
    let text = crate::util::wide(rule::TEMP_FOLDER);
    let title = crate::util::wide(bevel_core::about::NAME);
    // SAFETY: a hook on this thread only, taken away when the box is activated (or after it);
    // null-terminated strings; no owner window.
    unsafe {
        let hook = SetWindowsHookExW(WH_CBT, Some(name_buttons), std::ptr::null_mut(), GetCurrentThreadId());
        HOOK.with(|h| h.set(hook as usize));
        let answer = MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST);
        let left = HOOK.with(|h| h.replace(0));
        if left != 0 {
            UnhookWindowsHookEx(left as _);
        }
        answer == IDOK
    }
}

thread_local! {
    /// The hook that names the box's buttons, while it is in place.
    static HOOK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The hook's procedure: when the box is activated, its OK and Cancel are named "Launch Anyway" and
/// "Exit" and made wide enough for their words; then the hook takes itself away.
unsafe extern "system" fn name_buttons(code: i32, wparam: usize, lparam: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{CallNextHookEx, HCBT_ACTIVATE, UnhookWindowsHookEx};
    if code == HCBT_ACTIVATE as i32 {
        // SAFETY: the window being activated is the message box of this thread.
        unsafe { rename(wparam as windows_sys::Win32::Foundation::HWND) };
        let hook = HOOK.with(|h| h.replace(0));
        if hook != 0 {
            // SAFETY: our own hook, taken away once.
            unsafe { UnhookWindowsHookEx(hook as _) };
        }
    }
    // SAFETY: the next hook in the chain (the first argument is ignored).
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// # Safety
/// `dialog` is a live message box with OK and Cancel.
unsafe fn rename(dialog: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Foundation::{POINT, RECT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetTextExtentPoint32W, HGDIOBJ, MapWindowPoints, ReleaseDC, SelectObject};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindowRect, IDCANCEL, IDOK, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetDlgItemTextW, SetWindowPos, WM_GETFONT};
    // SAFETY: plain calls on the box's own buttons; the DC got is released.
    unsafe {
        let (ok, cancel) = (GetDlgItem(dialog, IDOK), GetDlgItem(dialog, IDCANCEL));
        if ok.is_null() || cancel.is_null() {
            return;
        }
        let (go, exit) = (crate::util::wide(rule::LAUNCH_ANYWAY), crate::util::wide(rule::EXIT));
        SetDlgItemTextW(dialog, IDOK, go.as_ptr());
        SetDlgItemTextW(dialog, IDCANCEL, exit.as_ptr());
        // Both buttons as wide as "Launch Anyway" needs, the right one keeping its right edge.
        let place = |b| {
            let mut r = RECT::default();
            GetWindowRect(b, &mut r);
            let mut p = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
            MapWindowPoints(std::ptr::null_mut(), dialog, p.as_mut_ptr(), 2);
            (p[0].x, p[0].y, p[1].x - p[0].x, p[1].y - p[0].y)
        };
        let (okx, oky, w, h) = place(ok);
        let (cx, cy, _, _) = place(cancel);
        let dc = GetDC(ok);
        let font = SendMessageW(ok, WM_GETFONT, 0, 0);
        let old = SelectObject(dc, font as HGDIOBJ);
        let mut size = SIZE::default();
        GetTextExtentPoint32W(dc, go.as_ptr(), (go.len() - 1) as i32, &mut size);
        SelectObject(dc, old);
        ReleaseDC(ok, dc);
        let need = size.cx + h;
        if need > w {
            let gap = cx - (okx + w);
            let new_cancel = cx + w - need;
            let new_ok = (new_cancel - gap - need).max(0);
            SetWindowPos(cancel, std::ptr::null_mut(), new_cancel, cy, need, h, SWP_NOZORDER | SWP_NOACTIVATE);
            SetWindowPos(ok, std::ptr::null_mut(), new_ok, oky, need, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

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
            // Asked before anything is changed: Exit (the default, also the box closed) ends here,
            // having written nothing. Bevel95's test modes show no box and go on, as before (their
            // tests run unattended).
            if crate::start_failure::in_test_mode() {
                return true;
            }
            let go = ask_launch_anyway();
            if go && let Some(line) = rule::log_line(&verdict) {
                log::log(&format!("{line}: Launch Anyway"));
            }
            // A file named only (restore-taskbar.exe) is still named once the bar shows.
            if go && !facts.named_only.is_empty() && let Ok(mut list) = TO_TELL.lock() {
                *list = facts.named_only.clone();
            }
            go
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
    let quiet = crate::welcome_window::held() || std::env::var_os("BEVEL95_NO_SETUP").is_some() || std::env::var_os("BEVEL95_SETUP_TEST").is_some();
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

/// restore-taskbar.exe's name in the message that names a missing program.
const RESTORE_NAME: &str = "Restore Windows taskbar";

/// What the rule needs to know of the copy whose bar is `exe`. `installed`: the installed folder;
/// `portable`: this run keeps its data beside the copy; `temps`: the temporary folders.
fn facts_for(exe: &Path, installed: &Path, portable: bool, temps: &[PathBuf], one_file: bool) -> Facts {
    let root = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let all: Vec<(&str, &str)> = crate::start_menu::companions().collect();
    let missing: Vec<String> = all
        .iter()
        .filter(|(_, file)| crate::start_menu::companion_file(&root, file).is_none())
        .map(|(name, file)| format!("{name} ({file})"))
        .collect();
    // The way back without bevel95.exe, beside it (2026-12-06): named like a missing program, never a
    // reason to refuse a copy (the review of 2026-12-06, finding 5: not counted, not "anything
    // missing" in a temporary folder).
    let restore = bevel_core::own_shortcuts::RESTORE_PROGRAM;
    let named_only = if root.join(restore).is_file() { Vec::new() } else { vec![format!("{RESTORE_NAME} ({restore})")] };
    Facts {
        named_only,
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
/// lower case, with one ending backslash. The nearest part of `p` that exists is asked for its final
/// name and the parts below it that do not exist are added as they are, so a folder compares alike
/// whether it exists or not and whether it was named in its short form (a temporary folder under a
/// profile folder in its short form such as `LONGNA~1`, as Windows sets TEMP for many accounts) or
/// its long one.
fn comparable(p: &Path) -> String {
    let (found, rest) = nearest_existing(p);
    comparable_text(&found, &rest)
}

/// The nearest folder of `p` (itself or one above it) that Windows can name in its final form, in
/// that form, and the names below it, top first. When none can be named: `p` as it is, no names.
fn nearest_existing(p: &Path) -> (String, Vec<String>) {
    let mut below = Vec::new();
    let mut at = p;
    loop {
        if let Ok(full) = std::fs::canonicalize(at) {
            below.reverse();
            return (full.to_string_lossy().into_owned(), below);
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                below.push(name.to_string_lossy().into_owned());
                at = parent;
            }
            _ => return (p.to_string_lossy().into_owned(), Vec::new()),
        }
    }
}

/// The comparable text of a folder named `found` (as Windows gave it, or as written) with the names
/// `below` under it: lower case, without the `\\?\` prefix, a share's `\\server\share` written as its
/// final name reads (`unc\server\share`), one ending backslash.
fn comparable_text(found: &str, below: &[String]) -> String {
    let lower = found.to_lowercase();
    let mut text = match lower.strip_prefix(r"\\?\") {
        Some(rest) => rest.to_string(),
        None => match lower.strip_prefix(r"\\") {
            Some(share) => format!("unc\\{share}"),
            None => lower,
        },
    };
    for name in below {
        text = format!("{}\\{}", text.trim_end_matches('\\'), name.to_lowercase());
    }
    format!("{}\\", text.trim_end_matches('\\'))
}

/// Whether the folder of comparable text `dir` is the one of `parent` or lies inside it: whole names
/// only (both end in a backslash, so `c:\temp2\` is not inside `c:\temp\`).
fn within(dir: &str, parent: &str) -> bool {
    dir.starts_with(parent)
}

/// Whether folder `dir` is `parent` or lies inside it.
fn inside(dir: &Path, parent: &Path) -> bool {
    if parent.as_os_str().is_empty() {
        return false;
    }
    within(&comparable(dir), &comparable(parent))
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
        std::fs::write(root.join(bevel_core::own_shortcuts::RESTORE_PROGRAM), b"restore").unwrap();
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
        // restore-taskbar.exe missing (2026-12-06): named once, never a refusal, never counted (the
        // review of 2026-12-06, finding 5); with every program missing too, the copy is incomplete as
        // before (because of the programs); with all programs but one missing it starts and names
        // them; a whole portable copy in a temporary folder that lacks only it gets the ordinary
        // temporary-folder box, not the zip's refusal.
        let restore = bevel_core::own_shortcuts::RESTORE_PROGRAM;
        let without = |root: &Path, leave_out: usize| {
            let exe = copy_in(root, true, leave_out);
            std::fs::remove_file(root.join(restore)).unwrap();
            exe
        };
        let named = format!("Restore Windows taskbar ({restore})");
        assert_eq!(verdict(&without(&installed, 0), false), Verdict::Tell(vec![named.clone()]));
        assert_eq!(verdict(&without(&elsewhere, 0), true), Verdict::Tell(vec![named]));
        assert_eq!(verdict(&without(&elsewhere, all), true), Verdict::Incomplete);
        assert!(matches!(verdict(&without(&elsewhere, all - 1), true), Verdict::Tell(n) if n.len() == all), "all programs but one, and this one");
        assert_eq!(verdict(&without(&zip, 0), true), Verdict::InTempFolder);
        assert_eq!(facts_for(&without(&zip, 0), &installed, true, &temps, false).named_only, vec![format!("Restore Windows taskbar ({restore})")]);
        assert_eq!(verdict(&without(&zip, 1), true), Verdict::FromZip, "a program missing there is still the zip's case");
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

    /// The text arithmetic alone, without Windows: a folder found by Windows and the names below it
    /// that do not exist, the prefixes, a share in both spellings, and whole names only.
    #[test]
    fn comparable_text_joins_whole_names() {
        let below = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(comparable_text(r"\\?\C:\People\Some One", &below(&["Temp", "x"])), r"c:\people\some one\temp\x\");
        assert_eq!(comparable_text(r"C:\People\Some One\", &[]), r"c:\people\some one\");
        assert_eq!(comparable_text(r"\\?\C:\", &below(&["Temp"])), r"c:\temp\");
        assert_eq!(comparable_text(r"\\?\UNC\Server\Share", &below(&["Temp"])), comparable_text(r"\\server\share\temp", &[]));
        assert!(is_root(&comparable_text(r"\\server\share", &[])) && is_root(&comparable_text(r"\\?\UNC\server\share\", &[])));
        assert_eq!(comparable_text("", &[]), "\\");
        let temp = comparable_text(r"C:\Temp", &[]);
        assert!(within(&comparable_text(r"\\?\C:\Temp", &below(&["x"])), &temp));
        assert!(within(&temp, &temp));
        assert!(!within(&comparable_text(r"C:\Temp2", &below(&["x"])), &temp), "a prefix is not a parent");
        assert!(!within(&comparable_text(r"C:\", &below(&["Tempest", "x"])), &temp));
    }

    /// A folder named in its short (8.3) form compares equal to its long form, whether the last part
    /// exists or not (GitHub's runner sets TEMP in the short form). A scratch folder with a long name is
    /// made in the temporary folder and Windows asked for its short name; on a volume without short
    /// names Windows gives the long one back, and the test says so and passes without proving it.
    #[test]
    fn short_and_long_forms_compare_alike() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let long = std::env::temp_dir().join(format!("bevel95 short name check {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&long);
        std::fs::create_dir_all(long.join("there")).unwrap();
        let wide: Vec<u16> = long.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut buffer = vec![0u16; 1024];
        // SAFETY: a null-terminated name and a buffer of the length given.
        let n = unsafe { GetShortPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        assert!(n > 0 && n < buffer.len(), "Windows named the scratch folder");
        let short = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..n]));
        let last = long.file_name().unwrap().to_string_lossy().to_lowercase();
        if short.file_name().unwrap().to_string_lossy().to_lowercase() == last {
            eprintln!("short_and_long_forms_compare_alike: this volume gives no short names; nothing proved");
        } else {
            assert_ne!(short, long);
        }
        for (a, b) in [(&short, &long), (&long, &short)] {
            assert!(inside(&a.join("there"), b), "an existing last part");
            assert!(inside(&a.join("not there"), b), "a missing last part");
            assert!(inside(&a.join("not there").join("deeper"), b), "two missing parts");
            assert!(inside(a, b) && same_folder(a, b));
            assert!(!inside(Path::new(&format!("{}2", a.display())).join("x").as_path(), b), "a prefix is not a parent");
        }
        std::fs::remove_dir_all(&long).unwrap();
    }
}
