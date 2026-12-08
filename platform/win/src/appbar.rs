//! Reserving the bottom of the screen the official way: an "appbar" (SHAppBarMessage), so
//! maximized windows stop above the bar, as they do with the real taskbar.

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_WINDOWPOSCHANGED, APPBARDATA, SHAppBarMessage,
};

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

/// Registers `hwnd` as an appbar; the shell will send it `callback` messages. False if it
/// was already registered.
pub fn register(hwnd: HWND, callback: u32) -> bool {
    let mut abd = data(hwnd);
    abd.uCallbackMessage = callback;
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(ABM_NEW, &mut abd) != 0 }
}

/// Gives the reserved space back. Harmless if `hwnd` is not registered, or no longer exists
/// (that is how the watchdog cleans up after a killed bar).
pub fn remove(hwnd: HWND) {
    let mut abd = data(hwnd);
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd) };
}

/// Reserves a strip `height` pixels tall along the bottom of `monitor` and returns where the
/// window should go. The shell may move the strip up (e.g. above another appbar) but only
/// fixes its bottom edge, so the top is recomputed from it, as ManagedShell does. The strip is
/// `bevel_core::bar_place::strip`'s, the one computation for the request and the window; whether
/// Windows really took it is looked at afterwards (`bar::check_place`).
pub fn place(hwnd: HWND, monitor: RECT, height: i32) -> RECT {
    let mut abd = data(hwnd);
    abd.uEdge = ABE_BOTTOM;
    let edges = bevel_core::start_failure::Edges { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom };
    let s = bevel_core::bar_place::strip(edges, height);
    abd.rc = RECT { left: s.left, top: s.top, right: s.right, bottom: s.bottom };
    // SAFETY: a correctly sized APPBARDATA.
    let queried = unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut abd) } != 0;
    abd.rc.top = abd.rc.bottom - height;
    // SAFETY: as above.
    let set = unsafe { SHAppBarMessage(ABM_SETPOS, &mut abd) } != 0;
    // Windows always answers TRUE to both; 0 comes back only when the call never reached Explorer
    // (Bevel95's stand-in passes it on with a time limit). Said once per run: the look at the work
    // area puts it right.
    if !(queried && set) && !SAID.swap(true, std::sync::atomic::Ordering::SeqCst) {
        crate::log::log(&format!(
            "appbar: Windows did not answer the bar's reservation (query {}, set {}); the work area is looked at again soon",
            u8::from(queried),
            u8::from(set)
        ));
    }
    abd.rc
}

/// The unanswered reservation was logged in this run.
static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Appbars tell the shell when they have moved (WM_WINDOWPOSCHANGED), per the docs.
pub fn window_pos_changed(hwnd: HWND) {
    let mut abd = data(hwnd);
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(ABM_WINDOWPOSCHANGED, &mut abd) };
}
