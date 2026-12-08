//! The watcher (2026-12-08): `restore-taskbar.exe --watch <bar pid> <bar window>`, the small separate
//! program beside the bar, waits for the bar's process to end and brings Windows' taskbar back unless
//! the bar did so itself (its exit code `taskbar_watch::GAVE_BACK`) or a new bar has taken over. Being
//! another file, it survives bevel95.exe being deleted or blocked while the bar runs (an antivirus
//! removed a running bevel95.exe, and with it the watchdog, which was the same file:
//! decisions.md, "The watcher in restore-taskbar.exe").
//!
//! The bar starts it once, at its start, through a short-lived launcher (`bevel95.exe
//! --watcher-launch`), so it is not the bar's child: Task Manager's "End task" on the bar's group, or
//! "End process tree", would end it along with the bar. Both starts break away from a job the starter
//! may run in, when the job allows it. Nothing ever starts a watcher again: one that ended is gone for
//! that bar's run (the person's decision: the watcher's only purpose is Windows' taskbar; it never
//! starts, restarts or revives anything, and nothing revives it). A missing or refused
//! restore-taskbar.exe is said once in the log; the bar runs on.
//!
//! Also here: starting a program of this copy (`spawn`: the launcher, a Restart's new bar) and the
//! new bar's wait for the old bar's place (`--after`).

use std::ptr::null;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, STILL_ACTIVE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CreateProcessW, GetExitCodeProcess, OpenMutexW, OpenProcess, PROCESS_INFORMATION,
    PROCESS_SYNCHRONIZE, STARTUPINFOW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
};

use crate::log::{log, log_win32};
use crate::util::wide;

/// The command line that starts `exe` with `args`; a portable copy's own starts are flagged
/// (`log::PORTABLE_FLAG`), so a Restart's new bar and the launcher keep its data beside it.
fn command_line(exe: &std::path::Path, args: &str, portable: bool) -> String {
    let flag = if portable { format!(" {}", crate::log::PORTABLE_FLAG) } else { String::new() };
    format!("\"{}\" {args}{flag}", exe.display())
}

/// Starts `program` with the command line `line`, breaking away from the starter's job when that
/// job allows it (a terminal may run us in one; the new process then outlives the job), else
/// without. Its process handle (to close) and id; the thread handle is closed.
fn create(program: &std::path::Path, line: &str) -> Option<(HANDLE, u32)> {
    let app = wide(&program.display().to_string());
    let mut command_line = wide(line);
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    for flags in [CREATE_BREAKAWAY_FROM_JOB, 0] {
        // SAFETY: null-terminated program name and a mutable, null-terminated command line; valid
        // in/out structs.
        let ok = unsafe { CreateProcessW(app.as_ptr(), command_line.as_mut_ptr(), null(), null(), 0, flags, null(), null(), &startup, &mut info) };
        if ok != 0 {
            // SAFETY: we do not need the thread handle.
            unsafe { CloseHandle(info.hThread) };
            return Some((info.hProcess, info.dwProcessId));
        }
    }
    None
}

/// Starts this program (bevel95.exe) again with `args`. Returns its process handle (to close) and id.
pub fn spawn(args: &str) -> Option<(HANDLE, u32)> {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            log(&format!("cannot find bevel95.exe: {e}"));
            return None;
        }
    };
    let started = create(&exe, &command_line(&exe, args, crate::log::is_portable_run()));
    if started.is_none() {
        log_win32(&format!("starting `bevel95 {}`", args.split(' ').next().unwrap_or("")));
    }
    started
}

/// The launcher's answers (its exit code: never the watcher's id any more, the review of 2026-12-08,
/// 3; the launcher logs the id itself).
pub const LAUNCH_WATCHING: u32 = 1;
pub const LAUNCH_NO_SIGNAL: u32 = 2;
pub const LAUNCH_NOT_STARTED: u32 = 4;

/// How long the launcher waits for the watcher's signal.
const SIGNAL_WAIT_MS: u32 = 3000;

/// The handshake's event this bar made (a handle kept for the bar's life), while its watcher has not
/// signalled yet: the tick looks again (`look_late`). 0: none pending.
static PENDING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// What the person is told once the bar shows (`tell_once_shown`).
static TO_TELL: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// The person's words when the watcher could not be started (PROVISIONAL).
pub const NOT_STARTED: &str = "The helper that brings Windows' taskbar back if Bevel95 is closed unexpectedly could not be \
                               started (restore-taskbar.exe). An antivirus program may be blocking it. Bevel95 runs without \
                               it; to return to Windows' taskbar, use Exit.";
/// The person's words when restore-taskbar.exe is not this build's (PROVISIONAL).
pub const OTHER_VERSION: &str = "The helper that brings Windows' taskbar back if Bevel95 is closed unexpectedly \
                                 (restore-taskbar.exe) is from another version of Bevel95, so it was not started. Run the \
                                 installer again. Bevel95 runs without it; to return to Windows' taskbar, use Exit.";

/// Whether the program file `bytes` carries this bar's own build stamp (the review of 2026-12-08, 4:
/// a restore-taskbar.exe of another build, left in use at an update, may not know the watch mode;
/// the unreleased one of 2026-12-06 ignored its arguments and would have closed the bar).
pub fn same_build(bytes: &[u8]) -> bool {
    let own = bevel_core::package::find_stamp(bevel_winkit::STAMP.as_bytes());
    own.is_some() && bevel_core::package::find_stamp(bytes) == own
}

/// Called once by the bar at its start: checks restore-taskbar.exe beside it (there, this build's),
/// makes the handshake's event, has the launcher start the watcher, and says the truth: true only
/// when the watcher signalled that it watches this bar. Otherwise one log line and, once the bar
/// shows, one message (`tell_once_shown`); a watcher that signals later is noted (`look_late`).
pub fn start(bar_pid: u32, bar_hwnd: HWND) -> bool {
    use windows_sys::Win32::System::Threading::CreateEventW;
    let Some(program) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join(bevel_core::own_shortcuts::RESTORE_PROGRAM))) else {
        log("the watcher was not started: this program's folder is not known");
        return false;
    };
    if !program.is_file() {
        // (The copy check names the missing program once; no second message here.)
        log("the watcher was not started: restore-taskbar.exe is not beside bevel95.exe");
        return false;
    }
    if !std::fs::read(&program).is_ok_and(|bytes| same_build(&bytes)) {
        log("the watcher was not started: restore-taskbar.exe is not this build's (its build stamp differs, or it could not be read)");
        tell(OTHER_VERSION);
        return false;
    }
    let copy = bevel_winkit::copy::this_copy();
    let name = wide(&bevel_core::taskbar_watch::signal_name(&copy, bar_pid));
    // SAFETY: a null-terminated name; a manual-reset event, not set; the handle is kept for the
    // bar's life (`PENDING`) or closed below.
    let event = unsafe { CreateEventW(null(), 1, 0, name.as_ptr()) };
    if event.is_null() {
        log_win32("CreateEventW(the watcher's signal)");
    }
    let answer = spawn(&format!("--watcher-launch {bar_pid} {} {copy}", bar_hwnd as usize)).map_or(LAUNCH_NOT_STARTED, |(launcher, _)| {
        let mut code = LAUNCH_NOT_STARTED;
        // SAFETY: a process handle we own, closed right after.
        unsafe {
            if WaitForSingleObject(launcher, SIGNAL_WAIT_MS + 5000) == WAIT_OBJECT_0 {
                GetExitCodeProcess(launcher, &mut code);
            }
            CloseHandle(launcher);
        }
        code
    });
    // SAFETY: a zero-timeout look at our own event.
    let signalled = !event.is_null() && unsafe { WaitForSingleObject(event, 0) } == WAIT_OBJECT_0;
    if signalled {
        log("the watcher watches this bar (restore-taskbar.exe signalled)");
        // SAFETY: our own handle; no longer needed.
        unsafe { CloseHandle(event) };
        return true;
    }
    log(&format!(
        "the watcher did not signal (the launcher's answer {}): this bar runs without a watcher for now; the exit shortcut and Exit still give Windows' taskbar back",
        if answer == STILL_ACTIVE as u32 { 0 } else { answer }
    ));
    tell(NOT_STARTED);
    if !event.is_null() {
        PENDING.store(event as usize, std::sync::atomic::Ordering::SeqCst);
    }
    false
}

/// From the bar's tick: a watcher that signalled after the start's wait is noted once in the log (no
/// second message); nothing is started.
pub fn look_late() {
    use std::sync::atomic::Ordering;
    let event = PENDING.load(Ordering::SeqCst);
    // SAFETY: a zero-timeout look at our own event, closed once seen set.
    if event != 0 && unsafe { WaitForSingleObject(event as HANDLE, 0) } == WAIT_OBJECT_0 && PENDING.swap(0, Ordering::SeqCst) == event {
        log("the watcher signalled late: it watches this bar now");
        // SAFETY: our own handle, taken out of `PENDING` above.
        unsafe { CloseHandle(event as HANDLE) };
    }
}

fn tell(words: &'static str) {
    if let Ok(mut t) = TO_TELL.lock() {
        *t = Some(words);
    }
}

/// Once the bar shows: says once, in the bar's own message window, that the watcher is not there (as
/// a missing program is named: `copy_check::tell_once_shown`). Not while the first-launch welcome
/// holds the screen, nor in the test modes: then the log line only.
pub fn tell_once_shown() {
    let Some(words) = TO_TELL.lock().ok().and_then(|mut t| t.take()) else { return };
    let quiet = crate::welcome_window::held() || std::env::var_os("BEVEL95_NO_SETUP").is_some() || std::env::var_os("BEVEL95_SETUP_TEST").is_some();
    if !quiet {
        crate::confirm_window::message(bevel_core::about::NAME, words);
    }
}

/// `--watcher-launch <bar pid> <bar window> <copy>`: starts `restore-taskbar.exe --watch <bar pid>
/// <bar window> <copy>` beside this program, logs its id, and waits (at most `SIGNAL_WAIT_MS`) for
/// its signal. Exits with `LAUNCH_WATCHING`, `LAUNCH_NO_SIGNAL` or `LAUNCH_NOT_STARTED` (said in the
/// log with Windows' error number).
pub fn launch(bar_pid: u32, bar_hwnd: usize, copy: &str) -> u32 {
    use bevel_core::taskbar_watch::{Start, Watch, arguments, parse, signal_name};
    use windows_sys::Win32::System::Threading::OpenEventW;
    let Some(program) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join(bevel_core::own_shortcuts::RESTORE_PROGRAM))) else {
        log("the watcher was not started: this program's folder is not known");
        return LAUNCH_NOT_STARTED;
    };
    let watch = Watch { bar_pid, bar_window: bar_hwnd, copy: copy.to_string() };
    let words: Vec<String> = arguments(&watch).split(' ').map(String::from).collect();
    if !matches!(parse(&words), Start::Watch(_)) {
        log("the watcher was not started: the launcher was given what the watch mode does not take");
        return LAUNCH_NOT_STARTED;
    }
    let line = format!("\"{}\" {}", program.display(), arguments(&watch));
    let Some((handle, pid)) = create(&program, &line) else {
        log_win32("the watcher was not started: starting restore-taskbar.exe --watch");
        return LAUNCH_NOT_STARTED;
    };
    // SAFETY: a handle we own.
    unsafe { CloseHandle(handle) };
    log(&format!("watcher started (restore-taskbar.exe, pid {pid})"));
    let name = wide(&signal_name(copy, bar_pid));
    // SAFETY: a null-terminated name; the handle opened is waited on and closed here.
    unsafe {
        let event = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if event.is_null() {
            return LAUNCH_NO_SIGNAL;
        }
        let got = WaitForSingleObject(event, SIGNAL_WAIT_MS) == WAIT_OBJECT_0;
        CloseHandle(event);
        if got { LAUNCH_WATCHING } else { LAUNCH_NO_SIGNAL }
    }
}

/// `--after <pid>`: a Restart starts the new bar first, and it must not overlap with the old one.
/// Waits (at most 10 s) until the old bar's process has ended or it has given up its place (the
/// bar's mutex is free: its windows are gone, it may still finish a file job), so the new bar starts
/// at once (the second safety review of 2026-11-18, B1: it waited for the process, 10 s, then met
/// the mutex and gave up for good).
pub fn wait_for_place(pid: u32) {
    let waited = wait_for_place_named(pid, crate::bar::PLACE_NAME, std::time::Duration::from_secs(10));
    if !waited.0 {
        log(&format!("--after: the old bar still holds its place after {} ms", waited.1.as_millis()));
    }
}

/// Waits at most `limit` until process `pid` has ended or no one holds the place `name` (a named
/// mutex). Returns whether that came, and how long it took.
fn wait_for_place_named(pid: u32, name: &str, limit: std::time::Duration) -> (bool, std::time::Duration) {
    let started = std::time::Instant::now();
    let name = wide(name);
    // SAFETY: a process handle and mutex handles we own, each closed after use.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        loop {
            let ended = process.is_null() || WaitForSingleObject(process, 0) == WAIT_OBJECT_0;
            let held = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
            let free = held.is_null();
            if !free {
                CloseHandle(held);
            }
            if ended || free || started.elapsed() >= limit {
                if !process.is_null() {
                    CloseHandle(process);
                }
                return (ended || free, started.elapsed());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing starts a watcher again (2026-12-08): the bar starts it once, in `run` before its
    /// window shows, and nowhere else; no look at a watcher's life, no count of replacements, no
    /// `--watchdog` mode; the launcher starts restore-taskbar.exe in its watch mode and nothing else.
    #[test]
    fn the_watcher_is_started_once_and_never_again() {
        let bar = include_str!("bar.rs");
        assert_eq!(bar.matches("watcher::start(").count(), 1, "one start, in run");
        let run = &bar[bar.find("pub fn run() -> u32").unwrap()..];
        let run = &run[..run.find("\n}\n").unwrap()];
        assert!(run.contains("watcher::start("), "the start is in run");
        let tick = &bar[bar.find("fn tick(").unwrap()..];
        let tick = &tick[..tick.find("\n}\n").unwrap()];
        assert!(!tick.contains("watchdog"), "no watchdog in the tick");
        let me = include_str!("watcher.rs");
        let code = &me[..me.find("#[cfg(test)]").unwrap()];
        for gone in ["fn keep(", "REPLACEMENTS", "Keeper", "LOOK_TICKS", "fn watch(", "--watchdog"] {
            assert!(!code.contains(gone), "{gone}");
        }
        assert!(code.contains("arguments(&watch)"));
        // The tick only looks whether a late watcher signalled; it starts nothing.
        assert!(tick.contains("watcher::look_late()") && !tick.contains("watcher::start"));
        let main = include_str!("main.rs");
        assert!(!main.contains("Some(\"--watchdog\")") && !main.contains("Some(\"--watchdog-launch\")"), "the old modes are gone");
        assert!(main.contains("Some(\"--watcher-launch\") => watcher::launch("));
        // A Restart starts its new bar itself (`--after`); no exit code asks anything of the watcher.
        assert!(!bar.contains("RESTART_EXIT_CODE") && !bar.contains("mark_restart"));
        assert!(bar.contains("watcher::spawn(&format!(\"--after {pid}\"))"));
    }

    /// Only a restore-taskbar.exe of this very build is started in the watch mode (the review of
    /// 2026-12-08, 4): its build stamp read from the file as data.
    #[test]
    fn only_this_builds_restore_taskbar_is_started() {
        let own = bevel_winkit::STAMP.as_bytes();
        let file = [b"MZ some bytes ".as_slice(), own, b" more".as_slice()].concat();
        assert!(same_build(&file));
        let other = bevel_core::package::stamp_text("0.1.13", "55a5122", "1");
        assert!(!same_build(&[b"MZ".as_slice(), other.as_bytes()].concat()), "another build");
        assert!(!same_build(b"MZ no stamp at all (built before 2026-11-17)"));
        // The words, PROVISIONAL, as the brief gave them.
        assert!(NOT_STARTED.starts_with("The helper that brings Windows' taskbar back if Bevel95 is closed unexpectedly could not be started (restore-taskbar.exe)."));
        assert!(NOT_STARTED.ends_with("Bevel95 runs without it; to return to Windows' taskbar, use Exit."));
        assert!(OTHER_VERSION.contains("is from another version") && OTHER_VERSION.contains("Run the installer again"));
        // The launcher's answers are never a process id's small numbers confused with success.
        const { assert!(LAUNCH_WATCHING != LAUNCH_NO_SIGNAL && LAUNCH_NO_SIGNAL != LAUNCH_NOT_STARTED) };
    }

    /// A Restart whose new bar could not be started keeps this bar (the review of 2026-12-08, 7).
    #[test]
    fn a_restart_that_cannot_start_its_bar_keeps_this_one() {
        let bar = include_str!("bar.rs");
        let f = &bar[bar.find("fn restart(bar: HWND)").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        let destroy = f.find("DestroyWindow(bar)").unwrap();
        let started = f.find("if let Some((handle, _)) = watcher::spawn(").unwrap();
        assert!(started < destroy && f[started..destroy].contains("{") && f.contains("this bar stays"));
    }

    /// A portable copy's Restart (`--after`) and launcher are flagged as portable; the installed
    /// copy's are not (the third safety review of 2026-11-18, A1: the started program guessed from a
    /// settings.txt that could be held for a moment). The flag is taken out again by `main` before
    /// the arguments are read.
    #[test]
    fn a_portable_copys_own_starts_are_flagged() {
        let exe = std::path::Path::new("D:\\Tools\\Bevel95\\bevel95.exe");
        let flagged = command_line(exe, "--after 42", true);
        assert_eq!(flagged, format!("\"D:\\Tools\\Bevel95\\bevel95.exe\" --after 42 {}", crate::log::PORTABLE_FLAG));
        assert_eq!(command_line(exe, "--after 42", false), "\"D:\\Tools\\Bevel95\\bevel95.exe\" --after 42");
        let mut args: Vec<String> = flagged.split(' ').skip(1).map(String::from).collect();
        assert!(crate::log::take_portable_flag(&mut args));
        assert_eq!(args, ["--after", "42"]);
    }

    /// `--after` waits for the place, not for the process: a process that still runs (this test's
    /// own) but whose place is free lets the new bar start at once. Before, it waited the full 10 s
    /// for the process, then met the mutex and exited.
    #[test]
    fn after_starts_once_the_place_is_free() {
        let name = format!("Local\\Bevel95.Test.Place.{}", std::process::id());
        let me = std::process::id();
        let wide_name = wide(&name);
        // SAFETY: a named mutex made and closed by this test.
        let held = unsafe { windows_sys::Win32::System::Threading::CreateMutexW(null(), 0, wide_name.as_ptr()) };
        assert!(!held.is_null());
        let (came, _) = wait_for_place_named(me, &name, std::time::Duration::from_millis(300));
        assert!(!came, "held, and the process runs: no start");
        let held = held as usize;
        let freeing = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            // SAFETY: the handle made above.
            unsafe { CloseHandle(held as HANDLE) };
        });
        let (came, took) = wait_for_place_named(me, &name, std::time::Duration::from_secs(10));
        freeing.join().unwrap();
        assert!(came, "the place came free");
        // On the clock only on request (BEVEL95_TIMED=1): a busy PC must not fail the default run
        // (brief 104); `came` already says the place came free before the limit ran out.
        if std::env::var_os("BEVEL95_TIMED").is_some() {
            assert!(took < std::time::Duration::from_secs(3), "at once, not after the limit: {took:?}");
        }
    }
}
