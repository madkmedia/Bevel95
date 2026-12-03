//! Win95 and Win98 bring the previous Hearts game forward. Win2000 can open several games.

use std::cell::RefCell;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use bevel_core::theme::Era;
use bevel_winkit::kit::KIT_CLASS;
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, INFINITE, OpenMutexW, ReleaseMutex, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetLastActivePopup, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindowAsync,
};

static SCOPE: OnceLock<String> = OnceLock::new();
static WINDOW_MARKER: OnceLock<OwnedHandle> = OnceLock::new();
thread_local! {
    // The UI thread keeps the startup mutex from the initial check until its window exists.
    static STARTING: RefCell<Option<Startup>> = const { RefCell::new(None) };
}

/// The names of this copy's Hearts (`copy::fingerprint` of its data folder).
fn scope(data: &Path) -> io::Result<String> {
    Ok(format!("Local\\Bevel95.Hearts.{}", bevel_winkit::copy::fingerprint(data)))
}

fn mutex(name: &str) -> io::Result<OwnedHandle> {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated. The successful call returns one owned handle.
    let raw = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if raw.is_null() { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedHandle::from_raw_handle(raw) }) }
}

struct Startup(OwnedHandle);

impl Startup {
    fn acquire(scope: &str) -> io::Result<Self> {
        let handle = mutex(scope)?;
        // SAFETY: handle is a live mutex. An abandoned owner also gives us ownership.
        match unsafe { WaitForSingleObject(handle.as_raw_handle(), INFINITE) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for Startup {
    fn drop(&mut self) {
        // SAFETY: this guard is acquired and dropped on the UI thread.
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

fn marker_name(scope: &str, pid: u32, window: HWND) -> String {
    format!("{scope}.{pid}.{:x}", window as usize)
}

// Each main window publishes a marker for its own process and handle. Window titles
// alone cannot distinguish another program, a test run, or a separate portable copy.
fn registered_window(scope: &str, class: &str) -> Option<HWND> {
    let class = wide(class);
    let title = wide("The Microsoft Hearts Network");
    let mut after = null_mut();
    loop {
        // SAFETY: class and title are terminated, and the previous HWND is only used as a cursor.
        let window = unsafe { FindWindowExW(null_mut(), after, class.as_ptr(), title.as_ptr()) };
        if window.is_null() {
            return None;
        }
        after = window;
        // SAFETY: window is a live handle of our own class.
        let pid = unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, &mut pid);
            pid
        };
        let mine = {
            // SAFETY: our own marker handle, when it exists.
            WINDOW_MARKER.get().map(|m| m.as_raw_handle() as usize) == Some(window as usize)
        };
        if !mine {
            // SAFETY: window is a live handle of our own class.
            let popup = unsafe { GetLastActivePopup(window) };
            // SAFETY: live window handles.
            let visible = unsafe { IsWindowVisible(popup) != 0 };
            let iconic = unsafe { IsIconic(popup) != 0 };
            if visible {
                // SAFETY: live window handles.
                unsafe {
                    if iconic {
                        ShowWindowAsync(popup, SW_RESTORE);
                    }
                    SetForegroundWindow(popup);
                }
                return Some(popup);
            }
        }
        let _ = pid;
    }
}

pub fn existing(era: Era) -> bool {
    // Windows 2000 opens as many games as the player likes.
    if era == Era::Win2000 {
        return false;
    }
    let data = data_dir();
    let Ok(scope) = scope(&data) else { return false };
    let Ok(startup) = Startup::acquire(&scope) else { return false };
    let _ = STARTING.with(|cell| cell.borrow_mut().replace(startup));
    if let Some(window) = registered_window(&scope, KIT_CLASS) {
        if !WINDOW_MARKER.get().is_some() {
            // the running copy came forward; this launch ends quietly
            return true;
        }
    }
    let _ = log("Hearts: no earlier copy found; starting");
    false
}

pub fn ready(window: HWND) {
    let data = data_dir();
    let Ok(scope) = scope(&data) else { return };
    let name = marker_name(&scope, std::process::id(), window);
    // SAFETY: the name is NUL-terminated; the event stays alive for the window's life.
    let raw = unsafe { CreateMutexW(null(), 0, wide(&name).as_ptr()) };
    if !raw.is_null() {
        // SAFETY: an owned handle that lives as long as the game runs.
        let _ = WINDOW_MARKER.set(unsafe { OwnedHandle::from_raw_handle(raw) });
    }
}
