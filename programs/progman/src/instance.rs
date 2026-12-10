//! One Program Manager for each copy of Bevel95, as 3.1 had one: a second start brings the first
//! forward (Solitaire's way: a mutex named for the copy, and a marker for the window).

use std::cell::RefCell;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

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
    // The window's thread keeps the start's mutex from the first look until its window exists.
    static STARTING: RefCell<Option<Startup>> = const { RefCell::new(None) };
}

/// The names of this copy's Program Manager (`copy::fingerprint` of its data folder).
fn scope(data: &Path) -> io::Result<String> {
    Ok(format!("Local\\Bevel95.ProgramManager.{}", bevel_winkit::copy::fingerprint(data)))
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
        // SAFETY: this guard is acquired and dropped on the window's thread.
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

fn marker_name(scope: &str, pid: u32, window: HWND) -> String {
    format!("{scope}.{pid}.{:x}", window as usize)
}

/// This copy's Program Manager window, found by its title and its marker.
fn registered_window(scope: &str, class: &str) -> Option<HWND> {
    let class = wide(class);
    let title = wide(bevel_core::progman::TITLE);
    let mut after = null_mut();
    loop {
        // SAFETY: class and title are terminated, and the previous HWND is only used as a cursor.
        let window = unsafe { FindWindowExW(null_mut(), after, class.as_ptr(), title.as_ptr()) };
        if window.is_null() {
            return None;
        }
        after = window;
        let mut pid = 0;
        // SAFETY: we query the candidate window's owner into a local value.
        if unsafe { GetWindowThreadProcessId(window, &mut pid) } != 0 {
            let marker = wide(&marker_name(scope, pid, window));
            // SAFETY: the name is terminated. Closing our handle leaves the other process's marker alive.
            let handle = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, marker.as_ptr()) };
            if !handle.is_null() {
                drop(unsafe { OwnedHandle::from_raw_handle(handle) });
                return Some(window);
            }
        }
    }
}

/// Whether this copy's Program Manager runs already (then it is brought forward).
pub fn existing() -> bool {
    let scope = match scope(&data_dir()) {
        Ok(scope) => SCOPE.get_or_init(|| scope),
        Err(error) => {
            log(&format!("Program Manager: could not identify this copy: {error}"));
            return false;
        }
    };
    let startup = match Startup::acquire(scope) {
        Ok(guard) => guard,
        Err(error) => {
            log(&format!("Program Manager: could not coordinate its start: {error}"));
            return false;
        }
    };
    let Some(window) = registered_window(scope, KIT_CLASS) else {
        STARTING.with_borrow_mut(|slot| *slot = Some(startup));
        return false;
    };
    // SAFETY: the marker belongs to this copy's Program Manager; its last popup may be Run or a box.
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindowAsync(window, SW_RESTORE);
        }
        let popup = GetLastActivePopup(window);
        SetForegroundWindow(if !popup.is_null() && IsWindowVisible(popup) != 0 { popup } else { window });
    }
    true
}

/// The window exists: its marker is published and the start's mutex let go.
pub fn ready(window: HWND) {
    if let Some(scope) = SCOPE.get() {
        match mutex(&marker_name(scope, std::process::id(), window)) {
            Ok(marker) => {
                let _ = WINDOW_MARKER.set(marker);
            }
            Err(error) => log(&format!("Program Manager: could not publish its window: {error}")),
        }
    }
    STARTING.with_borrow_mut(|slot| drop(slot.take()));
}
