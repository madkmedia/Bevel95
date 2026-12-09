//! The restore here and Windows' taskbar's calls, shared by the person's mode (`main.rs`) and the
//! watch mode (`watch.rs`). By construction this module starts no process and shows no window (no
//! call that does either: `tests/real_data_untouched.rs` reads it), so the watch mode, which uses
//! only this module, `decide` and the seam, cannot either.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bevel_core::pointer_rule;
use bevel_core::taskbar_record::{self as record, AUTOHIDE, Places, RECORD_LOCK, RECORD_WAIT, Restored, Taskbar};
use bevel_core::taskbar_report::{self as report, Known, LOOK_PAUSE, LOOKS, Outcome, View};

use crate::decide::Mode;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::DataExchange::{GlobalDeleteAtom, GlobalFindAtomW};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, ReleaseMutex,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{ABM_GETSTATE, ABM_REMOVE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetPropW, GetWindowThreadProcessId, HWND_BROADCAST, HWND_TOPMOST, IsWindowVisible, RegisterWindowMessageW,
    SPI_SETCURSORS, SW_SHOWNA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendNotifyMessageW, SetWindowPos,
    ShowWindowAsync, SystemParametersInfoW,
};

/// How long the restore here (the record put back, Windows' taskbar windows shown and looked at) may
/// take before it counts as not finished: SHAppBarMessage sends to the first "Shell_TrayWnd", which
/// can be a hung Explorer's or a hung bar's stand-in. Its own work takes about 2 s.
pub const RESTORE_WAIT: Duration = Duration::from_secs(10);

/// A restore attempt runs now (the review of 2026-12-08, 5: at most one at a time; a stuck one is
/// never started again beside it, so no pile of stuck threads).
static BUSY: AtomicBool = AtomicBool::new(false);

/// The minimal restore (`decide`, "restore here"), then what is seen; on a thread of its own, waited
/// for at most `limit` (never more than `RESTORE_WAIT`). None: it did not finish (a window it sent to
/// is hung), or the one before still runs (then none is started). `strip`: the watch mode's bar's
/// window (checked at the watcher's start to be the bar's), whose strip of the screen is given back
/// first (ABM_REMOVE).
pub fn restore_here(mode: Mode, places: Places, known: Known, strip: Option<usize>, limit: Duration) -> Option<(Restored, Outcome)> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let done = match mode {
            #[cfg(feature = "test-seam")]
            Mode::StandIn => crate::seam::restore(&places, known),
            Mode::Real => {
                if let Some(window) = strip {
                    let mut abd = appbar_data(window as HWND);
                    // SAFETY: a correctly sized APPBARDATA; harmless for a window Windows dropped.
                    unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd) };
                }
                let restored = locked(|| record::restore_with(&Windows, &places, &|_| {}));
                show_trays();
                broadcast_taskbar_created();
                give_back_pointers();
                (restored, seen_after(restored, &Live, known))
            }
            // (Refused before; a released program has no stand-in.)
            #[allow(unreachable_patterns)]
            _ => (Restored::Nothing, Outcome::NothingToRestore),
        };
        BUSY.store(false, Ordering::SeqCst);
        let _ = tx.send(done);
    });
    rx.recv_timeout(limit.min(RESTORE_WAIT)).ok()
}

pub fn seen_after(restored: Restored, view: &dyn View, known: Known) -> Outcome {
    let setting = record::setting_of(restored);
    report::outcome(setting, report::look_with(view, setting, known, LOOKS), known)
}

/// `f` under the record's lock, waited for at most `RECORD_WAIT` (then without it, as every restore
/// of Bevel95's goes on).
pub fn locked<T>(f: impl FnOnce() -> T) -> T {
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
pub fn hold(name: &str, limit: Duration) -> Option<HANDLE> {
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

/// Whether Windows' taskbar windows show (for the watch mode's stay after a held place).
pub fn taskbar_shows() -> bool {
    Live.visible()
}

// ---- Windows' taskbar (the same calls as the bar's explorer.rs) ----

/// Windows' own taskbar, through SHAppBarMessage.
pub struct Windows;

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
pub struct Live;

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
pub fn explorer_tray() -> HWND {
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

/// Puts the person's own mouse pointers back (decisions.md, "The look's mouse pointers") ONLY when
/// the session's mark says Bevel95's may be on (a bar that was killed left them): Windows reloads
/// them from the person's settings (`SPI_SETCURSORS`, nothing written, no message sent), then the
/// mark goes. With no mark Windows is not asked: a reload would wipe another program's pointers.
pub fn give_back_pointers() {
    let _ = pointer_rule::give_back_with(&SessionMark::new(), false, &mut || {
        // SAFETY: a plain request with no buffer.
        unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) != 0 }
    });
}

/// The session's mark (a global atom, `pointer_rule::MARK`): only looked for and taken away here.
struct SessionMark {
    name: Vec<u16>,
}

impl SessionMark {
    fn new() -> SessionMark {
        SessionMark { name: wide(pointer_rule::MARK) }
    }
}

impl pointer_rule::Mark for SessionMark {
    fn present(&self) -> bool {
        // SAFETY: a null-terminated name.
        unsafe { GlobalFindAtomW(self.name.as_ptr()) != 0 }
    }
    /// Never added by this program.
    fn add(&self) -> bool {
        false
    }
    fn delete_one(&self) -> bool {
        // SAFETY: a null-terminated name; the atom just found.
        unsafe {
            let atom = GlobalFindAtomW(self.name.as_ptr());
            if atom == 0 {
                return false;
            }
            GlobalDeleteAtom(atom);
        }
        true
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

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
