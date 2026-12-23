//! Explorer ended or is starting again: Bevel95 gets out of its way until the new one has settled
//! (GitHub issue 99). The decisions are `bevel_core::explorer_watch`'s; here the facts are read (which
//! process owns Windows' taskbar window, whether its desktop is there, whether it answers) and the
//! answer is kept where the rest of the bar asks for it:
//!
//! - `away`: Bevel95 is out of the way. `explorer::hide`, the appbar calls and the stand-in's start do
//!   nothing meanwhile, whoever calls them, and the classic desktop is not shown.
//! - `serves`: whether a taskbar window belongs to the Explorer whose place was taken. Nothing is
//!   passed on to any other: a new Explorer's half-made taskbar gets no message meant for the old one.
//!
//! Giving Windows' taskbar back (`explorer::restore`, the bar's end, `--restore`, the watcher, the panic
//! hook) asks none of this and is never held up by it.
//!
//! Only looks: nothing is sent to Explorer here but the one harmless question whether it answers
//! (`explorer::answers`), and that only once it has settled.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;
#[cfg(not(test))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use bevel_core::explorer_watch::{Act, Watch};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEONLYONCE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId, PostMessageW};

use crate::explorer;
use crate::log::{log, log_win32};
use crate::util::Private;
use crate::window_list;

/// Posted to the bar when the Explorer whose place was taken ended (a wait on its process): the bar
/// looks at once, also while its tick rests. It carries nothing and only makes the bar look.
pub static WM_EXPLORER_GONE: Private = Private::new("Bevel95.Bar.ExplorerGone");

#[cfg(not(test))]
static AWAY: AtomicBool = AtomicBool::new(false);
/// The process whose taskbar's place was taken (0: none known).
static SERVED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// The bar's watch (None: Windows' taskbar is in charge, or the bar is not up).
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
    /// The taskbar window whose place was taken.
    static TAKEN: Cell<usize> = const { Cell::new(0) };
    /// The wait on its process.
    static WAIT: RefCell<Option<ProcessWait>> = const { RefCell::new(None) };
    /// Counts `begin` and `end`: a `look` that one of them overtook is void.
    static ROUND: Cell<u64> = const { Cell::new(0) };
}

/// Whether the process whose place was taken still runs (false when it is not known).
fn served_lives() -> bool {
    use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    // SAFETY: our own handle, asked without waiting.
    WAIT.with(|w| w.borrow().as_ref().is_some_and(|w| unsafe { WaitForSingleObject(w.process, 0) } == WAIT_TIMEOUT))
}

// In the tests each thread has its own answer: they run beside each other in one process.
#[cfg(test)]
thread_local! {
    static AWAY_HERE: Cell<bool> = const { Cell::new(false) };
}

#[cfg(test)]
pub fn set_away(away: bool) {
    AWAY_HERE.with(|a| a.set(away));
}
#[cfg(not(test))]
fn set_away(away: bool) {
    AWAY.store(away, Ordering::SeqCst);
}

/// Whether Bevel95 is out of the way of a gone, starting or repeatedly ending Explorer (any thread).
pub fn away() -> bool {
    #[cfg(test)]
    return AWAY_HERE.with(Cell::get);
    #[cfg(not(test))]
    AWAY.load(Ordering::SeqCst)
}

/// Whether `tray` belongs to the Explorer whose place was taken (any thread; true while none is known).
pub fn serves(tray: HWND) -> bool {
    let served = SERVED.load(Ordering::SeqCst);
    served_by(served, process_of(tray))
}

fn served_by(served: u32, process: u32) -> bool {
    served == 0 || process == served
}

/// The process of window `w` (0: the window is gone).
fn process_of(w: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: a plain query; a gone window gives 0.
    unsafe { GetWindowThreadProcessId(w, &mut pid) };
    pid
}

/// Milliseconds of this program's own clock.
fn now() -> u64 {
    static STARTED: OnceLock<Instant> = OnceLock::new();
    STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The process owning Windows' taskbar window now (0: there is none), and that window. The window
/// whose place was taken is asked first: the search by class can miss it in the moment it changes
/// places with the stand-in, which is no loss.
fn taskbar_now(taken: HWND) -> (u32, HWND) {
    if !taken.is_null() {
        let process = process_of(taken);
        if process != 0 && process == SERVED.load(Ordering::SeqCst) && window_list::class_name(taken) == crate::tray::TRAY_CLASS {
            return (process, taken);
        }
    }
    let tray = explorer::main_tray();
    (process_of(tray), tray)
}

/// Whether the desktop window of `process` is up (Windows' shell window).
fn desktop_of(process: u32) -> bool {
    // SAFETY: a plain query.
    let shell = unsafe { GetShellWindow() };
    !shell.is_null() && process_of(shell) == process
}

/// The bar comes up in the taskbar's place (its start, the way back from Windows' taskbar): taken at
/// once when there is a taskbar, else waited for (`away`).
pub fn begin(bar: HWND) {
    ROUND.with(|r| r.set(r.get() + 1));
    let (process, tray) = taskbar_now(null_mut());
    let watch = Watch::begin(now(), process);
    if !watch.in_place() {
        log("explorer: Windows' taskbar is not there; Bevel95 waits for it with its notification area and desktop");
    }
    take_up(&watch, bar, tray);
    WATCH.with(|w| *w.borrow_mut() = Some(watch));
}

/// Windows' taskbar is in charge again, or the bar ends: nothing is watched and nothing held back.
pub fn end() {
    ROUND.with(|r| r.set(r.get() + 1));
    WATCH.with(|w| *w.borrow_mut() = None);
    WAIT.with(|w| *w.borrow_mut() = None);
    TAKEN.with(|t| t.set(0));
    SERVED.store(0, Ordering::SeqCst);
    set_away(false);
}

/// What the watch says, where the rest of the bar asks for it.
fn take_up(watch: &Watch, bar: HWND, tray: HWND) {
    let process = watch.process();
    // Out of the way before anything else is forgotten: the icon messages' thread asks both.
    if !watch.in_place() {
        set_away(true);
    }
    SERVED.store(process, Ordering::SeqCst);
    TAKEN.with(|t| t.set(if process == 0 { 0 } else { tray as usize }));
    WAIT.with(|w| *w.borrow_mut() = if process == 0 { None } else { ProcessWait::on(process, bar, WM_EXPLORER_GONE.id()) });
    set_away(!watch.in_place());
}

/// One look (the bar's tick, the end of Explorer's process, "TaskbarCreated"); the caller carries the
/// answer out. `away` and `serves` hold the new answer already.
pub fn look(bar: HWND) -> Act {
    // Taken out while it looks: the question whether Explorer answers lets messages sent to the bar
    // in, and one of them may come here again (it then finds nothing to do).
    let Some(mut watch) = WATCH.with(|w| w.borrow_mut().take()) else { return Act::Nothing };
    let (process, tray) = taskbar_now(TAKEN.with(Cell::get) as HWND);
    let round = ROUND.with(Cell::get);
    if watch.only_remaking(now(), process, served_lives) {
        WATCH.with(|w| *w.borrow_mut() = Some(watch));
        return Act::Nothing;
    }
    let step = watch.look(now(), process, || desktop_of(process), || explorer::answers(tray));
    // The bar ended or switched to Windows' taskbar while Explorer was asked (`end`): this look is
    // void, and nothing is taken after the taskbar was given back.
    if ROUND.with(Cell::get) != round {
        return Act::Nothing;
    }
    if let Some(line) = &step.line {
        log(line);
    }
    if step.act != Act::Nothing {
        take_up(&watch, bar, tray);
    } else if process != 0 && process == watch.process() {
        // (The same Explorer may make its taskbar window anew.)
        TAKEN.with(|t| t.set(tray as usize));
    }
    WATCH.with(|w| *w.borrow_mut() = Some(watch));
    step.act
}

/// "TaskbarCreated" heard, after a `look`: true when the place is only to be taken up afresh.
pub fn created() -> bool {
    WATCH.with(|w| w.borrow_mut().as_mut().is_some_and(|w| w.created(now())))
}

/// A wait on a process: one message to a window when it ends. Taken back when dropped.
struct ProcessWait {
    wait: HANDLE,
    process: HANDLE,
}

impl ProcessWait {
    fn on(process: u32, window: HWND, message: u32) -> Option<ProcessWait> {
        debug_assert_eq!(message, WM_EXPLORER_GONE.id(), "`ended` posts this one");
        // SAFETY: the handle is checked and closed in Drop; the callback is given only the window's
        // number, which stays valid as a number whatever happens to the window.
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, process);
            if handle.is_null() {
                log_win32("OpenProcess(Explorer; its end is then seen on the next tick)");
                return None;
            }
            let mut wait: HANDLE = null_mut();
            if RegisterWaitForSingleObject(&mut wait, handle, Some(ended), window, INFINITE, WT_EXECUTEONLYONCE) == 0 {
                log_win32("RegisterWaitForSingleObject(Explorer; its end is then seen on the next tick)");
                CloseHandle(handle);
                return None;
            }
            Some(ProcessWait { wait, process: handle })
        }
    }
}

impl Drop for ProcessWait {
    fn drop(&mut self) {
        // SAFETY: our own wait and handle, each given back once. INVALID_HANDLE_VALUE: a callback
        // running now is waited for (it only posts), so the handle is closed after it.
        unsafe {
            UnregisterWaitEx(self.wait, windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE);
            CloseHandle(self.process);
        }
    }
}

/// The process ended (one of Windows' own waiting threads).
unsafe extern "system" fn ended(window: *mut c_void, _timed_out: bool) {
    // SAFETY: a posted message; a window that went meanwhile makes it fail.
    unsafe { PostMessageW(window as HWND, WM_EXPLORER_GONE.id(), 0, 0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::wide;
    use std::ptr::null;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, WS_POPUP};

    fn window() -> HWND {
        let class = wide("STATIC");
        // SAFETY: a window of a system class, never shown.
        unsafe { CreateWindowExW(0, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), null_mut(), null()) }
    }

    /// Nothing is passed on to a taskbar of another process than the one whose place was taken, nor
    /// to a window that is gone.
    #[test]
    fn only_the_explorer_whose_place_was_taken_is_served() {
        let w = window();
        // SAFETY: a plain query.
        let me = unsafe { GetCurrentProcessId() };
        assert_eq!(process_of(w), me);
        assert!(served_by(me, process_of(w)));
        assert!(!served_by(me + 4, process_of(w)), "a new Explorer's window");
        // SAFETY: the test's own window.
        unsafe { DestroyWindow(w) };
        assert_eq!(process_of(w), 0);
        assert!(!served_by(me, process_of(w)), "a dead Explorer's window");
        assert!(served_by(0, me), "none known yet");
    }

    /// The end of the process whose place was taken reaches the window at once (a process of the
    /// test's own stands for Explorer), and a wait taken back says nothing.
    #[test]
    fn the_end_of_the_process_is_told_at_once() {
        let w = window();
        let heard = || {
            let mut msg = MSG::default();
            // SAFETY: a valid out-pointer; the test's own window.
            unsafe { PeekMessageW(&mut msg, w, WM_EXPLORER_GONE.id(), WM_EXPLORER_GONE.id(), PM_REMOVE) != 0 }
        };
        let start = || bevel_winkit::quiet::command("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().expect("started");
        let mut child = start();
        let wait = ProcessWait::on(child.id(), w, WM_EXPLORER_GONE.id()).expect("a wait");
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!heard(), "it lives");
        child.kill().unwrap();
        child.wait().unwrap();
        let began = Instant::now();
        let mut told = false;
        while !told && began.elapsed().as_secs() < 5 {
            told = heard();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(told);
        drop(wait);
        // Taken back before the end: nothing comes.
        let mut child = start();
        drop(ProcessWait::on(child.id(), w, WM_EXPLORER_GONE.id()).expect("a wait"));
        child.kill().unwrap();
        child.wait().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!heard());
        // SAFETY: the test's own window.
        unsafe { DestroyWindow(w) };
    }

    /// The review's finding A: the bar ending while a look asks Explorer something. The place is taken
    /// only by a bar still in charge, asked after the look and after every call that waits (read in
    /// the source), and a look that `end` overtook is void.
    #[test]
    fn nothing_is_taken_after_the_taskbar_was_given_back() {
        let take = body(include_str!("bar.rs"), "take_settled_place");
        for call in ["hide_windows_taskbar();", "appbar::register(", "reposition_anew(bar);", "tray::start("] {
            let before = &take[..take.find(call).unwrap_or_else(|| panic!("{call}"))];
            let asked = before.rfind("if !in_charge_now()").expect("asked before it");
            for waits in ["hide_windows_taskbar();", "appbar::register(", "reposition_anew(bar);"] {
                assert!(before.rfind(waits).is_none_or(|at| at < asked), "{waits} waits, then {call} unasked");
            }
        }
        let round = ROUND.with(Cell::get);
        end();
        assert_ne!(ROUND.with(Cell::get), round);
        assert!(WATCH.with(|w| w.borrow().is_none()));
    }

    /// The body of `fn name` in a source (to its first line that is a lone `}`).
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let rest = &source[source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is there"))..];
        &rest[..rest.find("\n}\n").expect("its end")]
    }

    /// While Bevel95 is out of the way nothing reaches a starting Explorer, whoever asks: the gates
    /// are at the places every caller goes through. And no way of giving Windows' taskbar back asks
    /// them (read in the source: the real calls need Windows' taskbar).
    #[test]
    fn the_gates_hold_what_reaches_explorer_and_never_a_way_back() {
        let (bar, tray, explorer) = (include_str!("bar.rs"), include_str!("tray.rs"), include_str!("explorer.rs"));
        assert!(body(explorer, "hide").contains("explorer_away::away()"));
        assert!(body(tray, "start").contains("explorer_away::away()"));
        assert!(body(tray, "forward").contains("explorer_away::serves(windows)"));
        assert!(body(tray, "send_copydata").contains("explorer_away::serves(windows)"));
        assert!(body(tray, "explorer_band").contains("explorer_away::serves(explorer)"));
        for name in ["sync_desktop", "classic_desktop_shows"] {
            assert!(body(bar, name).contains("explorer_away::away()"), "{name}");
        }
        for name in ["restore", "restore_with", "restore_unless_a_bar_runs", "restore_before_remove", "show_trays", "restore_at_session_end"] {
            assert!(!body(explorer, name).contains("explorer_away"), "{name} is held up by nothing");
        }
        assert!(!body(include_str!("appbar.rs"), "remove_proven").contains("explorer_away"));
        assert!(!body(include_str!("main.rs"), "install_panic_hook").contains("explorer_away"));
        // The switch to Windows' taskbar and the bar's end lift the gates before they give it back.
        for (name, back) in [("show_windows_taskbar", "explorer::restore()"), ("on_destroy", "taskbar_record::give_back(")] {
            let b = body(bar, name);
            assert!(b.find("explorer_away::end()").expect("lifted") < b.find(back).expect("given back"), "{name}");
        }
    }
}
