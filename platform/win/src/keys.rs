//! The Windows key and Ctrl+Esc open our Start menu instead of Windows' own, while our bar
//! is showing. Combinations (Win+R, ...) keep working. Win+E opens Bevel95's own Windows Explorer
//! on My Computer in the looks that have Bevel95's folder windows, unless `win_e = windows`
//! (`decide_e`, 2026-12-09); Shift+Win+E is always Windows' own.
//!
//! A low-level keyboard hook watches the keys. When the Windows key is pressed and released
//! with nothing in between, the release is held back; the hook's thread then sends an
//! unassigned key (0xE8) followed by the release, so Windows sees "Windows key + something" and
//! does not open its own menu, and the bar opens ours. (The same trick AutoHotkey and
//! Open-Shell use.) The hook's thread sends it, not the bar: while the bar is busy, Windows
//! would think the key still down and turn a typed letter into a Win+letter shortcut (the code
//! review of 2026-11-09).
//! Ctrl+Esc is swallowed and opens ours too (Ctrl+Shift+Esc still opens Task Manager). Nothing
//! is changed outside this process: the hook goes away when the bar exits.
//!
//! The hook runs on a thread of its own: Windows silently removes a low-level hook that keeps
//! the keyboard waiting longer than about a second, and the bar's thread is sometimes busy that
//! long (reading a big Programs folder's icons).

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL, VK_ESCAPE,
    VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW,
    PostMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYUP, WM_QUIT,
    WM_SYSKEYUP,
};

use crate::log::log_win32;

/// Posted to the bar: open (or close) the Start menu. wParam: the Windows key that was
/// released (its release already sent on by the hook's thread), or 0 for Ctrl+Esc.
/// Registered by name (Bevel95.Bar.StartKey, the fourth safety review of 2026-11-18, C3).
pub static WM_START_KEY: crate::util::Private = crate::util::Private::new("Bevel95.Bar.StartKey");
/// Posted to the bar: Esc was pressed while a task button is being dragged (`set_dragging`):
/// the button goes back. The bar never has the keyboard focus, so it hears Esc only here.
/// Registered by name (Bevel95.Bar.DragEsc).
pub static WM_DRAG_ESC: crate::util::Private = crate::util::Private::new("Bevel95.Bar.DragEsc");
/// Posted by the hook to its own thread: send the mask key and the held-back release of the
/// Windows key in wParam (right after the hook returns).
const WM_RELEASE_WIN: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;
/// Posted by the hook to its own thread: send the mask key alone (Win+E was taken: Windows then
/// sees "Windows key + something" and keeps its own Start menu shut at the Win release).
const WM_MASK: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 2;
/// Posted to the bar: Windows key + E was taken (2026-12-09): Bevel95's own Windows Explorer opens
/// on My Computer. The hook only posts it; the bar starts the folder program. Registered by name.
pub static WM_EXPLORE: crate::util::Private = crate::util::Private::new("Bevel95.Bar.Explore");
/// Win+E is Bevel95's: the setting `win_e = classic` and the look has Bevel95's own folder windows
/// (the classic looks; XP with its own folder windows). Kept up to date by the bar (`set_explore`).
static EXPLORE: AtomicBool = AtomicBool::new(false);
/// An E press was taken: its repeats and its release are swallowed too.
static E_TAKEN: AtomicBool = AtomicBool::new(false);
const VK_E: u16 = 0x45;

/// An unassigned virtual key, sent so the lone Windows key press is not lone any more.
const MASK_KEY: u16 = 0xE8;

/// The hook's thread (0 while there is none).
static THREAD: AtomicU32 = AtomicU32::new(0);
static BAR: AtomicUsize = AtomicUsize::new(0);
/// Our bar is showing (otherwise every key goes to Windows untouched).
static ACTIVE: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static OTHER_KEY: AtomicBool = AtomicBool::new(false);
static ESC_SWALLOWED: AtomicBool = AtomicBool::new(false);
/// A task button is being dragged: Esc is the bar's (it puts the button back).
static DRAGGING: AtomicBool = AtomicBool::new(false);

/// A task button's drag begins or ends: while it lasts, Esc goes to the bar and not to the
/// window in front.
pub fn set_dragging(on: bool) {
    DRAGGING.store(on, Ordering::SeqCst);
}

/// Starts watching the keyboard (once), on the hook's own thread.
pub fn install(bar: HWND) {
    BAR.store(bar as usize, Ordering::SeqCst);
    if THREAD.load(Ordering::SeqCst) != 0 {
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name("keyboard hook".into()).spawn(move || {
        let mut msg = MSG::default();
        // SAFETY: `hook` stays valid for the life of the program; our own module handle. The
        // peek gives this thread its message queue before anyone can post to it; the loop is
        // what Windows calls the hook through.
        unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(null_mut()), 0);
            if hook.is_null() {
                log_win32("SetWindowsHookExW(WH_KEYBOARD_LL): the Windows key will open Windows' Start menu");
            }
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            let _ = sender.send(GetCurrentThreadId());
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd.is_null() && msg.message == WM_RELEASE_WIN {
                    release_windows_key(msg.wParam as u16);
                }
                if msg.hwnd.is_null() && msg.message == WM_MASK {
                    send_mask_key();
                }
            }
            if !hook.is_null() {
                UnhookWindowsHookEx(hook);
            }
        }
    });
    match spawned {
        Ok(_) => THREAD.store(receiver.recv().unwrap_or(0), Ordering::SeqCst),
        Err(e) => crate::log::log(&format!("could not start the keyboard hook's thread: {e}")),
    }
}

/// Stops watching the keyboard (the hook's thread ends and removes the hook).
pub fn uninstall() {
    let thread = THREAD.swap(0, Ordering::SeqCst);
    if thread != 0 {
        // SAFETY: a message to the hook's own thread.
        unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
    }
}

/// Whether the keys are ours to take (our bar is showing).
pub fn set_active(active: bool) {
    ACTIVE.store(active, Ordering::SeqCst);
    WIN_DOWN.store(false, Ordering::SeqCst);
    E_TAKEN.store(false, Ordering::SeqCst);
}

/// Whether Win+E opens Bevel95's own Windows Explorer now (the setting allows it and the look has
/// Bevel95's own folder windows): the bar says so on every tick.
pub fn set_explore(on: bool) {
    EXPLORE.store(on, Ordering::Relaxed);
}

/// One E key event as the hook sees it, for `decide_e`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EPress {
    /// Our bar is showing (`set_active`).
    pub active: bool,
    /// Win+E is Bevel95's now (`set_explore`).
    pub explore: bool,
    /// Sent by a program, not typed.
    pub injected: bool,
    /// The key's release.
    pub up: bool,
    /// A Windows key is held (pressed for real while the bar showed).
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// An earlier press of E was taken and its release has not come yet.
    pub taken: bool,
}

/// What the hook does with an E key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EDecision {
    /// Windows and the program in front get it untouched.
    Pass,
    /// Bevel95's: a fresh press with the Windows key held, nothing else held. Swallowed, the mask
    /// key sent, the bar told (`WM_EXPLORE`).
    Take,
    /// The repeat or the release of a taken press: swallowed, nothing else.
    Swallow,
}

/// Win+E (2026-12-09): taken only while the bar shows, the setting allows it and the look has
/// Bevel95's own folder windows, for a typed (not injected) press of E with a Windows key held and
/// neither Ctrl, Alt nor Shift (Shift+Win+E is Windows' own File Explorer). A taken press keeps its
/// repeats and its release, whatever is held by then.
pub fn decide_e(e: EPress) -> EDecision {
    if e.taken {
        return EDecision::Swallow;
    }
    if e.up || e.injected || !e.active || !e.explore || !e.win || e.ctrl || e.alt || e.shift {
        return EDecision::Pass;
    }
    EDecision::Take
}

/// One key event for SendInput.
fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } },
    }
}

/// Sends the masking key alone, while the Windows key is still held (on the hook's thread, after
/// Win+E was taken).
fn send_mask_key() {
    let inputs = [key_input(MASK_KEY, false), key_input(MASK_KEY, true)];
    // SAFETY: a valid array of fully initialized keyboard inputs.
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log_win32("SendInput (the mask key after Win+E)");
    }
}

/// Sends the masking key and then the held-back release of Windows key `vk` (on the hook's
/// thread).
fn release_windows_key(vk: u16) {
    let inputs = [key_input(MASK_KEY, false), key_input(MASK_KEY, true), key_input(vk, true)];
    // SAFETY: a valid array of fully initialized keyboard inputs.
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log_win32("SendInput (releasing the Windows key)");
    }
}

fn post(vk: u32) {
    // SAFETY: posting to our own bar window (a stale handle just fails).
    unsafe { PostMessageW(BAR.load(Ordering::SeqCst) as HWND, WM_START_KEY.id(), vk as usize, 0) };
}

/// Kept tiny: Windows drops hooks that keep the keyboard waiting.
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && ACTIVE.load(Ordering::Relaxed) {
        // SAFETY: for HC_ACTION, lParam points to a KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        // Esc during a task button's drag, typed or sent by a program (a test's): the bar's.
        // Its release is swallowed too.
        if k.vkCode == u32::from(VK_ESCAPE) {
            let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
            if !up && DRAGGING.swap(false, Ordering::Relaxed) {
                ESC_SWALLOWED.store(true, Ordering::Relaxed);
                // SAFETY: posting to our own bar window (a stale handle just fails).
                unsafe { PostMessageW(BAR.load(Ordering::SeqCst) as HWND, WM_DRAG_ESC.id(), 0, 0) };
                return 1;
            }
            if up && ESC_SWALLOWED.swap(false, Ordering::Relaxed) {
                return 1;
            }
        }
        // Windows key + E (2026-12-09): Bevel95's own Windows Explorer, under the rule of `decide_e`.
        if k.vkCode == u32::from(VK_E) {
            // SAFETY: plain queries (the state from before this key event).
            let held = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
            let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
            let press = EPress {
                active: ACTIVE.load(Ordering::Relaxed),
                explore: EXPLORE.load(Ordering::Relaxed),
                injected: k.flags & LLKHF_INJECTED != 0,
                up,
                win: WIN_DOWN.load(Ordering::Relaxed),
                ctrl: held(VK_CONTROL),
                alt: held(VK_MENU),
                shift: held(VK_SHIFT),
                taken: E_TAKEN.load(Ordering::Relaxed),
            };
            match decide_e(press) {
                EDecision::Take => {
                    E_TAKEN.store(true, Ordering::Relaxed);
                    // The Windows key's release then goes on untouched (neither Start menu opens).
                    OTHER_KEY.store(true, Ordering::Relaxed);
                    // SAFETY: a message to this thread's own queue, and one to our own bar window.
                    unsafe {
                        PostThreadMessageW(GetCurrentThreadId(), WM_MASK, 0, 0);
                        PostMessageW(BAR.load(Ordering::SeqCst) as HWND, WM_EXPLORE.id(), 0, 0);
                    }
                    return 1;
                }
                EDecision::Swallow => {
                    if up {
                        E_TAKEN.store(false, Ordering::Relaxed);
                    }
                    return 1;
                }
                EDecision::Pass => {}
            }
        }
        if k.flags & LLKHF_INJECTED == 0 {
            let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
            let vk = k.vkCode as u16;
            // SAFETY: a plain query. Inside the hook it still gives the state from before this
            // key event.
            let held = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
            match vk {
                // A fresh press (not the key repeating): also when the release was missed, as
                // on the lock screen, where this hook sees nothing.
                VK_LWIN | VK_RWIN if !up => {
                    if !WIN_DOWN.swap(true, Ordering::Relaxed) || !held(vk) {
                        OTHER_KEY.store(false, Ordering::Relaxed);
                    }
                }
                VK_LWIN | VK_RWIN => {
                    if WIN_DOWN.swap(false, Ordering::Relaxed) && !OTHER_KEY.load(Ordering::Relaxed) {
                        // held back: this thread sends it on after the mask key, as soon as the
                        // hook has returned
                        // SAFETY: a message to this thread's own queue.
                        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_RELEASE_WIN, vk as usize, 0) };
                        post(k.vkCode);
                        return 1;
                    }
                }
                // Ctrl+Esc, not Ctrl+Shift+Esc (Task Manager) or Ctrl+Alt+Esc.
                VK_ESCAPE
                    if !up && !WIN_DOWN.load(Ordering::Relaxed) && held(VK_CONTROL) && !held(VK_SHIFT) && !held(VK_MENU) =>
                {
                    ESC_SWALLOWED.store(true, Ordering::Relaxed);
                    post(0);
                    return 1;
                }
                VK_ESCAPE if up && ESC_SWALLOWED.swap(false, Ordering::Relaxed) => return 1,
                _ if !up && WIN_DOWN.load(Ordering::Relaxed) => OTHER_KEY.store(true, Ordering::Relaxed),
                _ => {}
            }
        }
    }
    // SAFETY: passing the event on to the rest of the chain.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::{EDecision, EPress, decide_e};

    /// A fresh, typed press of E with a Windows key held, the bar showing and Win+E Bevel95's.
    fn win_e() -> EPress {
        EPress { active: true, explore: true, win: true, ..EPress::default() }
    }

    /// Win+E (2026-12-09): every combination of Ctrl, Alt and Shift; only the plain chord is taken.
    #[test]
    fn only_the_plain_chord_is_taken() {
        for bits in 0..8u8 {
            let (ctrl, alt, shift) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            let want = if bits == 0 { EDecision::Take } else { EDecision::Pass };
            assert_eq!(decide_e(EPress { ctrl, alt, shift, ..win_e() }), want, "ctrl {ctrl} alt {alt} shift {shift}");
        }
        // Shift+Win+E in particular: Windows' own File Explorer.
        assert_eq!(decide_e(EPress { shift: true, ..win_e() }), EDecision::Pass);
        // E without the Windows key is typing.
        assert_eq!(decide_e(EPress { win: false, ..win_e() }), EDecision::Pass);
    }

    /// A taken press keeps its repeats and its release, whatever is held by then (the Windows key
    /// let go first, Shift pressed meanwhile, the bar hidden); a press not taken keeps nothing.
    #[test]
    fn a_taken_press_keeps_its_repeats_and_release() {
        let taken = EPress { taken: true, ..win_e() };
        assert_eq!(decide_e(taken), EDecision::Swallow, "a repeat");
        assert_eq!(decide_e(EPress { up: true, ..taken }), EDecision::Swallow, "the release");
        assert_eq!(decide_e(EPress { up: true, win: false, ..taken }), EDecision::Swallow, "released after the Windows key");
        assert_eq!(decide_e(EPress { shift: true, ..taken }), EDecision::Swallow);
        assert_eq!(decide_e(EPress { active: false, explore: false, ..taken }), EDecision::Swallow);
        assert_eq!(decide_e(EPress { up: true, ..win_e() }), EDecision::Pass, "a release of a press not taken");
    }

    /// Injected keys, the setting off or a look without Bevel95's folder windows (the 7 and Vista
    /// styles, XP with Windows' own: `explore` false), and the bar not showing: E goes on untouched.
    #[test]
    fn otherwise_e_goes_on_untouched() {
        assert_eq!(decide_e(EPress { injected: true, ..win_e() }), EDecision::Pass, "sent by a program");
        assert_eq!(decide_e(EPress { explore: false, ..win_e() }), EDecision::Pass, "win_e = windows, or 7 / Vista");
        assert_eq!(decide_e(EPress { active: false, ..win_e() }), EDecision::Pass, "the bar not showing");
    }

    /// When Win+E is Bevel95's: the setting is classic and the look has Bevel95's own folder windows
    /// (`bar::explore_is_ours`).
    #[test]
    fn win_e_is_ours_only_where_our_folder_windows_are() {
        use bevel_core::config::WinE;
        use bevel_core::theme::BarStyle;
        let ours = crate::bar::explore_is_ours;
        assert!(ours(WinE::Classic, BarStyle::Classic, false));
        assert!(ours(WinE::Classic, BarStyle::Xp, true));
        assert!(!ours(WinE::Classic, BarStyle::Xp, false), "XP with Windows' own folder windows");
        assert!(!ours(WinE::Classic, BarStyle::Seven, true));
        assert!(!ours(WinE::Classic, BarStyle::Vista, true));
        assert!(!ours(WinE::Windows, BarStyle::Classic, true), "the setting off");
    }
}
