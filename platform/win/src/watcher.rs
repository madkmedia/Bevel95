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

/// Called once by the bar at its start: the launcher starts the watcher and reports its process id
/// as its exit code (0: it did not start; the launcher said why in the log). The watcher's id.
pub fn start(bar_pid: u32, bar_hwnd: HWND) -> Option<u32> {
    let (launcher, _) = spawn(&format!("--watcher-launch {bar_pid} {}", bar_hwnd as usize))?;
    let mut code = 0;
    // SAFETY: a process handle we own, closed right after.
    unsafe {
        if WaitForSingleObject(launcher, 5000) == WAIT_OBJECT_0 {
            GetExitCodeProcess(launcher, &mut code);
        }
        CloseHandle(launcher);
    }
    if code == 0 || code == STILL_ACTIVE as u32 {
        log("the watcher did not start: the bar runs on without it (the exit shortcut still gives Windows' taskbar back)");
        return None;
    }
    log(&format!("watcher started (restore-taskbar.exe, pid {code})"));
    Some(code)
}

/// `--watcher-launch <bar pid> <bar window>`: starts `restore-taskbar.exe --watch <bar pid> <bar
/// window>` beside this program and exits with its process id (0 when it could not: missing, or
/// Windows refused it, said in the log with Windows' error number).
pub fn launch(bar_pid: u32, bar_hwnd: usize) -> u32 {
    let Some(program) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join(bevel_core::own_shortcuts::RESTORE_PROGRAM))) else {
        log("the watcher was not started: this program's folder is not known");
        return 0;
    };
    if !program.is_file() {
        log("the watcher was not started: restore-taskbar.exe is not beside bevel95.exe");
        return 0;
    }
    let watch = bevel_core::taskbar_watch::Watch { bar_pid, bar_window: bar_hwnd };
    let line = format!("\"{}\" {}", program.display(), bevel_core::taskbar_watch::arguments(watch));
    match create(&program, &line) {
        Some((handle, pid)) => {
            // SAFETY: a handle we own.
            unsafe { CloseHandle(handle) };
            pid
        }
        None => {
            log_win32("the watcher was not started: starting restore-taskbar.exe --watch");
            0
        }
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
        assert!(!tick.contains("watcher::") && !tick.contains("watchdog"), "the tick looks at no watcher");
        let me = include_str!("watcher.rs");
        let code = &me[..me.find("#[cfg(test)]").unwrap()];
        for gone in ["fn keep(", "REPLACEMENTS", "Keeper", "LOOK_TICKS", "fn watch(", "--watchdog"] {
            assert!(!code.contains(gone), "{gone}");
        }
        assert!(code.contains("bevel_core::taskbar_watch::arguments(watch)"));
        let main = include_str!("main.rs");
        assert!(!main.contains("Some(\"--watchdog\")") && !main.contains("Some(\"--watchdog-launch\")"), "the old modes are gone");
        assert!(main.contains("Some(\"--watcher-launch\") => watcher::launch("));
        // A Restart starts its new bar itself (`--after`); no exit code asks anything of the watcher.
        assert!(!bar.contains("RESTART_EXIT_CODE") && !bar.contains("mark_restart"));
        assert!(bar.contains("watcher::spawn(&format!(\"--after {pid}\"))"));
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
