//! The "Notification Area" group, Program Manager's side (2026-12-10; `bevel_core::progman::notify`):
//! a hidden window of its own that the bar of THIS copy sends the list to (WM_COPYDATA, checked to
//! come from this copy's bar: `on_top::is_own_bar`), the asking (`ask`), and an item's act passed to
//! the bar (`act`). The list is applied on the window's own turn (posted to itself), never while
//! Program Manager's state may be in use.

use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevel_core::progman::notify::{self, Act, Entry};
use bevel_winkit::log::log;
use bevel_winkit::util::{Private, wide};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_MESSAGE, PostMessageW, RegisterClassExW, WM_APP, WM_COPYDATA, WNDCLASSEXW,
};

/// The bar's messages (`platform/win/src/notify_group.rs`).
static WM_NOTIFY_LIST: Private = Private::new("Bevel95.Bar.NotifyList");
static WM_NOTIFY_ACT: Private = Private::new("Bevel95.Bar.NotifyAct");
const LIST_DATA: usize = 0xB95A;
const GONE_DATA: usize = 0xB95B;
/// Posted to the hidden window itself: apply what arrived.
const APPLY: u32 = WM_APP + 1;
const CLASS: &str = "Bevel95ProgmanNotify";

static HUB: AtomicUsize = AtomicUsize::new(0);

/// What arrived and is not applied yet: Some(Some(list)) a list, Some(None) the group goes.
static ARRIVED: Mutex<Option<Option<Vec<Entry>>>> = Mutex::new(None);

/// What to do with what arrived (Program Manager's `main.rs`: the group put in, changed or taken out).
static APPLY_WITH: std::sync::OnceLock<fn(Option<Vec<Entry>>)> = std::sync::OnceLock::new();

unsafe extern "system" fn hub_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COPYDATA if lparam != 0 => {
            if !bevel_winkit::on_top::is_own_bar(wparam as HWND) {
                return 0;
            }
            // SAFETY: Windows hands a COPYDATASTRUCT valid for this message.
            let cds = unsafe { &*(lparam as *const COPYDATASTRUCT) };
            let data: &[u8] = if cds.lpData.is_null() || cds.cbData == 0 {
                &[]
            } else {
                // SAFETY: the sender's bytes, copied by Windows, valid for this message.
                unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) }
            };
            let arrived = match cds.dwData {
                LIST_DATA => match notify::decode(data) {
                    Some(list) => Some(list),
                    None => {
                        log("Program Manager: the Notification Area list could not be read; left as it was");
                        return 0;
                    }
                },
                GONE_DATA => None,
                _ => return 0,
            };
            if let Ok(mut a) = ARRIVED.lock() {
                *a = Some(arrived);
            }
            // SAFETY: a post to our own window.
            unsafe { PostMessageW(hwnd, APPLY, 0, 0) };
            1
        }
        APPLY => {
            let taken = ARRIVED.lock().ok().and_then(|mut a| a.take());
            if let (Some(what), Some(apply)) = (taken, APPLY_WITH.get()) {
                apply(what);
            }
            0
        }
        // SAFETY: default handling.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Makes the hidden window (once); `apply` puts what arrives into Program Manager.
pub fn start(apply: fn(Option<Vec<Entry>>)) {
    let _ = APPLY_WITH.set(apply);
    if HUB.load(Ordering::SeqCst) != 0 {
        return;
    }
    let name = wide(CLASS);
    // SAFETY: a class registered once with our procedure; a message-only window of this thread.
    let hub = unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(hub_proc), hInstance: instance, lpszClassName: name.as_ptr(), ..Default::default() };
        RegisterClassExW(&class);
        CreateWindowExW(0, name.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), instance, null())
    };
    if hub.is_null() {
        log("Program Manager: no window for the Notification Area group; it is not shown");
        return;
    }
    HUB.store(hub as usize, Ordering::SeqCst);
}

/// Asks the bar of this copy for the list (it answers only under the 3.1 style while in charge).
/// False when no bar of this copy runs.
pub fn ask() -> bool {
    let hub = HUB.load(Ordering::SeqCst);
    hub != 0 && bevel_winkit::on_top::post_to_own_bar(WM_NOTIFY_LIST.id(), hub, 0)
}

/// An item of the group acted on: passed to the bar, which passes it on to the icon (`target`: the
/// item's, naming the icon by its owner window and number). False when it is not such an item.
pub fn act(target: &str, act: Act) -> bool {
    let Some((hwnd, uid)) = notify::parse_target(target) else { return false };
    let lparam = ((uid as u64) << 8 | u64::from(act.code())) as isize;
    if bevel_winkit::on_top::post_to_own_bar(WM_NOTIFY_ACT.id(), hwnd as usize, lparam) {
        log(&format!("Program Manager: a Notification Area item's {act:?} is passed to the bar"));
    } else {
        log("Program Manager: a Notification Area item could not be passed on (no bar of this copy runs)");
    }
    true
}
