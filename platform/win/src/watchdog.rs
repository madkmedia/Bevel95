//! The watchdog: a second, windowless copy of bevel95.exe that waits for the bar's process
//! to end, then always gives back the bar's screen space and restores the Windows taskbar.
//! It covers what the bar cannot do for itself: being killed outright (Task Manager's "End
//! task") or crashing too hard to clean up. It also carries out restarts, so the old bar is
//! completely gone before the new one starts.
//!
//! It is started through a short-lived "launcher" copy, so it is not a child of the bar:
//! Task Manager groups child processes under their parent app, and "End task" on that group
//! would kill the watchdog along with the bar.

use std::ptr::null;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, STILL_ACTIVE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CreateProcessW, GetExitCodeProcess, OpenEventW, OpenMutexW, OpenProcess, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, STARTUPINFOW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

use crate::log::{log, log_win32};
use crate::util::wide;
use crate::{appbar, explorer};

/// The exit code with which the bar asks the watchdog to start a fresh bar ("Restart").
pub const RESTART_EXIT_CODE: u32 = 95;

/// The command line that starts `exe` with `args`; a portable copy's own starts are flagged
/// (`log::PORTABLE_FLAG`), so a Restart's new bar and the watchdog keep its data beside it.
fn command_line(exe: &std::path::Path, args: &str, portable: bool) -> String {
    let flag = if portable { format!(" {}", crate::log::PORTABLE_FLAG) } else { String::new() };
    format!("\"{}\" {args}{flag}", exe.display())
}

/// Starts this program again with `args`. Returns its process handle (to close) and id.
pub fn spawn(args: &str) -> Option<(HANDLE, u32)> {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            log(&format!("cannot find bevel95.exe: {e}"));
            return None;
        }
    };
    let mut command_line = wide(&command_line(&exe, args, crate::log::is_portable_run()));
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    // Breaking away from the starter's job (a terminal may run us in one) keeps the new
    // process alive when that job closes. Not every job allows it, so retry without.
    for flags in [CREATE_BREAKAWAY_FROM_JOB, 0] {
        // SAFETY: a mutable, null-terminated command line and valid in/out structs.
        let ok = unsafe {
            CreateProcessW(
                null(),
                command_line.as_mut_ptr(),
                null(),
                null(),
                0,
                flags,
                null(),
                null(),
                &startup,
                &mut info,
            )
        };
        if ok != 0 {
            // SAFETY: we do not need the thread handle.
            unsafe { CloseHandle(info.hThread) };
            return Some((info.hProcess, info.dwProcessId));
        }
    }
    log_win32(&format!("starting `bevel95 {args}`"));
    None
}

/// Called by the bar: starts the launcher, which starts the watchdog and reports its process
/// id as its exit code.
pub fn start(bar_pid: u32, bar_hwnd: HWND) -> Option<u32> {
    let (launcher, _) = spawn(&format!("--watchdog-launch {bar_pid} {}", bar_hwnd as usize))?;
    let mut code = 0;
    // SAFETY: a process handle we own, closed right after.
    unsafe {
        if WaitForSingleObject(launcher, 5000) == WAIT_OBJECT_0 {
            GetExitCodeProcess(launcher, &mut code);
        }
        CloseHandle(launcher);
    }
    if code == 0 || code == STILL_ACTIVE as u32 {
        log("the watchdog did not start");
        return None;
    }
    log(&format!("watchdog started (pid {code})"));
    watch(code);
    Some(code)
}

// ---- A dead watchdog is replaced (2026-12-06) ----
//
// Ended alone (Task Manager, an antivirus, a crash), the watchdog left no one to give Windows'
// taskbar back should the bar then be killed too. The bar now looks every few seconds and starts a
// new one, as it started the first; a bounded number of times per run, so a watchdog that cannot
// stay can never make the bar loop.

/// The watchdog this bar started: its process handle (a process id can be reused), and its id
/// for when Windows would not give a handle.
static WATCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static WATCHED_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Holds the process `pid` as the watchdog to look after (the one held before is let go).
fn watch(pid: u32) {
    use std::sync::atomic::Ordering;
    // SAFETY: a handle opened here and kept in `WATCHED`; the one it replaces is closed.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        let old = WATCHED.swap(handle as usize, Ordering::SeqCst);
        if old != 0 {
            CloseHandle(old as HANDLE);
        }
    }
    WATCHED_PID.store(pid, Ordering::SeqCst);
}

/// Whether the watchdog this bar holds still runs (none held: no).
fn watched_alive() -> bool {
    use std::sync::atomic::Ordering;
    let handle = WATCHED.load(Ordering::SeqCst);
    if handle != 0 {
        // SAFETY: a zero-timeout wait on the handle `watch` keeps.
        return unsafe { WaitForSingleObject(handle as HANDLE, 0) } == WAIT_TIMEOUT;
    }
    let pid = WATCHED_PID.load(Ordering::SeqCst);
    pid != 0 && is_running(pid)
}

/// How many times one bar starts a new watchdog.
pub const REPLACEMENTS: u32 = 3;
/// How often (in the bar's 100 ms ticks) it looks: every 5 seconds.
pub const LOOK_TICKS: u32 = 50;

/// What a look at the watchdog decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Care {
    /// It runs (or was given up for this run already): nothing.
    Nothing,
    /// It is gone: start a new one.
    Replace,
    /// Gone again after `REPLACEMENTS` new ones: no more, said once.
    GiveUp,
}

/// The bar's count of new watchdogs this run.
#[derive(Debug, Default)]
struct Keeper {
    replaced: u32,
    gave_up: bool,
}

impl Keeper {
    fn look(&mut self, alive: bool) -> Care {
        if alive || self.gave_up {
            Care::Nothing
        } else if self.replaced < REPLACEMENTS {
            self.replaced += 1;
            Care::Replace
        } else {
            self.gave_up = true;
            Care::GiveUp
        }
    }
}

static KEEPER: std::sync::Mutex<Keeper> = std::sync::Mutex::new(Keeper { replaced: 0, gave_up: false });

/// A new watchdog is being started on a thread of its own (`keep`): no look meanwhile.
static REPLACING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The id of a new watchdog that thread started, until the bar's next look takes it (0: none).
static REPLACED_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// From the bar's tick (every `LOOK_TICKS`): when its watchdog is gone, a new one is started, as
/// the first was (`start`), with a line in the log. The start waits for the launcher (up to 5 s
/// under a scanner that holds new processes, the very cause of a dead watchdog), so it runs on a
/// short-lived thread of its own, never on the bar's (the review of 2026-12-06, S8); its new
/// watchdog's id is given at the next look. The id of a new watchdog, when one was started.
pub fn keep(bar_pid: u32, bar_hwnd: HWND) -> Option<u32> {
    use std::sync::atomic::Ordering;
    let started = REPLACED_PID.swap(0, Ordering::SeqCst);
    if started != 0 {
        return Some(started);
    }
    if REPLACING.load(Ordering::SeqCst) {
        return None;
    }
    let care = KEEPER.lock().map(|mut k| k.look(watched_alive())).unwrap_or(Care::Nothing);
    match care {
        Care::Nothing => None,
        Care::Replace => {
            log("the watchdog is gone (its process ended while the bar runs): starting a new one");
            REPLACING.store(true, Ordering::SeqCst);
            let window = bar_hwnd as usize;
            let spawned = std::thread::Builder::new().name("new watchdog".into()).spawn(move || {
                if let Some(pid) = start(bar_pid, window as HWND) {
                    REPLACED_PID.store(pid, Ordering::SeqCst);
                }
                REPLACING.store(false, Ordering::SeqCst);
            });
            if let Err(e) = spawned {
                REPLACING.store(false, Ordering::SeqCst);
                log(&format!("the new watchdog could not be started: no thread for it ({e})"));
            }
            None
        }
        Care::GiveUp => {
            log(&format!(
                "the watchdog is gone again after {REPLACEMENTS} new ones this run: no more are started (the desktop shortcut \
                 \"Exit Bevel95 - Return to Windows ...\" still gives Windows' taskbar back)"
            ));
            None
        }
    }
}

/// `--watchdog-launch <bar pid> <bar window>`: start the watchdog, then exit with its id.
pub fn launch(bar_pid: u32, bar_hwnd: usize) -> u32 {
    match spawn(&format!("--watchdog {bar_pid} {bar_hwnd}")) {
        Some((handle, pid)) => {
            // SAFETY: a handle we own.
            unsafe { CloseHandle(handle) };
            pid
        }
        None => 0,
    }
}

/// What the watchdog saw when its wait ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// The bar's process ended, with this exit code.
    Ended(u32),
    /// The bar's window is gone but its process still runs: the bar ended the ordinary way and
    /// gave up its place (`bar::give_up_place`, before its window went), and the process only
    /// finishes a file job now. `restart`: the bar's restart mark was up.
    GaveUp { restart: bool },
}

impl Seen {
    /// Whether a new bar is to be started now.
    fn restart(self) -> bool {
        matches!(self, Seen::Ended(RESTART_EXIT_CODE) | Seen::GaveUp { restart: true })
    }
}

/// One look of the watchdog's wait: the process ended (its exit code), else whether the bar's
/// window is still there and whether its restart mark is up. `None`: go on waiting.
fn look(ended: Option<u32>, window_alive: bool, restart_marked: impl FnOnce() -> bool) -> Option<Seen> {
    match ended {
        Some(code) => Some(Seen::Ended(code)),
        None if !window_alive => Some(Seen::GaveUp { restart: restart_marked() }),
        None => None,
    }
}

/// Whether the bar process `pid` has put up its restart mark.
fn restart_marked(pid: u32) -> bool {
    let name = wide(&crate::bar::restart_mark_name(pid));
    // SAFETY: a null-terminated name; a handle opened is closed at once.
    unsafe {
        let mark = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if mark.is_null() {
            return false;
        }
        CloseHandle(mark);
        true
    }
}

/// `--watchdog <bar pid> <bar window>`: wait for the bar's process to end, or for its window to
/// go while the process finishes a file job (the second safety review of 2026-11-18, B1: the
/// watchdog waited for the process, so a Restart's new bar came only when the job was done, and
/// with a window of Windows' left open never), then clean up.
pub fn run(bar_pid: u32, bar_hwnd: usize) -> u32 {
    let mut seen = Seen::Ended(0);
    // SAFETY: an ordinary wait on a process handle we own, closed after use; IsWindow takes any
    // handle.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, bar_pid);
        if process.is_null() {
            log_win32("watchdog: OpenProcess(bar)");
        } else {
            seen = loop {
                let ended = (WaitForSingleObject(process, 100) == WAIT_OBJECT_0).then(|| {
                    let mut code = 0;
                    GetExitCodeProcess(process, &mut code);
                    code
                });
                if let Some(seen) = look(ended, IsWindow(bar_hwnd as HWND) != 0, || restart_marked(bar_pid)) {
                    break seen;
                }
            };
            CloseHandle(process);
        }
    }
    appbar::remove(bar_hwnd as HWND);
    let restored = explorer::restore();
    // What the last restore did, for the check below.
    let mut last = restored;
    // Explorer down when the bar ended (it crashed or restarts): the watchdog keeps looking for
    // Windows' taskbar, and restores once it is back (the audit of 2026-12-02, finding 10: one
    // try only, and Explorer came back auto-hidden). Not for a Restart: its new bar takes the
    // record over as it is.
    if matches!(restored, explorer::Restored::Kept { why: explorer::Kept::NoTaskbar | explorer::Kept::NotTaken, .. }) && !seen.restart() {
        let place = wide(crate::bar::PLACE_NAME);
        let outcome = wait_for_explorer(
            EXPLORER_WAIT,
            // SAFETY: a null-terminated name; a handle opened is closed at once.
            || unsafe {
                let held = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, place.as_ptr());
                let taken = !held.is_null();
                if taken {
                    CloseHandle(held);
                }
                taken
            },
            || !explorer::main_tray().is_null(),
            || {
                last = explorer::restore();
                last
            },
            || std::thread::sleep(EXPLORER_LOOK),
        );
        log(&format!("watchdog: Windows' taskbar was not there when the bar ended; {outcome}"));
    }
    // A bar killed while switched to Windows' taskbar leaves its notification icon there:
    // Windows' taskbar takes it away when the pointer passes over it, and refuses to be asked
    // sooner (a delete naming the dead window fails: tried 2026-11-17,
    // private/probes/tray-icon/dead-icon.ps1). A bar the watchdog restarts shows its own bar and
    // adds no icon, so there is never a second one.
    // Programs send their notification icons to Windows' taskbar again (it has them already
    // unless the bar ended in the middle of passing one on).
    crate::tray::broadcast_taskbar_created();
    // What is true now, looked at (a second at most), never "restored" by default (the person's
    // report of 2026-12-06: that line was written whatever had happened).
    let taskbar = bevel_core::taskbar_report::words(explorer::look_now(last));
    log(&line_for(seen, bevel_winkit::jobs::is_finishing(bar_pid), &taskbar));
    if seen.restart()
        && let Some((handle, pid)) = spawn("")
    {
        // SAFETY: a handle we own.
        unsafe { CloseHandle(handle) };
        log(&format!("watchdog: started a new bar (pid {pid})"));
    }
    0
}

/// The watchdog's last line: how the bar ended, what is true of its process (`finishing`: it holds
/// the mark of a running copy or move of files), and what was seen of Windows' taskbar.
fn line_for(seen: Seen, finishing: bool, taskbar: &str) -> String {
    match seen {
        Seen::Ended(code) => format!("watchdog: the bar ended (exit code {code}); Windows' taskbar: {taskbar}"),
        Seen::GaveUp { restart } => format!(
            "watchdog: the bar's window is gone and its place is free ({}); {}; Windows' taskbar: {taskbar}",
            if restart { "a Restart" } else { "not a Restart" },
            bevel_core::taskbar_report::process_words(finishing)
        ),
    }
}

/// How long the watchdog keeps looking for Windows' taskbar after the bar ended without it: two
/// minutes (Explorer restarts in a few seconds; a longer absence is a broken Explorer, and the
/// record stays for the next start or `--restore`).
const EXPLORER_WAIT: std::time::Duration = std::time::Duration::from_secs(120);
/// How often it looks.
const EXPLORER_LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// The watchdog's wait for Windows' taskbar to come back (`run`): every look, it stops when a bar
/// holds its place again (a new bar takes the record over), else restores once the taskbar is
/// there; it stops after `limit` (counted in looks of `EXPLORER_LOOK`) with the record left.
/// `restore` is tried again on the next look while it keeps the record. What came of it, in words.
fn wait_for_explorer(
    limit: std::time::Duration,
    mut bar_running: impl FnMut() -> bool,
    mut taskbar_there: impl FnMut() -> bool,
    mut restore: impl FnMut() -> explorer::Restored,
    mut pause: impl FnMut(),
) -> String {
    let looks = (limit.as_millis() / EXPLORER_LOOK.as_millis()).max(1);
    for look in 0..looks {
        if bar_running() {
            return "a new bar runs and takes its record over".into();
        }
        if taskbar_there() {
            match restore() {
                // A half-started Explorer has its window before it takes the setting: looked at
                // again until it takes or the time is up (the review of 2026-12-03, A1).
                explorer::Restored::Kept { why: explorer::Kept::NoTaskbar | explorer::Kept::NotTaken, .. } => {}
                explorer::Restored::Kept { why, .. } => {
                    return format!("it came back after about {} ms, but its setting was not put back ({why:?}); the record stays", look as u64 * EXPLORER_LOOK.as_millis() as u64);
                }
                _ => return format!("it came back after about {} ms and was restored", look as u64 * EXPLORER_LOOK.as_millis() as u64),
            }
        }
        pause();
    }
    format!("it did not come back within {} s; the record stays for the next start or --restore", limit.as_secs())
}

/// True if process `pid` is still running.
pub fn is_running(pid: u32) -> bool {
    // SAFETY: a zero-timeout wait on a handle we own, closed after use.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            return false;
        }
        let running = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
        CloseHandle(process);
        running
    }
}

/// `--after <pid>`: a Restart without a watchdog starts the new bar first, and it must not
/// overlap with the old one. Waits (at most 10 s) until the old bar's process has ended or it
/// has given up its place (the bar's mutex is free: its windows are gone, it may still finish a
/// file job), so the new bar starts at once (the second safety review of 2026-11-18, B1: it
/// waited for the process, 10 s, then met the mutex and gave up for good).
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

    /// Explorer down when the bar ended, then back after a few looks: the watchdog restores once it
    /// is there (the audit of 2026-12-02, finding 10: one try only); a new bar that starts
    /// meanwhile takes the record over; an Explorer that never comes back leaves the record after
    /// the limit.
    #[test]
    fn the_watchdog_waits_for_explorer_to_come_back() {
        use std::cell::Cell;
        let looks = Cell::new(0);
        let restores = Cell::new(0);
        let said = wait_for_explorer(
            std::time::Duration::from_secs(120),
            || false,
            || looks.get() >= 3,
            || {
                restores.set(restores.get() + 1);
                explorer::Restored::PutBack
            },
            || looks.set(looks.get() + 1),
        );
        assert_eq!(restores.get(), 1, "restored once, when it was back");
        assert!(said.contains("came back after about 1500 ms and was restored"), "{said}");
        let said = wait_for_explorer(std::time::Duration::from_secs(120), || true, || true, || panic!("not restored"), || {});
        assert!(said.contains("a new bar runs"), "{said}");
        let pauses = Cell::new(0);
        let said = wait_for_explorer(std::time::Duration::from_secs(120), || false, || false, || panic!("never there"), || {
            pauses.set(pauses.get() + 1)
        });
        assert_eq!(pauses.get(), 240, "two minutes of looks every half second");
        assert!(said.contains("did not come back within 120 s"), "{said}");
        // A half-started Explorer: there, but the first restores read back "not taken"; looked at
        // again until it takes (the review of 2026-12-03, A1).
        let tries = Cell::new(0);
        let said = wait_for_explorer(
            std::time::Duration::from_secs(120),
            || false,
            || true,
            || {
                tries.set(tries.get() + 1);
                if tries.get() < 4 { explorer::Restored::Kept { why: explorer::Kept::NotTaken, autohide: false } } else { explorer::Restored::PutBack }
            },
            || {},
        );
        assert_eq!(tries.get(), 4);
        assert!(said.contains("came back after about 1500 ms and was restored"), "{said}");
        // Never taking: the record stays after the two minutes.
        let said = wait_for_explorer(
            std::time::Duration::from_secs(120),
            || false,
            || true,
            || explorer::Restored::Kept { why: explorer::Kept::NotTaken, autohide: false },
            || {},
        );
        assert!(said.contains("did not come back within 120 s"), "{said}");
    }

    /// A dead watchdog is replaced (2026-12-06), once per death, and at most `REPLACEMENTS` times a
    /// run: a watchdog that keeps dying cannot make the bar loop; the end is said once.
    #[test]
    fn a_dead_watchdog_is_replaced_but_never_in_a_loop() {
        // S8: the start of a new one runs on a thread of its own; while it runs the bar's look does
        // nothing (no second start, no wait), and the next look hands over the new watchdog's id.
        use std::sync::atomic::Ordering;
        REPLACED_PID.store(4242, Ordering::SeqCst);
        assert_eq!(keep(0, std::ptr::null_mut()), Some(4242), "the new watchdog is handed over");
        REPLACING.store(true, Ordering::SeqCst);
        assert_eq!(keep(0, std::ptr::null_mut()), None, "while it is being started: nothing");
        REPLACING.store(false, Ordering::SeqCst);
        let source = include_str!("watchdog.rs");
        let keep_body = source.split("pub fn keep(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(keep_body.contains("std::thread::Builder::new()") && keep_body.contains("start(bar_pid, window as HWND)"));
        let mut k = Keeper::default();
        assert_eq!(k.look(true), Care::Nothing, "it runs");
        assert_eq!(k.look(false), Care::Replace, "gone: a new one");
        assert_eq!(k.look(true), Care::Nothing, "the new one runs: nothing more");
        assert_eq!(k.look(true), Care::Nothing);
        // One that keeps dying: two more, then given up, said once, and nothing after.
        assert_eq!(k.look(false), Care::Replace);
        assert_eq!(k.look(false), Care::Replace);
        assert_eq!(k.look(false), Care::GiveUp);
        for _ in 0..100 {
            assert_eq!(k.look(false), Care::Nothing);
        }
        assert_eq!(k.replaced, REPLACEMENTS);
        // The look itself, by the process's handle: a process that runs (this test's), then one
        // that ended (a quiet cmd.exe of the test's own).
        watch(std::process::id());
        assert!(watched_alive());
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
        let mut child = bevel_winkit::quiet::command(system.join("System32\\cmd.exe")).args(["/c", "exit", "0"]).spawn().unwrap();
        watch(child.id());
        child.wait().unwrap();
        assert!(!watched_alive(), "ended: gone");
        // Nothing held at all counts as gone (the first watchdog never started).
        watch(0);
        WATCHED_PID.store(0, std::sync::atomic::Ordering::SeqCst);
        assert!(!watched_alive());
    }

    /// The watchdog's last line says what is true (the person's report of 2026-12-06: "its process
    /// still finishes a file job ... Windows taskbar restored" was written on an ordinary exit
    /// whose process took more than one look to end, whatever had happened to the taskbar).
    #[test]
    fn the_watchdogs_line_tells_the_truth() {
        let seen = bevel_core::taskbar_report::words(bevel_core::taskbar_report::Outcome::NothingToRestore);
        let line = line_for(Seen::GaveUp { restart: false }, false, &seen);
        assert!(line.contains("not a Restart); its process had not ended yet; Windows' taskbar: nothing to restore"), "{line}");
        assert!(!line.contains("file job") && !line.contains("restored;"), "{line}");
        let line = line_for(Seen::GaveUp { restart: true }, true, "x");
        assert!(line.contains("(a Restart); its process is finishing a copy or move of files"), "{line}");
        assert_eq!(line_for(Seen::Ended(0), false, "y"), "watchdog: the bar ended (exit code 0); Windows' taskbar: y");
    }

    /// The watchdog's look: a process that ended is "ended" with its code; a window gone while
    /// the process runs is a bar that gave up its place, and a Restart's new bar starts at once.
    /// Before, only the process's end counted.
    #[test]
    fn a_bar_that_gave_up_its_place_is_restarted_at_once() {
        assert_eq!(look(None, true, || unreachable!()), None, "the bar runs");
        assert_eq!(look(Some(0), true, || unreachable!()), Some(Seen::Ended(0)));
        assert!(look(Some(RESTART_EXIT_CODE), false, || false).unwrap().restart());
        let finishing = look(None, false, || true).unwrap();
        assert_eq!(finishing, Seen::GaveUp { restart: true });
        assert!(finishing.restart(), "a Restart while a file job is finished: the new bar now");
        assert!(!look(None, false, || false).unwrap().restart(), "Exit while a file job is finished");
    }

    /// A portable copy's Restart (`--after`), its watchdog and the watchdog's new bar are flagged
    /// as portable; the installed copy's are not (the third safety review of 2026-11-18, A1: the
    /// started program guessed from a settings.txt that could be held for a moment). The flag is
    /// taken out again by `main` before the arguments are read.
    #[test]
    fn a_portable_copys_own_starts_are_flagged() {
        let exe = std::path::Path::new("D:\\Tools\\Bevel95\\bevel95.exe");
        let flagged = command_line(exe, "--after 42", true);
        assert_eq!(flagged, format!("\"D:\\Tools\\Bevel95\\bevel95.exe\" --after 42 {}", crate::log::PORTABLE_FLAG));
        assert_eq!(command_line(exe, "--after 42", false), "\"D:\\Tools\\Bevel95\\bevel95.exe\" --after 42");
        let mut args: Vec<String> = flagged.split(' ').skip(1).map(String::from).collect();
        assert!(crate::log::take_portable_flag(&mut args));
        assert_eq!(args, ["--after", "42"]);
        // The watchdog's new bar: no argument but the flag.
        let mut args: Vec<String> = command_line(exe, "", true).split(' ').skip(1).filter(|s| !s.is_empty()).map(String::from).collect();
        assert!(crate::log::take_portable_flag(&mut args) && args.is_empty());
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
