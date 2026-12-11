//! The Windows 3.1 style's minimized windows (2026-12-10; decisions.md, "Windows 3.1 look"): which
//! windows show as icons on the desktop and in which order, with their pictures and titles, handed
//! to the desktop's thread (`desktop::set_win31_icons`). In 3.1 only a MINIMIZED window had an icon:
//! an open one is reached by the Task List and Alt+Tab. The order is the order the windows were
//! minimized in (3.1 put a newly minimized window in the first free place; Bevel95 keeps the icons
//! lined up from the bottom-left, so a restored window's place is taken by the next).

use std::sync::Mutex;

use bevel_core::fb::Icon;

use crate::desktop::Win31Icon;

/// The minimized windows in the order they were minimized.
static ORDER: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// What the desktop was last handed (window, title, whether it had its own picture).
static SHOWN: Mutex<Vec<(u64, String, bool)>> = Mutex::new(Vec::new());

/// The order of the icons now: `before`'s still minimized windows in their order, then the newly
/// minimized ones (in the window list's order).
pub fn order(before: &[u64], minimized: &[u64]) -> Vec<u64> {
    let mut out: Vec<u64> = before.iter().copied().filter(|w| minimized.contains(w)).collect();
    out.extend(minimized.iter().copied().filter(|w| !before.contains(w)));
    out
}

/// A program's picture as 3.1 showed it, for Bevel95's own programs that stand in for 3.1's
/// (Program Manager, File Manager, Notepad, Paintbrush, Calculator, Minesweeper, Solitaire): the
/// 3.1 program's own icon, by the program file's name.
pub fn own_picture(program_path: &str) -> Option<Icon> {
    let file = program_path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    let name = match file.as_str() {
        "progman.exe" => "program/progman",
        "folders.exe" => "program/winfile",
        "notepad.exe" if program_path.to_ascii_lowercase().contains("bevel95") => "program/notepad",
        "paint.exe" => "program/pbrush",
        "calculator.exe" => "program/calc",
        "minefield.exe" => "program/winmine",
        "solitaire.exe" => "program/sol",
        _ => return None,
    };
    bevel_core::win31::program_picture(name)
}

/// A window's picture on the 3.1 desktop: Bevel95's own program's 3.1 picture, else its own large
/// picture reduced to 3.1's 16 colors at 32 x 32, else 3.1's picture of a program without one.
pub fn picture(program_path: &str, big: Option<&Icon>) -> (Icon, bool) {
    if let Some(p) = own_picture(program_path) {
        return (p, true);
    }
    match big {
        Some(icon) => (bevel_core::win31::desktop::sixteen(&icon.downscaled(32)), true),
        None => (bevel_core::win31::program_picture("program/window").unwrap_or(Icon { width: 32, height: 32, pixels: vec![0; 1024] }), false),
    }
}

/// The bar's windows read afresh (`bar::refresh`): under the 3.1 style the minimized ones go to
/// the desktop as icons when anything about them changed. `windows`: (window, title, program
/// path, its large picture, minimized).
pub fn windows_read(windows: &[(u64, String, String, Option<Icon>, bool)]) {
    let minimized: Vec<u64> = windows.iter().filter(|w| w.4).map(|w| w.0).collect();
    let now = {
        let Ok(mut order) = ORDER.lock() else { return };
        *order = self::order(&order, &minimized);
        order.clone()
    };
    let icons: Vec<Win31Icon> = now
        .iter()
        .filter_map(|id| windows.iter().find(|w| w.0 == *id))
        .map(|(id, title, path, big, _)| {
            let (picture, own) = picture(path, big.as_ref());
            Win31Icon { window: *id, title: title.clone(), picture, own }
        })
        .collect();
    let shown: Vec<(u64, String, bool)> = icons.iter().map(|i| (i.window, i.title.clone(), i.own)).collect();
    let changed = SHOWN.lock().map(|mut s| std::mem::replace(&mut *s, shown.clone()) != shown).unwrap_or(true);
    if changed {
        crate::desktop::set_win31_icons(icons);
    }
}

/// Program Manager was started for this stretch of the 3.1 style. It is started when the style
/// comes up with Bevel95's bar in charge (`style_came_up`: the bar's start, a switch into the style,
/// the way back from Windows' taskbar); the stretch ends with a switch to Windows' taskbar or the
/// style's end (`stretch_ended`), so the next one starts it again (the review's finding 2).
static PROGMAN_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The look at the style that came up (`check`): since when, the process started (as a number: a
/// handle travels between threads so), and whether Program Manager's window was seen.
struct Look31 {
    since: std::time::Instant,
    process: Option<isize>,
    started: bool,
    seen: bool,
}

static LOOK: std::sync::Mutex<Option<Look31>> = std::sync::Mutex::new(None);

/// This copy's Program Manager window, if it runs: a Bevel95 window titled "Program Manager" whose
/// process is this copy's progman.exe.
pub fn progman_window() -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowExW;
    let own = crate::start_menu::companion_program("progman.exe")?.display().to_string();
    let (class, title) = (crate::util::wide(bevel_winkit::kit::KIT_CLASS), crate::util::wide(bevel_core::progman::TITLE));
    let mut after = std::ptr::null_mut();
    loop {
        // SAFETY: terminated strings; the previous window is only a cursor.
        let window = unsafe { FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), title.as_ptr()) };
        if window.is_null() {
            return None;
        }
        after = window;
        if crate::window_list::program_path(window).eq_ignore_ascii_case(&own) {
            return Some(window);
        }
    }
}

/// The 3.1 style came up with Bevel95's bar in charge (`ours`): Program Manager is started when
/// `session::should_start_progman` says so, and the look at the style begins (`check`).
pub fn style_came_up(ours: bool) {
    use std::sync::atomic::Ordering;
    let present = progman_window().is_some();
    let start = bevel_core::win31::session::should_start_progman(true, ours, PROGMAN_STARTED.load(Ordering::SeqCst), present);
    if !ours {
        return;
    }
    if let Ok(mut l) = LOOK.lock() {
        close_process(l.take());
        *l = Some(Look31 { since: std::time::Instant::now(), process: None, started: start, seen: present });
    }
    if !start {
        return;
    }
    PROGMAN_STARTED.store(true, Ordering::SeqCst);
    let Some(path) = crate::start_menu::companion_program("progman.exe") else {
        crate::log::log("Windows 3.1: Program Manager's program file is missing");
        return;
    };
    let path = path.display().to_string();
    let spawned = bevel_winkit::worker::spawn("start Program Manager", move || {
        let process = launch_with_process(&path);
        if let Ok(mut l) = LOOK.lock()
            && let Some(look) = l.as_mut()
        {
            look.process = process;
        } else if let Some(p) = process {
            close_process_handle(p);
        }
    });
    match spawned {
        Ok(_) => crate::log::log("Windows 3.1: Program Manager is started"),
        Err(e) => crate::log::log(&format!("Windows 3.1: could not start Program Manager: {e}")),
    }
}

/// Starts `path` (with the portable flag of a portable copy) and keeps its process to look at.
fn launch_with_process(path: &str) -> Option<isize> {
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    let (verb, file) = (crate::util::wide("open"), crate::util::wide(path));
    let flag = crate::log::flag_for(std::path::Path::new(path)).map(crate::util::wide);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: flag.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
        nShow: windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: a correctly sized structure whose strings live through the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        crate::log::log("Windows 3.1: Program Manager could not be started (ShellExecuteEx failed)");
        return None;
    }
    (!info.hProcess.is_null()).then_some(info.hProcess as isize)
}

fn close_process_handle(p: isize) {
    // SAFETY: a process handle ShellExecuteEx gave this process, closed once.
    unsafe { windows_sys::Win32::Foundation::CloseHandle(p as windows_sys::Win32::Foundation::HANDLE) };
}

fn close_process(look: Option<Look31>) {
    if let Some(p) = look.and_then(|l| l.process) {
        close_process_handle(p);
    }
}

/// One look at the style that came up (the bar's tick, every 2 s, while Bevel95 is in charge under
/// 3.1): None while there is nothing to judge; else `session::judge`'s verdict (after Fine or Fail
/// no more looks).
pub fn check() -> Option<bevel_core::win31::session::Verdict> {
    use bevel_core::win31::session::{self, Facts, ProgmanProcess, Verdict};
    let mut l = LOOK.lock().ok()?;
    let look = l.as_mut()?;
    if progman_window().is_some() {
        look.seen = true;
    }
    let process = match look.process {
        // SAFETY: a live process handle of ours; a zero-time wait only asks.
        Some(p) => {
            if unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(p as windows_sys::Win32::Foundation::HANDLE, 0) } == 0 {
                ProgmanProcess::Ended
            } else {
                ProgmanProcess::Alive
            }
        }
        // Not started by this look (its window was there already, or it was started earlier in this
        // stretch): counted as alive while it may yet show its window.
        None if !look.started => ProgmanProcess::Alive,
        None => ProgmanProcess::NotStarted,
    };
    let facts = Facts {
        desktop_up: crate::desktop::is_up(),
        progman_file: crate::start_menu::companion_program("progman.exe").is_some(),
        process,
        window_seen: look.seen,
        seconds: look.since.elapsed().as_secs() as u32,
    };
    let verdict = session::judge(facts);
    if verdict != Verdict::Wait {
        close_process(l.take());
    }
    Some(verdict)
}

/// The stretch of the 3.1 style ends (a switch to Windows' taskbar, the style's end): the next
/// stretch starts Program Manager again, and no look is pending.
pub fn stretch_ended() {
    PROGMAN_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut l) = LOOK.lock() {
        close_process(l.take());
    }
}

/// The person left the 3.1 style: this copy's Program Manager is asked to close quietly (a
/// WM_CLOSE from outside: no question, its groups saved when ticked; `Hosted::close_from_outside`).
pub fn close_progman_quietly() {
    if let Some(w) = progman_window() {
        // SAFETY: a posted message to this copy's Program Manager.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(w, windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0) };
        crate::log::log("Windows 3.1: the style ended; Program Manager is asked to close");
    }
}

/// What `window` is now, for the Task List and an icon's system menu (`session::Target`): its
/// process and that process's start; None when the window is gone or its process cannot be read.
pub fn target_of(window: u64) -> Option<bevel_core::win31::session::Target> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let hwnd = window as windows_sys::Win32::Foundation::HWND;
    if !crate::window_list::exists(hwnd) {
        return None;
    }
    let mut pid = 0;
    // SAFETY: plain queries on any window and its process; the handle is closed.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let (mut created, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let read = GetProcessTimes(process, &mut created, &mut a, &mut b, &mut c) != 0;
        CloseHandle(process);
        read.then(|| bevel_core::win31::session::Target {
            window,
            process: pid,
            started: (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
        })
    }
}

/// Whether `remembered` is still the window it was (`session::same_target`); if not, nothing is done.
pub fn still(remembered: Option<bevel_core::win31::session::Target>) -> bool {
    remembered.is_some_and(|t| bevel_core::win31::session::same_target(t, target_of(t.window)))
}

/// The 3.1 style ended: nothing is remembered for the next time.
pub fn forget() {
    stretch_ended();
    crate::desktop::clear_win31_icons();
    if let Ok(mut o) = ORDER.lock() {
        o.clear();
    }
    if let Ok(mut s) = SHOWN.lock() {
        s.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_keep_the_order_of_minimizing() {
        assert_eq!(order(&[], &[5, 3]), vec![5, 3]);
        assert_eq!(order(&[3, 5], &[5, 3, 9]), vec![3, 5, 9], "a new one goes last");
        assert_eq!(order(&[3, 5, 9], &[9, 3]), vec![3, 9], "a restored one leaves its place");
    }

    /// The body of `fn name` in the bar's source (to its first line that is a lone `}`).
    fn body_of<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("fn {name}(")).expect("the function is there");
        let rest = &source[start..];
        &rest[..rest.find("\n}\n").expect("its end")]
    }

    #[test]
    fn leaving_3_1_reserves_the_strip_with_the_stand_in_down() {
        // The live try of 2026-12-10: asked through the notification area's stand-in, Explorer kept the
        // whole screen as the work area after 3.1; the way back from Windows' taskbar did it right.
        let body = body_of(include_str!("bar.rs"), "set_era_saving");
        let (stop, register, again, start) = (
            body.find("tray::stop()").expect("the stand-in goes"),
            body.find("appbar::register(bar, WM_APPBAR.id())").expect("the bar registers"),
            body.find("reposition_anew(bar)").expect("the strip is asked for"),
            body.find("tray::start(bar, placed)").expect("the stand-in comes back"),
        );
        assert!(stop < register && register < again && again < start);
        assert!(body.contains("let leaving_31 = was_31 && !style.is_bar_less()"));
    }

    #[test]
    fn the_fallback_leaves_no_mark_so_the_next_start_tries_3_1_again() {
        let body = body_of(include_str!("bar.rs"), "win31_fallback");
        assert!(!body.contains("failsafe::bar_failed"), "the message says the next start tries 3.1 again");
        assert!(bevel_core::win31::session::fallback_message(false).contains("The next start tries the Windows 3.1 look again"));
    }

    #[test]
    fn bevel95s_own_programs_show_3_1s_pictures() {
        assert!(own_picture("C:\\x\\Bevel95\\programs\\progman.exe").is_some());
        assert!(own_picture("C:\\x\\Bevel95\\programs\\folders.exe").is_some());
        assert!(own_picture("C:\\Windows\\notepad.exe").is_none(), "Windows' own Notepad keeps its own");
        assert!(own_picture("C:\\Program Files\\Other\\other.exe").is_none());
    }
}
