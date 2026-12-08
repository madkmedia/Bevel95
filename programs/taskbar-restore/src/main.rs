//! restore-taskbar.exe: the way back to Windows' own taskbar that needs no other file of Bevel95's
//! (2026-12-06). The desktop's exit shortcut ("Exit Bevel95 - Return to Windows 11") points at it,
//! so the way back still works when an antivirus program has removed bevel95.exe.
//!
//! It does only the opposite of hiding, in this order (`decide`):
//! 1. A running bar of Bevel95 (any copy's) is asked to end, as `bevel95.exe --restore` asks it
//!    (WM_CLOSE to the window of the bar's class: its own exit gives the taskbar back); a short,
//!    bounded wait; no process is ever ended by force.
//! 2. `bevel95.exe --restore` beside this program, when it is there and starts, does the whole,
//!    proven work; when it ends with 0 and no record of Bevel95's is left, nothing more is done.
//! 3. Otherwise the minimal restore here: under the record's lock, the record of Windows' taskbar's
//!    own auto-hide setting put back and read back by the bar's own code (`taskbar_record`), the
//!    record removed once it took (kept when not); with no record auto-hide is left as it is. Then
//!    Windows' taskbar windows are shown and looked at.
//!
//! It writes nothing but the record's removal, keeps no log, takes no options (arguments are
//! ignored, but for the watch mode below) and shows no window unless Windows' taskbar could not be
//! brought back: then one plain message box.
//!
//! **The watch mode** (2026-12-08): `restore-taskbar.exe --watch <bar pid> <bar window>`, started by
//! the bar at its start (through `bevel95.exe --watcher-launch`, so it is not the bar's child), is the
//! watcher that until then lived in bevel95.exe as its watchdog. It waits for the bar's process to
//! end; then, by the watchdog's rules (`decide`, "The watch mode"): nothing when the bar gave Windows'
//! taskbar back itself (`taskbar_watch::GAVE_BACK`) or a bar holds the place again; otherwise the
//! bar's strip given back and the restore here, waiting up to two minutes for an Explorer that is not
//! there. It shows no window at all (also on failure), starts no process, takes no lock while it
//! waits, and is started again by nothing. Its only purpose is Windows' taskbar. A second start while one runs waits a few seconds for it, then does the work
//! itself. Every call that could wait on a hung window is bounded (`RESTORE_WAIT`).
//!
//! The released program has no test mode: with Bevel95's test switch (`BEVEL95_SETUP_TEST`) set it
//! ends at once with `decide::REFUSED`, touching nothing. Only a build for the trials
//! (`--features test-seam`, `seam.rs`) has one, inside an explicit scratch folder: no running bar
//! is asked, Windows' taskbar is never touched (a stand-in taskbar answers), no box shows, and the
//! exit code tells: 0 back, 1 the box would show.
#![windows_subsystem = "windows"]

mod decide;
#[cfg(feature = "test-seam")]
mod seam;

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use bevel_core::taskbar_record::{self as record, AUTOHIDE, Places, RECORD_LOCK, RECORD_WAIT, Restored, Taskbar};
use bevel_core::taskbar_report::{self as report, Known, LOOK_PAUSE, LOOKS, Outcome, View};
use decide::{Mode, Program, Step, Then};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, CreateProcessW, GetExitCodeProcess, OpenProcess, PROCESS_INFORMATION, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, ReleaseMutex, STARTUPINFOW,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{ABM_GETSTATE, ABM_REMOVE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetPropW, GetWindowThreadProcessId, HWND_BROADCAST, HWND_TOPMOST, IsWindow, IsWindowVisible,
    MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW, PostMessageW, RegisterWindowMessageW, SW_SHOWNA, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendNotifyMessageW, SetWindowPos, ShowWindowAsync, WM_CLOSE,
};

/// The build stamp every program of Bevel95 carries (as `bevel_winkit::STAMP`): `tools\release.ps1`
/// checks the version and the commit in each file.
static STAMP: &str = concat!(
    "\0Bevel95 build stamp ",
    env!("CARGO_PKG_VERSION"),
    " ",
    env!("BEVEL95_BUILD"),
    " ",
    env!("BEVEL95_BUILD_TIME"),
    "\0"
);

/// One of these programs at a time: a second waits a few seconds for the first (its box may be
/// showing), then goes on and does the work itself (the record's lock keeps two restores apart, and
/// a second restore finds nothing left to do).
const ONE_AT_A_TIME: &str = "Local\\Bevel95 restore-taskbar";
const ONE_WAIT: Duration = Duration::from_secs(3);
/// How long the restore here (the record put back, Windows' taskbar windows shown and looked at) may
/// take before the person is told: SHAppBarMessage sends to the first "Shell_TrayWnd", which can be
/// a hung Explorer's or a hung bar's stand-in. Its own work takes about 2 s.
const RESTORE_WAIT: Duration = Duration::from_secs(10);
/// How long a running bar is given to close its window, and then its process to end (as
/// `--restore`'s own waits).
const BAR_WINDOW_WAIT: Duration = Duration::from_secs(3);
const BAR_PROCESS_WAIT: Duration = Duration::from_secs(2);
/// How long `bevel95.exe --restore` is waited for (its own waits add up to about 12 s).
const PROGRAM_WAIT: Duration = Duration::from_secs(30);

fn main() {
    std::hint::black_box(STAMP);
    // SAFETY: a plain setting of this process, before any window.
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let test_switch = std::env::var_os("BEVEL95_SETUP_TEST").is_some();
    let dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    let local = local_dir();
    #[cfg(feature = "test-seam")]
    let scratch = seam::scratch_ok(&local, dir.as_deref());
    #[cfg(not(feature = "test-seam"))]
    let scratch = false;
    let mode = decide::mode(cfg!(feature = "test-seam"), test_switch, scratch);
    if mode == Mode::Refuse {
        std::process::exit(decide::REFUSED);
    }
    // The watch mode (2026-12-08): started by the bar, never by the person; no window, no lock while
    // it waits, never a process started.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(told) = bevel_core::taskbar_watch::parse(&args) {
        std::process::exit(match told {
            Some(w) => watch(mode, w, dir.as_deref(), &local),
            None => decide::WATCH_BAD_ARGUMENTS,
        });
    }
    let _one = one_at_a_time();
    let program = dir.as_ref().map(|d| d.join(bevel_core::package::BAR));
    let real = mode == Mode::Real;
    // In the test mode neither a running bar nor a bevel95.exe is ever started or asked: both would
    // act on the real taskbar. Only the restore here is tried there, against the stand-in.
    let bar = if real { bar_window() } else { None };
    let program_there = real && program.as_ref().is_some_and(|p| p.is_file());
    let mut ran = Program::Missing;
    for step in decide::opening(bar.is_some(), program_there) {
        match step {
            Step::AskBarToEnd => ask_bar_to_end(bar.unwrap_or(null_mut())),
            Step::RunProgram => ran = program.as_deref().map_or(Program::Missing, run_restore),
        }
    }
    let installed = local.join("Bevel95");
    let places = record::places_for(dir.as_deref(), &installed, false);
    if decide::after_program(ran, !record::find_counted(&places).is_empty()) == Then::Done {
        return;
    }
    let known = Known { own_autohide: installed.join(record::SEEN_FILE).is_file() };
    let outcome = restore_here(mode, places, known, None).map(|(_, outcome)| outcome);
    let tell = decide::tell_after(outcome);
    if tell && real {
        let (text, title) = (wide(decide::COULD_NOT), wide(bevel_core::about::NAME));
        // SAFETY: valid null-terminated strings; no owner window.
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND) };
    }
    // (A restore still waiting on a hung window ends with the process; the locks it holds are
    // released by Windows then, and the next restore takes them.)
    std::process::exit(i32::from(tell));
}

/// %LOCALAPPDATA%, whose `Bevel95` folder holds Bevel95's record, as every Bevel95 program finds it
/// (`bevel_winkit::log::installed_dir`).
fn local_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// The minimal restore (`decide`, "restore here"), then what is seen; on a thread of its own, waited
/// for at most `RESTORE_WAIT` (None: it did not finish: a window it sent to is hung). `strip`: the
/// watch mode's ended bar's window, whose strip of the screen is given back first (ABM_REMOVE).
fn restore_here(mode: Mode, places: Places, known: Known, strip: Option<usize>) -> Option<(Restored, Outcome)> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let done = match mode {
            #[cfg(feature = "test-seam")]
            Mode::StandIn => seam::restore(&places, known),
            Mode::Real => {
                if let Some(window) = strip {
                    let mut abd = appbar_data(window as HWND);
                    // SAFETY: a correctly sized APPBARDATA; harmless for a window Windows dropped.
                    unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd) };
                }
                let restored = locked(|| record::restore_with(&Windows, &places, &|_| {}));
                show_trays();
                broadcast_taskbar_created();
                (restored, seen_after(restored, &Live, known))
            }
            // (Refused before; a released program has no stand-in.)
            #[allow(unreachable_patterns)]
            _ => (Restored::Nothing, Outcome::NothingToRestore),
        };
        let _ = tx.send(done);
    });
    rx.recv_timeout(RESTORE_WAIT).ok()
}

// ---- The watch mode (2026-12-08; `decide`, "The watch mode") ----

/// `--watch <bar pid> <bar window>`: waits for the bar's process to end, then does what `decide`'s
/// watch table says. No window, also on failure; no process started; while it waits it holds only
/// the bar's process handle. The exit code tells (`decide::watch_exit`).
fn watch(mode: Mode, w: bevel_core::taskbar_watch::Watch, dir: Option<&Path>, local: &Path) -> i32 {
    let ended = wait_for_end(w.bar_pid);
    let place = place_name(mode);
    let watched = decide::after_end(ended, || place_held(place));
    if watched != decide::Watched::Restore {
        return decide::watch_exit(watched, false);
    }
    let installed = local.join("Bevel95");
    let places = || record::places_for(dir, &installed, false);
    let known = Known { own_autohide: installed.join(record::SEEN_FILE).is_file() };
    let strip = (mode == Mode::Real && w.bar_window != 0).then_some(w.bar_window);
    let first = restore_here(mode, places(), known, strip);
    let mut last = first.map(|(_, outcome)| outcome);
    if decide::needs_explorer(first.map(|(restored, _)| restored)) {
        // Explorer down as the bar ended (it crashed or restarts): looked for again, as the watchdog did.
        let waited = decide::wait_for_explorer(
            decide::EXPLORER_WAIT,
            || place_held(place),
            || taskbar_there(mode),
            || {
                let again = restore_here(mode, places(), known, None);
                last = again.map(|(_, outcome)| outcome);
                again.map(|(restored, _)| restored)
            },
            || std::thread::sleep(decide::EXPLORER_LOOK),
        );
        match waited {
            decide::Waited::NewBar => return decide::WATCH_NEW_BAR,
            decide::Waited::NotBack => last = None,
            decide::Waited::Back(_) => {}
        }
    }
    decide::watch_exit(watched, !decide::tell_after(last))
}

/// Waits for the process `pid` to end: opened with SYNCHRONIZE (to wait) and
/// PROCESS_QUERY_LIMITED_INFORMATION (for its exit code only: the one sign an ended bar leaves that it
/// gave Windows' taskbar back itself), the least rights that do; no timeout (the bar may run for days).
fn wait_for_end(pid: u32) -> decide::Ended {
    use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, GetLastError};
    use windows_sys::Win32::System::Threading::INFINITE;
    // SAFETY: a process handle opened, waited on and closed here; a sized out-value.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            // No such process: it ended before this program could open it. Any other refusal: it may
            // run, and cannot be watched.
            return if GetLastError() == ERROR_INVALID_PARAMETER { decide::Ended::Gone } else { decide::Ended::CannotWatch };
        }
        let waited = WaitForSingleObject(process, INFINITE);
        let mut code = 0;
        let got = waited == WAIT_OBJECT_0 && GetExitCodeProcess(process, &mut code) != 0;
        CloseHandle(process);
        match (waited, got) {
            (WAIT_OBJECT_0, true) => decide::Ended::Code(code),
            (WAIT_OBJECT_0, false) => decide::Ended::Gone,
            // The wait itself failed: the process is not known to have ended.
            _ => decide::Ended::CannotWatch,
        }
    }
}

/// The bar's place the watcher looks at: the real one, or in a trial build's test mode the trials' own.
fn place_name(mode: Mode) -> &'static str {
    match mode {
        #[cfg(feature = "test-seam")]
        Mode::StandIn => seam::TRIAL_PLACE,
        _ => record::PLACE_NAME,
    }
}

/// Whether a bar (of any copy) holds the place `name` now: the named mutex exists (a bar started with
/// higher rights makes it one this program may not open: held too, as the bar itself reads it).
fn place_held(name: &str) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError};
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name = wide(name);
    // SAFETY: a null-terminated name; a handle opened is closed at once.
    unsafe {
        let held = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if held.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        CloseHandle(held);
        true
    }
}

/// Whether Explorer's own taskbar is there (the stand-in taskbar of a trial build always is).
fn taskbar_there(mode: Mode) -> bool {
    mode != Mode::Real || !explorer_tray().is_null()
}

fn seen_after(restored: Restored, view: &dyn View, known: Known) -> Outcome {
    let setting = record::setting_of(restored);
    report::outcome(setting, report::look_with(view, setting, known, LOOKS), known)
}

/// `f` under the record's lock, waited for at most `RECORD_WAIT` (then without it, as every restore
/// of Bevel95's goes on).
fn locked<T>(f: impl FnOnce() -> T) -> T {
    let held = hold(RECORD_LOCK, RECORD_WAIT);
    let out = f();
    if let Some(h) = held {
        // SAFETY: our own handle to a mutex this thread owns.
        unsafe {
            ReleaseMutex(h);
            CloseHandle(h);
        }
    }
    out
}

/// Takes the named lock `name`, waiting at most `limit` (one left by a program that ended holding
/// it is taken all the same). None when it was not had.
fn hold(name: &str, limit: Duration) -> Option<HANDLE> {
    let name = wide(name);
    // SAFETY: a null-terminated name; the handle is closed here or by the caller.
    unsafe {
        let h = CreateMutexW(null(), 0, name.as_ptr());
        if h.is_null() {
            return None;
        }
        match WaitForSingleObject(h, limit.as_millis() as u32) {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Some(h),
            _ => {
                CloseHandle(h);
                None
            }
        }
    }
}

/// This program's own lock, held until the process ends, waited for at most `ONE_WAIT`. None: another
/// one still runs (its box may be showing); this one goes on all the same (the review of 2026-12-06,
/// finding 7: a second click had ended without trying).
fn one_at_a_time() -> Option<HANDLE> {
    hold(ONE_AT_A_TIME, ONE_WAIT)
}

/// The window of Bevel95's running bar, any copy's.
fn bar_window() -> Option<HWND> {
    let class = wide(record::BAR_CLASS);
    // SAFETY: a valid class name.
    let bar = unsafe { FindWindowW(class.as_ptr(), null()) };
    (!bar.is_null()).then_some(bar)
}

/// Asks the bar to end as `bevel95.exe --restore` does (its own exit gives the taskbar back), and
/// waits a short, bounded time for its window and then its process. Never ends it by force.
fn ask_bar_to_end(bar: HWND) {
    // SAFETY: plain calls; a stale handle is harmless to them; the process handle is closed.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(bar, &mut pid);
        PostMessageW(bar, WM_CLOSE, 0, 0);
        let started = Instant::now();
        while IsWindow(bar) != 0 && started.elapsed() < BAR_WINDOW_WAIT {
            std::thread::sleep(Duration::from_millis(50));
        }
        if pid != 0 {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !process.is_null() {
                WaitForSingleObject(process, BAR_PROCESS_WAIT.as_millis() as u32);
                CloseHandle(process);
            }
        }
    }
}

/// Runs `program --restore` and waits for it, bounded (it is never ended by force).
fn run_restore(program: &Path) -> Program {
    let app = wide(&program.display().to_string());
    let mut line = wide(&format!("\"{}\" --restore", program.display()));
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    // SAFETY: valid null-terminated strings (the command line writable, as CreateProcessW asks);
    // both handles it gives are closed.
    unsafe {
        if CreateProcessW(app.as_ptr(), line.as_mut_ptr(), null(), null(), 0, 0, null(), null(), &startup, &mut info) == 0 {
            return Program::CouldNotStart;
        }
        CloseHandle(info.hThread);
        let ended = WaitForSingleObject(info.hProcess, PROGRAM_WAIT.as_millis() as u32) == WAIT_OBJECT_0;
        let mut code = 0;
        let got = GetExitCodeProcess(info.hProcess, &mut code) != 0;
        CloseHandle(info.hProcess);
        if !ended || !got { Program::TimedOut } else { Program::Ended(code) }
    }
}

// ---- Windows' taskbar (the same calls as the bar's explorer.rs) ----

/// Windows' own taskbar, through SHAppBarMessage.
struct Windows;

impl Taskbar for Windows {
    fn present(&self) -> bool {
        !explorer_tray().is_null()
    }
    fn stand_in_in_the_way(&self) -> bool {
        stand_in_first() || main_tray() != explorer_tray()
    }
    fn state(&self) -> u32 {
        let mut abd = appbar_data(main_tray());
        // SAFETY: a correctly sized APPBARDATA.
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32 }
    }
    fn set_state(&self, value: u32) {
        let mut abd = appbar_data(main_tray());
        abd.lParam = value as isize;
        // SAFETY: a correctly sized APPBARDATA.
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd) };
    }
    fn pause(&self) {
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Windows' own taskbar as it is now (nothing is changed by looking).
struct Live;

impl View for Live {
    fn explorer(&self) -> bool {
        !explorer_tray().is_null()
    }
    fn visible(&self) -> bool {
        let all = trays();
        // SAFETY: IsWindowVisible accepts any handle.
        !all.is_empty() && all.into_iter().all(|h| unsafe { IsWindowVisible(h) } != 0)
    }
    fn autohide(&self) -> Option<bool> {
        let tray = explorer_tray();
        (!tray.is_null() && !stand_in_first() && main_tray() == tray).then(|| Windows.state() & AUTOHIDE != 0)
    }
    fn pause(&self) {
        std::thread::sleep(LOOK_PAUSE);
    }
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

/// The windows of class `class`, in Windows' order.
fn windows_of(class: &str) -> Vec<HWND> {
    let class = wide(class);
    let mut out = Vec::new();
    let mut after: HWND = null_mut();
    loop {
        // SAFETY: a valid class name; `after` is null or a window this loop just found.
        after = unsafe { FindWindowExW(null_mut(), after, class.as_ptr(), null()) };
        if after.is_null() {
            return out;
        }
        out.push(after);
    }
}

/// Whether `hwnd` is one of Bevel95's stand-ins for the notification area.
fn is_stand_in(hwnd: HWND) -> bool {
    let mark = wide(record::STAND_IN_MARK);
    // SAFETY: GetPropW takes any handle.
    !unsafe { GetPropW(hwnd, mark.as_ptr()) }.is_null()
}

/// The main Windows taskbar window: the first "Shell_TrayWnd" that is not a stand-in of Bevel95's.
fn main_tray() -> HWND {
    windows_of("Shell_TrayWnd").into_iter().find(|&h| !is_stand_in(h)).unwrap_or(null_mut())
}

/// Explorer's own taskbar window: such a window whose process is Windows' own explorer.exe.
fn explorer_tray() -> HWND {
    let explorer = windows_explorer_exe();
    windows_of("Shell_TrayWnd")
        .into_iter()
        .find(|&h| !is_stand_in(h) && program_of(h).is_some_and(|p| p.to_lowercase() == explorer))
        .unwrap_or(null_mut())
}

/// Whether the first "Shell_TrayWnd" (the one SHAppBarMessage talks to) is a stand-in of Bevel95's.
fn stand_in_first() -> bool {
    windows_of("Shell_TrayWnd").first().is_some_and(|&h| is_stand_in(h))
}

/// All of Windows' taskbar windows: the main one and one per other screen.
fn trays() -> Vec<HWND> {
    let main = main_tray();
    let mut out: Vec<HWND> = if main.is_null() { Vec::new() } else { vec![main] };
    out.extend(windows_of("Shell_SecondaryTrayWnd"));
    out
}

/// Shows Windows' taskbar windows again, above every window (posted calls: nothing waits on Explorer).
fn show_trays() {
    for h in trays() {
        // SAFETY: showing another process's window without activating it; posted.
        unsafe {
            ShowWindowAsync(h, SW_SHOWNA);
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

/// Asks every program to add its notification icons to Windows' taskbar again (as `--restore` does).
fn broadcast_taskbar_created() {
    let name = wide("TaskbarCreated");
    // SAFETY: a valid name; a broadcast that does not wait for other programs.
    unsafe {
        let message = RegisterWindowMessageW(name.as_ptr());
        if message != 0 {
            SendNotifyMessageW(HWND_BROADCAST, message, 0, 0);
        }
    }
}

/// The file of the program that owns window `hwnd`.
fn program_of(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    // SAFETY: plain calls; the process handle is closed; the buffer's size is passed.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(process);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Windows' own explorer.exe (in Windows' folder, the system folder's parent), lower case.
fn windows_explorer_exe() -> String {
    let mut buf = [0u16; 512];
    // SAFETY: the buffer's size is passed.
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let system = PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]));
    let windows = system.parent().map_or_else(|| PathBuf::from("C:\\Windows"), Path::to_path_buf);
    windows.join("explorer.exe").to_string_lossy().to_lowercase()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
