//! The page's web engine: Windows' own WebView2 (the Edge engine every Windows 11 has), reached
//! through its COM interfaces written out here by hand (windows-sys has no wrappers for them), the
//! way `bevel_winkit::dragdrop` writes out drag and drop.
//!
//! No loader library is shipped: Microsoft's WebView2Loader.dll only finds the installed runtime
//! and calls its client library. Here the runtime's folder is read from its documented registry
//! key (`...\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`: `location` and `pv`, read
//! only), its client library `EBWebView\<arch>\EmbeddedBrowserWebView.dll` is loaded at run time,
//! and the function it exports for that, `CreateWebViewEnvironmentWithOptionsInternal`, makes the
//! environment. Every interface's methods are in the order of Microsoft's WebView2.idl (checked
//! against the interop metadata of Microsoft.Web.WebView2.Core.dll 1.0.2903.40 on this PC).
//!
//! Everything here runs on the window's thread (an apartment-threaded COM thread): the engine calls
//! the handlers back from that thread's message loop. A handler only notes what happened (`Event`)
//! for the window's timer to take up: nothing of Bevel95's windows is touched from inside a call
//! of the engine.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::rc::Rc;

use bevel_core::web::nav::{Refused, page_link_allowed};
use bevel_winkit::com::{method, release};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HMODULE, HWND, RECT};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::core::{GUID, HRESULT};

const S_OK: HRESULT = 0;
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;

/// The runtime's registry key (per machine, then per user), as Microsoft documents it for finding
/// an installed WebView2 runtime.
const CLIENT_KEY: &str = "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const CLIENT_KEY_USER: &str = "Software\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

const fn guid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> GUID {
    GUID { data1, data2, data3, data4 }
}

const IID_IUNKNOWN: GUID = guid(0x0000_0000, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_ENV_COMPLETED: GUID = guid(0x4E8A_3389, 0xC9D8, 0x4BD2, [0xB6, 0xB5, 0x12, 0x4F, 0xEE, 0x6C, 0xC1, 0x4D]);
const IID_CONTROLLER_COMPLETED: GUID = guid(0x6C48_19F3, 0xC9B7, 0x4260, [0x81, 0x27, 0xC9, 0xF5, 0xBD, 0xE7, 0xF6, 0x8C]);
const IID_NAVIGATION_STARTING: GUID = guid(0x9ADB_E429, 0xF36D, 0x432B, [0x9D, 0xDC, 0xF8, 0x88, 0x1F, 0xBD, 0x76, 0xE3]);
const IID_CONTENT_LOADING: GUID = guid(0x3644_71E7, 0xF2BE, 0x4910, [0xBD, 0xBA, 0xD7, 0x20, 0x77, 0xD5, 0x1C, 0x4B]);
const IID_SOURCE_CHANGED: GUID = guid(0x3C06_7F9F, 0x5388, 0x4772, [0x8B, 0x48, 0x79, 0xF7, 0xEF, 0x1A, 0xB3, 0x7C]);
const IID_HISTORY_CHANGED: GUID = guid(0xC79A_420C, 0xEFD9, 0x4058, [0x92, 0x95, 0x3E, 0x8B, 0x4B, 0xCA, 0xB6, 0x45]);
const IID_NAVIGATION_COMPLETED: GUID = guid(0xD33A_35BF, 0x1C49, 0x4F98, [0x93, 0xAB, 0x00, 0x6E, 0x05, 0x33, 0xFE, 0x1C]);
const IID_NEW_WINDOW_REQUESTED: GUID = guid(0xD4C1_85FE, 0xC81C, 0x4989, [0x97, 0xAD, 0x2D, 0x3F, 0xA7, 0xAB, 0x56, 0x51]);
const IID_TITLE_CHANGED: GUID = guid(0xF5F2_B923, 0x953E, 0x4042, [0x9F, 0x95, 0xF3, 0xA1, 0x18, 0xE1, 0xAF, 0xD4]);
const IID_STATUS_TEXT_CHANGED: GUID = guid(0xA5E3_B0D0, 0x10DF, 0x4156, [0xBF, 0xAD, 0x3B, 0x43, 0x86, 0x7A, 0xCA, 0xC6]);
const IID_WINDOW_CLOSE_REQUESTED: GUID = guid(0x5C19_E9E0, 0x092F, 0x486B, [0xAF, 0xFA, 0xCA, 0x82, 0x31, 0x91, 0x30, 0x39]);
/// ICoreWebView2_12 (the status bar's text, for the link under the pointer).
const IID_WEBVIEW_12: GUID = guid(0x35D6_9927, 0xBCFA, 0x4566, [0x93, 0x49, 0x6B, 0x3E, 0x0D, 0x15, 0x4C, 0xAC]);
/// ICoreWebView2_11 (the request for a right-click menu).
const IID_WEBVIEW_11: GUID = guid(0x0BE7_8E56, 0xC193, 0x4051, [0xB9, 0x43, 0x23, 0xB4, 0x60, 0xC0, 0x8B, 0xDB]);
const IID_CONTEXT_MENU_REQUESTED: GUID = guid(0x04D3_FE1D, 0xAB87, 0x42FB, [0xA8, 0x98, 0xDA, 0x24, 0x1D, 0x35, 0xB6, 0x3C]);
const IID_WEB_MESSAGE_RECEIVED: GUID = guid(0x5721_3F19, 0x00E6, 0x49FA, [0x8E, 0x07, 0x89, 0x8E, 0xA0, 0x1E, 0xCB, 0xD2]);
const IID_EXECUTE_SCRIPT_COMPLETED: GUID = guid(0x4951_1172, 0xCC67, 0x4BCA, [0x99, 0x23, 0x13, 0x71, 0x12, 0xF4, 0xC4, 0xCC]);
const IID_ADD_SCRIPT_COMPLETED: GUID = guid(0xB993_69F3, 0x9B11, 0x47B5, [0xBC, 0x6F, 0x8E, 0x78, 0x95, 0xFC, 0xEA, 0x17]);
const IID_PROCESS_FAILED: GUID = guid(0x79E0_AEA4, 0x990B, 0x42D9, [0xAA, 0x1D, 0x0F, 0xCC, 0x2E, 0x5B, 0xC7, 0xF1]);
/// ICoreWebView2_18 (the request to start another program for a link's kind).
const IID_WEBVIEW_18: GUID = guid(0x7A62_6017, 0x28BE, 0x49B2, [0xB8, 0x65, 0x3B, 0xA2, 0xB3, 0x52, 0x2D, 0x90]);
const IID_LAUNCHING_SCHEME: GUID = guid(0x74F7_12E0, 0x8165, 0x43A9, [0xA1, 0x3F, 0x0C, 0xCE, 0x59, 0x7E, 0x75, 0xDF]);
const IID_SETTINGS_4: GUID = guid(0xCB56_846C, 0x4168, 0x4D53, [0xB0, 0x4F, 0x03, 0xB6, 0xD6, 0x79, 0x6F, 0xF2]);
const IID_SETTINGS_8: GUID = guid(0x9E6B_0E8F, 0x86AD, 0x4E81, [0x81, 0x47, 0xA9, 0xB5, 0xED, 0xB6, 0x86, 0x50]);

// The method slots (IUnknown's three come first).
mod slot {
    pub const QUERY_INTERFACE: usize = 0;
    // ICoreWebView2Environment
    pub const ENV_CREATE_CONTROLLER: usize = 3;
    // ICoreWebView2Controller
    pub const CTL_PUT_IS_VISIBLE: usize = 4;
    pub const CTL_PUT_BOUNDS: usize = 6;
    pub const CTL_MOVE_FOCUS: usize = 12;
    pub const CTL_NOTIFY_POSITION: usize = 23;
    pub const CTL_CLOSE: usize = 24;
    pub const CTL_GET_WEBVIEW: usize = 25;
    // ICoreWebView2
    pub const WV_GET_SETTINGS: usize = 3;
    pub const WV_GET_SOURCE: usize = 4;
    pub const WV_NAVIGATE: usize = 5;
    pub const WV_NAVIGATE_TO_STRING: usize = 6;
    pub const WV_ADD_NAVIGATION_STARTING: usize = 7;
    pub const WV_ADD_CONTENT_LOADING: usize = 9;
    pub const WV_ADD_SOURCE_CHANGED: usize = 11;
    pub const WV_ADD_HISTORY_CHANGED: usize = 13;
    pub const WV_ADD_NAVIGATION_COMPLETED: usize = 15;
    pub const WV_ADD_SCRIPT: usize = 27;
    pub const WV_REMOVE_SCRIPT: usize = 28;
    pub const WV_EXECUTE_SCRIPT: usize = 29;
    pub const WV_RELOAD: usize = 31;
    pub const WV_ADD_WEB_MESSAGE: usize = 34;
    pub const WV_GET_CAN_GO_BACK: usize = 38;
    pub const WV_GET_CAN_GO_FORWARD: usize = 39;
    pub const WV_GO_BACK: usize = 40;
    pub const WV_GO_FORWARD: usize = 41;
    pub const WV_STOP: usize = 43;
    pub const WV_ADD_NEW_WINDOW_REQUESTED: usize = 44;
    pub const WV_ADD_TITLE_CHANGED: usize = 46;
    pub const WV_GET_TITLE: usize = 48;
    pub const WV_ADD_WINDOW_CLOSE_REQUESTED: usize = 59;
    // ICoreWebView2_11: after ICoreWebView2's 58 methods and _2.._10's 38.
    pub const WV11_ADD_CONTEXT_MENU: usize = 100;
    // ICoreWebView2ContextMenuRequestedEventArgs
    pub const CM_ARGS_GET_ITEMS: usize = 3;
    pub const CM_ARGS_GET_TARGET: usize = 4;
    pub const CM_ARGS_GET_LOCATION: usize = 5;
    pub const CM_ARGS_PUT_SELECTED: usize = 6;
    pub const CM_ARGS_PUT_HANDLED: usize = 8;
    pub const CM_ARGS_GET_DEFERRAL: usize = 10;
    // ICoreWebView2ContextMenuTarget
    pub const CM_TARGET_KIND: usize = 3;
    pub const CM_TARGET_EDITABLE: usize = 4;
    pub const CM_TARGET_HAS_LINK: usize = 8;
    pub const CM_TARGET_LINK: usize = 9;
    pub const CM_TARGET_HAS_SELECTION: usize = 14;
    // ICoreWebView2ContextMenuItemCollection, ICoreWebView2ContextMenuItem, ICoreWebView2Deferral
    pub const CM_ITEMS_COUNT: usize = 3;
    pub const CM_ITEMS_AT: usize = 4;
    pub const CM_ITEM_NAME: usize = 3;
    pub const CM_ITEM_COMMAND: usize = 5;
    pub const CM_ITEM_ENABLED: usize = 10;
    pub const DEFERRAL_COMPLETE: usize = 3;
    // ICoreWebView2WebMessageReceivedEventArgs
    pub const MSG_ARGS_TRY_STRING: usize = 5;
    // ICoreWebView2_12: after ICoreWebView2's 58 methods and _2.._11's 41.
    pub const WV12_ADD_STATUS_TEXT_CHANGED: usize = 102;
    pub const WV12_GET_STATUS_TEXT: usize = 104;
    pub const WV_ADD_PROCESS_FAILED: usize = 25;
    // ICoreWebView2_18: after _12's 3 (to 104), _13's 1, _14's 3, _15's 4, _16's 3, _17's 1.
    pub const WV18_ADD_LAUNCHING_SCHEME: usize = 117;
    // ICoreWebView2LaunchingExternalUriSchemeEventArgs
    pub const SCHEME_ARGS_PUT_CANCEL: usize = 7;
    // ICoreWebView2Settings (each put_ after its get_), Settings4 and Settings8 (which carry
    // Settings2's two and the earlier ones' methods before their own).
    pub const SET_PUT_SCRIPT: usize = 4;
    pub const SET_PUT_WEB_MESSAGE: usize = 6;
    pub const SET_PUT_SCRIPT_DIALOGS: usize = 8;
    pub const SET_PUT_STATUS_BAR: usize = 10;
    pub const SET_PUT_DEV_TOOLS: usize = 12;
    pub const SET_PUT_CONTEXT_MENUS: usize = 14;
    pub const SET_PUT_HOST_OBJECTS: usize = 16;
    pub const SET_PUT_ZOOM: usize = 18;
    pub const SET_PUT_ERROR_PAGE: usize = 20;
    pub const SET4_PUT_PASSWORD_AUTOSAVE: usize = 26;
    pub const SET4_PUT_GENERAL_AUTOFILL: usize = 28;
    pub const SET8_PUT_REPUTATION_CHECKING: usize = 36;
    // ICoreWebView2NavigationStartingEventArgs: get_Uri, get_IsUserInitiated, get_IsRedirected,
    // get_RequestHeaders, get_Cancel, put_Cancel, get_NavigationId
    pub const NAV_ARGS_GET_URI: usize = 3;
    pub const NAV_ARGS_GET_IS_USER_INITIATED: usize = 4;
    pub const NAV_ARGS_GET_NAVIGATION_ID: usize = 9;
    // ICoreWebView2NavigationCompletedEventArgs: get_IsSuccess, get_WebErrorStatus, get_NavigationId
    pub const DONE_ARGS_GET_IS_SUCCESS: usize = 3;
    pub const DONE_ARGS_GET_WEB_ERROR_STATUS: usize = 4;
    pub const DONE_ARGS_GET_NAVIGATION_ID: usize = 5;
    // ICoreWebView2NewWindowRequestedEventArgs
    pub const NEW_ARGS_GET_URI: usize = 3;
    pub const NEW_ARGS_PUT_NEW_WINDOW: usize = 4;
    pub const NEW_ARGS_PUT_HANDLED: usize = 6;
    pub const NEW_ARGS_GET_USER_INITIATED: usize = 8;
    pub const NEW_ARGS_GET_DEFERRAL: usize = 9;
}

type Unknown = *mut c_void;
type CreateEnvironment = unsafe extern "system" fn(u32, i32, *const u16, Unknown, Unknown) -> HRESULT;

// ---- a handler the engine calls back: one shape for all of them ----

type Invoke = Box<dyn FnMut(usize, Unknown) -> HRESULT>;

#[repr(C)]
struct HandlerVtbl {
    query_interface: unsafe extern "system" fn(*mut Handler, *const GUID, *mut Unknown) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut Handler) -> u32,
    release: unsafe extern "system" fn(*mut Handler) -> u32,
    /// Invoke(first, second): a completed handler's (HRESULT, result) or an event's (sender, args).
    invoke: unsafe extern "system" fn(*mut Handler, usize, Unknown) -> HRESULT,
}

#[repr(C)]
struct Handler {
    vtbl: *const HandlerVtbl,
    refs: Cell<u32>,
    iid: GUID,
    invoke: RefCell<Invoke>,
}

static HANDLER_VTBL: HandlerVtbl = HandlerVtbl { query_interface: handler_qi, add_ref: handler_add_ref, release: handler_release, invoke: handler_invoke };

fn same(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

unsafe extern "system" fn handler_qi(this: *mut Handler, iid: *const GUID, out: *mut Unknown) -> HRESULT {
    // SAFETY: the engine passes our own object, a valid IID and an out-pointer.
    unsafe {
        if same(&*iid, &IID_IUNKNOWN) || same(&*iid, &(*this).iid) {
            handler_add_ref(this);
            *out = this.cast();
            S_OK
        } else {
            *out = null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn handler_add_ref(this: *mut Handler) -> u32 {
    // SAFETY: our own live object (single-threaded apartment: `Cell` is enough).
    unsafe {
        let n = (*this).refs.get() + 1;
        (*this).refs.set(n);
        n
    }
}

unsafe extern "system" fn handler_release(this: *mut Handler) -> u32 {
    // SAFETY: our own live object; freed when its last reference goes (made by `Box::into_raw`).
    unsafe {
        let n = (*this).refs.get() - 1;
        (*this).refs.set(n);
        if n == 0 {
            drop(Box::from_raw(this));
        }
        n
    }
}

unsafe extern "system" fn handler_invoke(this: *mut Handler, first: usize, second: Unknown) -> HRESULT {
    // SAFETY: our own live object; held for the call. A handler called again from inside itself
    // (the engine never does) is refused rather than borrowed twice.
    unsafe {
        handler_add_ref(this);
        let answer = match (*this).invoke.try_borrow_mut() {
            Ok(mut f) => f(first, second),
            Err(_) => S_OK,
        };
        handler_release(this);
        answer
    }
}

/// A new handler for `iid` (one reference: the caller's, given up with `release` once the engine
/// holds its own).
fn handler(iid: GUID, f: impl FnMut(usize, Unknown) -> HRESULT + 'static) -> Unknown {
    let h = Box::new(Handler { vtbl: &HANDLER_VTBL, refs: Cell::new(1), iid, invoke: RefCell::new(Box::new(f)) });
    Box::into_raw(h).cast()
}

// ---- small helpers ----

/// A string the engine hands over (allocated with CoTaskMemAlloc), read and freed.
///
/// # Safety
/// `p` is null or a NUL-terminated wide string from the COM allocator.
unsafe fn take_string(p: *mut u16) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: as the caller promises.
    unsafe {
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p as *const c_void);
        s
    }
}

/// A string property: method `slot` of `object`, `get_X(LPWSTR*)`.
fn get_string(object: Unknown, slot: usize) -> Option<String> {
    if object.is_null() {
        return None;
    }
    let mut p: *mut u16 = null_mut();
    // SAFETY: a live interface whose method `slot` is a string getter.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, *mut *mut u16) -> HRESULT>(object, slot)(object, &mut p) };
    // SAFETY: what the getter returned.
    let s = unsafe { take_string(p) };
    (hr >= 0).then_some(s)
}

/// A string property read only up to `max` characters (`None` also when it is longer): a page's
/// message is not copied whole before its length is known (the review's D3).
fn get_string_short(object: Unknown, slot: usize, max: usize) -> Option<String> {
    if object.is_null() {
        return None;
    }
    let mut p: *mut u16 = null_mut();
    // SAFETY: a live interface whose method `slot` is a string getter.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, *mut *mut u16) -> HRESULT>(object, slot)(object, &mut p) };
    if p.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string from the COM allocator: read at most `max + 1` characters,
    // then freed.
    unsafe {
        let mut n = 0;
        while n <= max && *p.add(n) != 0 {
            n += 1;
        }
        let s = (hr >= 0 && n <= max).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
        CoTaskMemFree(p as *const c_void);
        s
    }
}

fn get_bool(object: Unknown, slot: usize) -> bool {
    if object.is_null() {
        return false;
    }
    let mut b = 0i32;
    // SAFETY: a live interface whose method `slot` is a BOOL getter.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, *mut i32) -> HRESULT>(object, slot)(object, &mut b) };
    hr >= 0 && b != 0
}

/// A UINT64 property (a navigation's id): method `slot` of `object`, `get_X(UINT64*)`; 0 when it
/// cannot be read.
fn get_u64(object: Unknown, slot: usize) -> u64 {
    if object.is_null() {
        return 0;
    }
    let mut v = 0u64;
    // SAFETY: a live interface whose method `slot` is a UINT64 getter.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, *mut u64) -> HRESULT>(object, slot)(object, &mut v) };
    if hr >= 0 { v } else { 0 }
}

/// A finished navigation's failure: None when it worked (`IsSuccess`), else its
/// `COREWEBVIEW2_WEB_ERROR_STATUS` (`WebErrorStatus`; 0, unknown, when it cannot be read).
fn failure_status(args: Unknown) -> Option<i32> {
    if args.is_null() {
        return None;
    }
    let mut ok = 1i32;
    // SAFETY: live ICoreWebView2NavigationCompletedEventArgs: get_IsSuccess takes a BOOL out.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, *mut i32) -> HRESULT>(args, slot::DONE_ARGS_GET_IS_SUCCESS)(args, &mut ok) };
    if hr < 0 || ok != 0 {
        return None;
    }
    let mut status = 0i32;
    // SAFETY: as above; get_WebErrorStatus takes the enumeration's value out.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, *mut i32) -> HRESULT>(args, slot::DONE_ARGS_GET_WEB_ERROR_STATUS)(args, &mut status) };
    Some(if hr < 0 { 0 } else { status })
}

fn call0(object: Unknown, slot: usize) -> HRESULT {
    if object.is_null() {
        return E_NOINTERFACE;
    }
    // SAFETY: a live interface whose method `slot` takes no argument.
    unsafe { method::<unsafe extern "system" fn(Unknown) -> HRESULT>(object, slot)(object) }
}

fn add_ref(object: Unknown) {
    // SAFETY: a live interface; IUnknown's AddRef is its second method.
    unsafe { method::<unsafe extern "system" fn(Unknown) -> u32>(object, 1)(object) };
}

/// Registers `handler` for an event (`add_X(handler, token*)`) and gives up our reference to it.
fn subscribe(object: Unknown, slot: usize, iid: GUID, f: impl FnMut(usize, Unknown) -> HRESULT + 'static) -> bool {
    let h = handler(iid, f);
    let mut token = 0i64;
    // SAFETY: a live interface whose method `slot` is an event's add method; the engine takes its
    // own reference to the handler.
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, Unknown, *mut i64) -> HRESULT>(object, slot)(object, h, &mut token) };
    // SAFETY: our reference, given up.
    unsafe { release(h) };
    hr >= 0
}

// ---- finding and starting the engine ----

fn reg_string(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: a plain read of a string value into a buffer whose size is given in bytes.
    let r = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if r != 0 {
        return None;
    }
    let n = (size as usize / 2).saturating_sub(1).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0').to_string())
}

/// The runtime's client library: `<location>\<pv>\EBWebView\<arch>\EmbeddedBrowserWebView.dll`,
/// and its version (`pv`).
pub fn client_library() -> Result<(PathBuf, String), String> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else if cfg!(target_arch = "x86") { "x86" } else { "x64" };
    for (root, key) in [(HKEY_LOCAL_MACHINE, CLIENT_KEY), (HKEY_CURRENT_USER, CLIENT_KEY_USER)] {
        let (Some(location), Some(version)) = (reg_string(root, key, "location"), reg_string(root, key, "pv")) else { continue };
        if version.is_empty() || version.starts_with("0.0.0") {
            continue;
        }
        let dll = Path::new(&location).join(&version).join("EBWebView").join(arch).join("EmbeddedBrowserWebView.dll");
        if dll.is_file() {
            return Ok((dll, version));
        }
    }
    Err("Windows' WebView2 runtime was not found".into())
}

/// What a finished environment request left.
pub enum EnvResult {
    Ready(Unknown),
    Failed(String),
}

/// Why the engine could not be started, for the page pane's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvFailure {
    /// No WebView2 runtime on this PC.
    NotFound,
    /// The runtime is there, but its way in is not what Bevel95 knows (a newer runtime changed or
    /// left out the export, or it refused the call): the undocumented export's risk (R2).
    UnknownVersion,
}

// ---- the environment's options: a COM object of Bevel95's own ----
//
// ICoreWebView2EnvironmentOptions (no extra browser arguments, no language, the installed runtime's
// own version as the target, no single sign-on with the Windows account), Options2 (the data folder
// not held exclusively) and Options3 (IsCustomCrashReportingEnabled: crash dumps stay in the data
// folder and are not sent to Microsoft by Windows Error Reporting). Interfaces of later options are
// answered "not here": the engine's defaults then.

const IID_OPTIONS: GUID = guid(0x2FDE_08A8, 0x1E9A, 0x4766, [0x8C, 0x05, 0x95, 0xA9, 0xCE, 0xB9, 0xD1, 0xC5]);
const IID_OPTIONS2: GUID = guid(0xFF85_C98A, 0x1BA7, 0x4A6B, [0x90, 0xC8, 0x2B, 0x75, 0x2C, 0x89, 0xE9, 0xE2]);
const IID_OPTIONS3: GUID = guid(0x4A5C_436E, 0xA9E3, 0x4A2E, [0x89, 0xC3, 0x91, 0x0D, 0x35, 0x13, 0xF5, 0xCC]);

type Getter<T> = unsafe extern "system" fn(*mut c_void, *mut T) -> HRESULT;
type Putter<T> = unsafe extern "system" fn(*mut c_void, T) -> HRESULT;

#[repr(C)]
struct UnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut Unknown) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct Options1Vtbl {
    base: UnknownVtbl,
    get_arguments: Getter<*mut u16>,
    put_arguments: Putter<*const u16>,
    get_language: Getter<*mut u16>,
    put_language: Putter<*const u16>,
    get_target: Getter<*mut u16>,
    put_target: Putter<*const u16>,
    get_sso: Getter<i32>,
    put_sso: Putter<i32>,
}

#[repr(C)]
struct FlagVtbl {
    base: UnknownVtbl,
    get: Getter<i32>,
    put: Putter<i32>,
}

#[repr(C)]
struct Options {
    v1: *const Options1Vtbl,
    v2: *const FlagVtbl,
    v3: *const FlagVtbl,
    refs: Cell<u32>,
    target: Vec<u16>,
}

/// The object an interface pointer of it points into (each interface is one of its first fields).
///
/// # Safety
/// `this` points at field `k` (0, 1 or 2) of a live `Options`.
unsafe fn options_of(this: *mut c_void, k: usize) -> *mut Options {
    // SAFETY: as the caller promises; the three vtable pointers are the first fields, in order.
    unsafe { this.cast::<u8>().sub(k * size_of::<usize>()).cast() }
}

unsafe fn options_qi(o: *mut Options, iid: *const GUID, out: *mut Unknown) -> HRESULT {
    // SAFETY: a live object, a valid IID and out-pointer from the engine.
    unsafe {
        let field: *mut c_void = if same(&*iid, &IID_IUNKNOWN) || same(&*iid, &IID_OPTIONS) {
            (&raw mut (*o).v1).cast()
        } else if same(&*iid, &IID_OPTIONS2) {
            (&raw mut (*o).v2).cast()
        } else if same(&*iid, &IID_OPTIONS3) {
            (&raw mut (*o).v3).cast()
        } else {
            *out = null_mut();
            return E_NOINTERFACE;
        };
        (*o).refs.set((*o).refs.get() + 1);
        *out = field;
        S_OK
    }
}

unsafe fn options_release(o: *mut Options) -> u32 {
    // SAFETY: a live object made by `Box::into_raw`, freed with its last reference.
    unsafe {
        let n = (*o).refs.get() - 1;
        (*o).refs.set(n);
        if n == 0 {
            drop(Box::from_raw(o));
        }
        n
    }
}

macro_rules! options_unknown {
    ($k:expr) => {{
        unsafe extern "system" fn qi(this: *mut c_void, iid: *const GUID, out: *mut Unknown) -> HRESULT {
            // SAFETY: `this` is field $k of a live Options.
            unsafe { options_qi(options_of(this, $k), iid, out) }
        }
        unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
            // SAFETY: as above.
            unsafe {
                let o = options_of(this, $k);
                (*o).refs.set((*o).refs.get() + 1);
                (*o).refs.get()
            }
        }
        unsafe extern "system" fn release(this: *mut c_void) -> u32 {
            // SAFETY: as above.
            unsafe { options_release(options_of(this, $k)) }
        }
        UnknownVtbl { query_interface: qi, add_ref, release }
    }};
}

/// A copy of `s` in the COM allocator's memory (the engine frees it).
fn co_string(s: &[u16]) -> *mut u16 {
    // SAFETY: an allocation of the needed size, filled before it is handed over.
    unsafe {
        let p = windows_sys::Win32::System::Com::CoTaskMemAlloc(s.len().max(1) * 2).cast::<u16>();
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len());
        }
        p
    }
}

unsafe extern "system" fn opt_empty(_this: *mut c_void, out: *mut *mut u16) -> HRESULT {
    // SAFETY: the engine's out-pointer.
    unsafe { *out = co_string(&[0]) };
    S_OK
}
unsafe extern "system" fn opt_target(this: *mut c_void, out: *mut *mut u16) -> HRESULT {
    // SAFETY: field 0 of a live Options; the engine's out-pointer.
    unsafe { *out = co_string(&(*options_of(this, 0)).target) };
    S_OK
}
unsafe extern "system" fn opt_put_string(_this: *mut c_void, _v: *const u16) -> HRESULT {
    S_OK
}
unsafe extern "system" fn opt_false(_this: *mut c_void, out: *mut i32) -> HRESULT {
    // SAFETY: the engine's out-pointer.
    unsafe { *out = 0 };
    S_OK
}
unsafe extern "system" fn opt_true(_this: *mut c_void, out: *mut i32) -> HRESULT {
    // SAFETY: the engine's out-pointer.
    unsafe { *out = 1 };
    S_OK
}
unsafe extern "system" fn opt_put_flag(_this: *mut c_void, _v: i32) -> HRESULT {
    S_OK
}

static OPTIONS1_VTBL: Options1Vtbl = Options1Vtbl {
    base: options_unknown!(0),
    get_arguments: opt_empty,
    put_arguments: opt_put_string,
    get_language: opt_empty,
    put_language: opt_put_string,
    get_target: opt_target,
    put_target: opt_put_string,
    get_sso: opt_false,
    put_sso: opt_put_flag,
};
static OPTIONS2_VTBL: FlagVtbl = FlagVtbl { base: options_unknown!(1), get: opt_false, put: opt_put_flag };
static OPTIONS3_VTBL: FlagVtbl = FlagVtbl { base: options_unknown!(2), get: opt_true, put: opt_put_flag };

/// The options object (one reference: the caller's).
fn options(target_version: &str) -> Unknown {
    let o = Box::new(Options { v1: &OPTIONS1_VTBL, v2: &OPTIONS2_VTBL, v3: &OPTIONS3_VTBL, refs: Cell::new(1), target: wide(target_version) });
    Box::into_raw(o).cast()
}

/// Loads the runtime's client library and asks it for an environment whose data (cookies, cache,
/// history...) goes to `data_folder`, with Bevel95's options (`options`); should the runtime refuse
/// them, once more without. `done` hears the result from the message loop.
pub fn create_environment(data_folder: &Path, done: impl FnOnce(EnvResult) + 'static) -> Result<(), (EnvFailure, String)> {
    let (dll, version) = client_library().map_err(|e| (EnvFailure::NotFound, e))?;
    let path = wide(&dll.to_string_lossy());
    // SAFETY: a full path; its own folder is searched for what it needs (LOAD_WITH_ALTERED_SEARCH_PATH).
    let module: HMODULE = unsafe { LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() {
        return Err((EnvFailure::UnknownVersion, "the WebView2 runtime's client library could not be loaded".into()));
    }
    // SAFETY: a loaded module and a NUL-terminated ASCII name.
    let proc = unsafe { GetProcAddress(module, c"CreateWebViewEnvironmentWithOptionsInternal".as_ptr().cast()) };
    let Some(proc) = proc else { return Err((EnvFailure::UnknownVersion, "the WebView2 runtime has no function to start it".into())) };
    // SAFETY: the export's signature as Microsoft's loader calls it (not documented: R2 in
    // build-notes.md): (check for a running instance, the runtime's kind (1: the installed
    // runtime), the data folder, the options object, the completed handler).
    let create: CreateEnvironment = unsafe { std::mem::transmute(proc) };
    let folder: Rc<Vec<u16>> = Rc::new(wide(&data_folder.to_string_lossy()));
    let done: Done = Rc::new(RefCell::new(Some(Box::new(done))));
    attempt(create, folder, done, Some(version))
}

/// Who hears the environment's result (once), shared by a first try and its retry.
type Done = Rc<RefCell<Option<Box<dyn FnOnce(EnvResult)>>>>;

fn attempt(
    create: CreateEnvironment,
    folder: Rc<Vec<u16>>,
    done: Done,
    with_options: Option<String>,
) -> Result<(), (EnvFailure, String)> {
    let tried_options = with_options.is_some();
    let (f2, d2) = (folder.clone(), done.clone());
    let h = handler(IID_ENV_COMPLETED, move |first, env| {
        let hr = first as u32 as i32;
        if hr >= 0 && !env.is_null() {
            add_ref(env);
            if let Some(done) = d2.borrow_mut().take() {
                done(EnvResult::Ready(env));
            }
        } else if tried_options {
            // The options refused: once more, the engine's defaults.
            bevel_winkit::log::log("explorer-web: the web engine refused Bevel95's options; started with its own defaults");
            if let Err((_, why)) = attempt(create, f2.clone(), d2.clone(), None)
                && let Some(done) = d2.borrow_mut().take()
            {
                done(EnvResult::Failed(why));
            }
        } else if let Some(done) = d2.borrow_mut().take() {
            done(EnvResult::Failed(format!("the WebView2 environment could not be made (0x{:08X})", hr as u32)));
        }
        S_OK
    });
    let opts = with_options.as_deref().map_or(null_mut(), options);
    // SAFETY: the function found above, a NUL-terminated folder, our options object and handler
    // (the engine takes its own references to both).
    let hr = unsafe { create(1, 1, folder.as_ptr(), opts, h) };
    // SAFETY: our references, given up.
    unsafe {
        release(h);
        if !opts.is_null() {
            release(opts);
        }
    }
    if hr < 0 {
        if tried_options {
            bevel_winkit::log::log("explorer-web: the web engine refused Bevel95's options; started with its own defaults");
            return attempt(create, folder, done, None);
        }
        return Err((EnvFailure::UnknownVersion, format!("the WebView2 runtime refused to start (0x{:08X})", hr as u32)));
    }
    Ok(())
}

// ---- one window's page ----

/// A right-click the engine asked a menu for, held open (its deferral) until the program's own menu
/// has been shown and an entry chosen: then the engine carries out the chosen command of its own
/// (`choose`), or none. Given back to the engine when dropped.
pub struct MenuRequest {
    args: Unknown,
    deferral: Unknown,
    /// What was clicked: a picture, a text box, a link (its address), selected text.
    pub picture: bool,
    pub editable: bool,
    pub link: Option<String>,
    pub selection: bool,
    /// The engine's own commands for this click: (name, command id), the usable ones only.
    pub commands: Vec<(String, i32)>,
    /// Where it was asked, in the page view's pixels.
    pub at: (i32, i32),
}

impl std::fmt::Debug for MenuRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MenuRequest")
    }
}

impl MenuRequest {
    /// The engine carries out its command `id` once the request is given back.
    pub fn choose(&self, id: i32) {
        if !self.args.is_null() {
            // SAFETY: live event arguments held by us.
            unsafe { method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(self.args, slot::CM_ARGS_PUT_SELECTED)(self.args, id) };
        }
    }

    /// The command id of the engine's command `name`, if it offered it.
    pub fn command(&self, name: &str) -> Option<i32> {
        self.commands.iter().find(|(n, _)| n == name).map(|&(_, id)| id)
    }
}

impl Drop for MenuRequest {
    fn drop(&mut self) {
        if !self.deferral.is_null() {
            call0(self.deferral, slot::DEFERRAL_COMPLETE);
            // SAFETY: the reference GetDeferral gave us.
            unsafe { release(self.deferral) };
        }
        if !self.args.is_null() {
            // SAFETY: the reference we took.
            unsafe { release(self.args) };
        }
    }
}

/// What the engine said happened, for the window's timer to take up.
#[derive(Debug)]
pub enum Event {
    /// The page view is there (the window then shows its first page).
    Ready,
    Failed(String),
    /// A navigation (or a redirect of one: the same id) starts: its address, its id, and whether the
    /// person started it (a gesture, or the program's own Navigate/Reload/Back) rather than a script
    /// or the engine itself.
    Starting { uri: String, id: u64, by_person: bool },
    ContentLoading,
    SourceChanged,
    HistoryChanged,
    TitleChanged,
    /// A navigation ended: its id, and None when it worked, else the engine's `WebErrorStatus`.
    Completed { id: u64, failed: Option<i32> },
    StatusText,
    /// The person asked for a new window: a Bevel95 window takes it.
    NewWindow(NewWindowRequest),
    /// Something the page asked for was refused (the status bar says what).
    Refused(Refused),
    /// The page asked to close its window (window.close()).
    CloseRequested,
    /// The page's scroll report (`bevel_core::web::scroll::PageScroll::parse` reads it).
    Scroll(String),
    /// A right-click: the program's own menu is shown for it.
    ContextMenu(MenuRequest),
}

/// One window's page view.
pub struct Page {
    controller: Unknown,
    webview: Unknown,
    webview12: Unknown,
    webview11: Unknown,
    /// The id of the script added to every document (`add_script`), for taking it away again.
    script_id: Option<String>,
    /// The latest add's number, and whether the script is wanted now (`add_script`).
    script_number: u32,
    script_wanted: bool,
    pub events: Vec<Event>,
    /// The pane's place in the window (client pixels), kept for when the view arrives.
    pub bounds: RECT,
    pub visible: bool,
}

pub type Shared = Rc<RefCell<Page>>;

impl Page {
    /// A window's page view to come (shown once it is there).
    pub fn new() -> Shared {
        Rc::new(RefCell::new(Page {
            controller: null_mut(),
            webview: null_mut(),
            webview12: null_mut(),
            webview11: null_mut(),
            script_id: None,
            script_number: 0,
            script_wanted: false,
            events: Vec::new(),
            bounds: RECT::default(),
            visible: true,
        }))
    }
}

/// Asks the environment for a page view in `parent`; it arrives as `Event::Ready`.
pub fn create_page(env: Unknown, parent: HWND, page: &Shared) {
    let weak = Rc::downgrade(page);
    let h = handler(IID_CONTROLLER_COMPLETED, move |first, controller| {
        let hr = first as u32 as i32;
        let Some(page) = weak.upgrade() else { return S_OK };
        if hr < 0 || controller.is_null() {
            page.borrow_mut().events.push(Event::Failed(format!("the page view could not be made (0x{:08X})", hr as u32)));
            return S_OK;
        }
        add_ref(controller);
        let mut webview: Unknown = null_mut();
        // SAFETY: a live controller; get_CoreWebView2 hands us a reference.
        unsafe { method::<unsafe extern "system" fn(Unknown, *mut Unknown) -> HRESULT>(controller, slot::CTL_GET_WEBVIEW)(controller, &mut webview) };
        let (mut webview12, mut webview11): (Unknown, Unknown) = (null_mut(), null_mut());
        if !webview.is_null() {
            // SAFETY: QueryInterface on a live interface; an older runtime answers with an error
            // (then the status text, or the engine's own right-click menu, stays as it is).
            unsafe {
                let qi = method::<unsafe extern "system" fn(Unknown, *const GUID, *mut Unknown) -> HRESULT>(webview, slot::QUERY_INTERFACE);
                qi(webview, &IID_WEBVIEW_12, &mut webview12);
                qi(webview, &IID_WEBVIEW_11, &mut webview11);
            };
        }
        let (bounds, visible) = {
            let mut p = page.borrow_mut();
            p.controller = controller;
            p.webview = webview;
            p.webview12 = webview12;
            p.webview11 = webview11;
            (p.bounds, p.visible)
        };
        set_bounds(controller, bounds);
        set_visible(controller, visible);
        subscribe_all(&page, webview, webview12);
        subscribe_page_talk(&page, webview, webview11);
        page.borrow_mut().events.push(Event::Ready);
        S_OK
    });
    // SAFETY: a live environment, our window, our handler (the engine takes its own reference).
    let hr = unsafe { method::<unsafe extern "system" fn(Unknown, HWND, Unknown) -> HRESULT>(env, slot::ENV_CREATE_CONTROLLER)(env, parent, h) };
    // SAFETY: our reference, given up.
    unsafe { release(h) };
    if hr < 0 {
        page.borrow_mut().events.push(Event::Failed(format!("the page view was refused (0x{:08X})", hr as u32)));
    }
}

/// The engine's own status line (the link's address in a corner of the page) is switched off: the
/// window's status bar shows it, as Internet Explorer did.
fn subscribe_all(page: &Shared, webview: Unknown, webview12: Unknown) {
    if webview.is_null() {
        return;
    }
    apply_settings(webview, !webview12.is_null());
    let note =|event: fn(Unknown) -> Event| {
        let weak = Rc::downgrade(page);
        move |_sender: usize, args: Unknown| {
            if let Some(p) = weak.upgrade()
                && let Ok(mut p) = p.try_borrow_mut()
            {
                p.events.push(event(args));
            }
            S_OK
        }
    };
    subscribe(
        webview,
        slot::WV_ADD_NAVIGATION_STARTING,
        IID_NAVIGATION_STARTING,
        note(|args| Event::Starting {
            uri: get_string(args, slot::NAV_ARGS_GET_URI).unwrap_or_default(),
            id: get_u64(args, slot::NAV_ARGS_GET_NAVIGATION_ID),
            by_person: get_bool(args, slot::NAV_ARGS_GET_IS_USER_INITIATED),
        }),
    );
    subscribe(webview, slot::WV_ADD_CONTENT_LOADING, IID_CONTENT_LOADING, note(|_| Event::ContentLoading));
    subscribe(webview, slot::WV_ADD_SOURCE_CHANGED, IID_SOURCE_CHANGED, note(|_| Event::SourceChanged));
    subscribe(webview, slot::WV_ADD_HISTORY_CHANGED, IID_HISTORY_CHANGED, note(|_| Event::HistoryChanged));
    subscribe(
        webview,
        slot::WV_ADD_NAVIGATION_COMPLETED,
        IID_NAVIGATION_COMPLETED,
        note(|args| Event::Completed { id: get_u64(args, slot::DONE_ARGS_GET_NAVIGATION_ID), failed: failure_status(args) }),
    );
    subscribe(webview, slot::WV_ADD_TITLE_CHANGED, IID_TITLE_CHANGED, note(|_| Event::TitleChanged));
    subscribe(webview, slot::WV_ADD_WINDOW_CLOSE_REQUESTED, IID_WINDOW_CLOSE_REQUESTED, note(|_| Event::CloseRequested));
    subscribe(webview, slot::WV_ADD_PROCESS_FAILED, IID_PROCESS_FAILED, note(|_| Event::Failed("the web engine stopped".into())));
    // A new window (the review's B1 and B2): one the person did not start is refused (handled, no
    // window); one the person started, to a web address (or a file from a file page), is held (its
    // deferral) until a Bevel95 window's view is made, and handed to the engine as that request's
    // new window (`NewWindowRequest::give`): the engine then goes there by its own rules, and the
    // new page has its opener. Anything else is refused.
    let weak = Rc::downgrade(page);
    subscribe(webview, slot::WV_ADD_NEW_WINDOW_REQUESTED, IID_NEW_WINDOW_REQUESTED, move |sender, args| {
        let handled = || {
            // SAFETY: live event arguments; put_Handled(TRUE): the engine opens no window of its own.
            unsafe { method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(args, slot::NEW_ARGS_PUT_HANDLED)(args, 1) };
        };
        let uri = get_string(args, slot::NEW_ARGS_GET_URI).unwrap_or_default();
        let shown = get_string(sender as Unknown, slot::WV_GET_SOURCE).unwrap_or_default();
        let refused = if !get_bool(args, slot::NEW_ARGS_GET_USER_INITIATED) {
            Some(Refused::PopUp)
        } else if !page_link_allowed(&uri, &shown) {
            Some(Refused::Address)
        } else {
            None
        };
        let event = match refused {
            Some(what) => {
                handled();
                Event::Refused(what)
            }
            None => {
                let mut deferral: Unknown = null_mut();
                // SAFETY: live event arguments; GetDeferral hands us a reference (kept by the
                // request, given back when it is dropped).
                unsafe { method::<unsafe extern "system" fn(Unknown, *mut Unknown) -> HRESULT>(args, slot::NEW_ARGS_GET_DEFERRAL)(args, &mut deferral) };
                add_ref(args);
                Event::NewWindow(NewWindowRequest { args, deferral, given: false })
            }
        };
        match weak.upgrade().as_ref().map(|p| p.try_borrow_mut()) {
            Some(Ok(mut p)) => p.events.push(event),
            // The window is busy or gone: a held request is refused (dropped: handled, no window).
            _ => drop(event),
        }
        S_OK
    });
    if !webview12.is_null() {
        subscribe(webview12, slot::WV12_ADD_STATUS_TEXT_CHANGED, IID_STATUS_TEXT_CHANGED, note(|_| Event::StatusText));
    }
    // Links that would start another program (mailto:, ms-settings:, search-ms:, any custom kind):
    // refused in this pass (the review's R3), said in the status bar. Without ICoreWebView2_18 (an
    // older runtime) the engine's own question stays.
    let mut webview18: Unknown = null_mut();
    // SAFETY: QueryInterface on a live interface; released after subscribing (the engine keeps
    // the handler, not this pointer).
    unsafe {
        method::<unsafe extern "system" fn(Unknown, *const GUID, *mut Unknown) -> HRESULT>(webview, slot::QUERY_INTERFACE)(webview, &IID_WEBVIEW_18, &mut webview18);
    }
    if !webview18.is_null() {
        let weak = Rc::downgrade(page);
        subscribe(webview18, slot::WV18_ADD_LAUNCHING_SCHEME, IID_LAUNCHING_SCHEME, move |_sender, args| {
            // SAFETY: live event arguments; put_Cancel(TRUE): no program is started.
            unsafe { method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(args, slot::SCHEME_ARGS_PUT_CANCEL)(args, 1) };
            if let Some(p) = weak.upgrade()
                && let Ok(mut p) = p.try_borrow_mut()
            {
                p.events.push(Event::Refused(Refused::Program));
            }
            S_OK
        });
        // SAFETY: our QI reference.
        unsafe { release(webview18) };
    }
}

/// The engine's settings, each set on purpose (build-notes.md, round 3, R4):
/// scripts on; web messages on (the scroll report); the engine's own script dialogs (alert,
/// confirm, prompt) on; its status line off (the window's status bar shows the link instead); the
/// developer tools off (F12, Ctrl+Shift+I, Inspect); the engine's context menus on (they must be,
/// for its request for a menu to come; Bevel95's replaces each it can, the engine's stays for
/// audio and video); host objects off (none is added); zoom control on (Ctrl+wheel, Ctrl+plus: the
/// pages draw at the screen's DPI, enlarging stays the person's); the built-in error pages OFF
/// (2026-12-08: the look's own Internet Explorer says a page cannot be reached, `web::error`);
/// password saving off and general autofill off (no store of passwords or form entries);
/// SmartScreen (reputation checking) on: it protects the person and sends the addresses visited to
/// Microsoft for checking.
fn apply_settings(webview: Unknown, status_text: bool) {
    let mut settings: Unknown = null_mut();
    // SAFETY: a live webview; get_Settings and the QIs hand us references, released after use; each
    // put_ takes a BOOL.
    unsafe {
        method::<unsafe extern "system" fn(Unknown, *mut Unknown) -> HRESULT>(webview, slot::WV_GET_SETTINGS)(webview, &mut settings);
        if settings.is_null() {
            return;
        }
        let put = |object: Unknown, slot: usize, on: bool| {
            method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(object, slot)(object, i32::from(on));
        };
        put(settings, slot::SET_PUT_SCRIPT, true);
        put(settings, slot::SET_PUT_WEB_MESSAGE, true);
        put(settings, slot::SET_PUT_SCRIPT_DIALOGS, true);
        // The engine's status line off only where the window can show the text itself (_12).
        put(settings, slot::SET_PUT_STATUS_BAR, !status_text);
        put(settings, slot::SET_PUT_DEV_TOOLS, false);
        put(settings, slot::SET_PUT_CONTEXT_MENUS, true);
        put(settings, slot::SET_PUT_HOST_OBJECTS, false);
        put(settings, slot::SET_PUT_ZOOM, true);
        put(settings, slot::SET_PUT_ERROR_PAGE, false);
        let qi = method::<unsafe extern "system" fn(Unknown, *const GUID, *mut Unknown) -> HRESULT>(settings, slot::QUERY_INTERFACE);
        let mut s4: Unknown = null_mut();
        qi(settings, &IID_SETTINGS_4, &mut s4);
        if !s4.is_null() {
            put(s4, slot::SET4_PUT_PASSWORD_AUTOSAVE, false);
            put(s4, slot::SET4_PUT_GENERAL_AUTOFILL, false);
            release(s4);
        }
        let mut s8: Unknown = null_mut();
        qi(settings, &IID_SETTINGS_8, &mut s8);
        if !s8.is_null() {
            put(s8, slot::SET8_PUT_REPUTATION_CHECKING, true);
            release(s8);
        }
        release(settings);
    }
}

/// A new window the person asked for, held until a Bevel95 window's view can take it. Given to
/// the engine with `give`; dropped without, it is refused (handled, no window). Either way its
/// deferral completes exactly once.
pub struct NewWindowRequest {
    args: Unknown,
    deferral: Unknown,
    given: bool,
}

impl std::fmt::Debug for NewWindowRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewWindowRequest")
    }
}

impl NewWindowRequest {
    /// The new window's view takes the request: the engine goes there by its own rules.
    pub fn give(mut self, page: &Shared) {
        let w = pointers(page).1;
        if !w.is_null() && !self.args.is_null() {
            // SAFETY: live event arguments and a live, not yet navigated webview.
            let hr = unsafe { method::<unsafe extern "system" fn(Unknown, Unknown) -> HRESULT>(self.args, slot::NEW_ARGS_PUT_NEW_WINDOW)(self.args, w) };
            self.given = hr >= 0;
        }
    }
}

impl Drop for NewWindowRequest {
    fn drop(&mut self) {
        if !self.args.is_null() {
            if !self.given {
                // SAFETY: live event arguments held by us: no window of the engine's own.
                unsafe { method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(self.args, slot::NEW_ARGS_PUT_HANDLED)(self.args, 1) };
            }
            if !self.deferral.is_null() {
                call0(self.deferral, slot::DEFERRAL_COMPLETE);
                // SAFETY: the reference GetDeferral gave us.
                unsafe { release(self.deferral) };
            }
            // SAFETY: the reference we took.
            unsafe { release(self.args) };
        }
    }
}

/// The two new ways the page and the program talk: the scroll report of the script the program adds
/// (`ICoreWebView2::add_WebMessageReceived`; only a text message of the report's own form is kept,
/// and all it can do is move the window's scroll bars), and the engine's request for a right-click
/// menu (`ICoreWebView2_11::add_ContextMenuRequested`; without ICoreWebView2_11, an older runtime,
/// the engine's own menu stays).
fn subscribe_page_talk(page: &Shared, webview: Unknown, webview11: Unknown) {
    if webview.is_null() {
        return;
    }
    let weak = Rc::downgrade(page);
    subscribe(webview, slot::WV_ADD_WEB_MESSAGE, IID_WEB_MESSAGE_RECEIVED, move |_sender, args| {
        // TryGetWebMessageAsString fails for anything but text: those are dropped.
        let Some(text) = get_string_short(args, slot::MSG_ARGS_TRY_STRING, 160) else { return S_OK };
        if !text.starts_with("bevel95-scroll ") {
            return S_OK;
        }
        if let Some(p) = weak.upgrade()
            && let Ok(mut p) = p.try_borrow_mut()
        {
            // Only the latest report counts.
            p.events.retain(|e| !matches!(e, Event::Scroll(_)));
            p.events.push(Event::Scroll(text));
        }
        S_OK
    });
    if webview11.is_null() {
        return;
    }
    let weak = Rc::downgrade(page);
    subscribe(webview11, slot::WV11_ADD_CONTEXT_MENU, IID_CONTEXT_MENU_REQUESTED, move |_sender, args| {
        let Some(p) = weak.upgrade() else { return S_OK };
        let mut target: Unknown = null_mut();
        let mut items: Unknown = null_mut();
        let mut deferral: Unknown = null_mut();
        let mut at = windows_sys::Win32::Foundation::POINT::default();
        // SAFETY: live event arguments; each getter hands us a reference, released below (the
        // deferral is kept by the request and given back when it is dropped).
        unsafe {
            method::<unsafe extern "system" fn(Unknown, *mut Unknown) -> HRESULT>(args, slot::CM_ARGS_GET_TARGET)(args, &mut target);
            method::<unsafe extern "system" fn(Unknown, *mut Unknown) -> HRESULT>(args, slot::CM_ARGS_GET_ITEMS)(args, &mut items);
            method::<unsafe extern "system" fn(Unknown, *mut windows_sys::Win32::Foundation::POINT) -> HRESULT>(args, slot::CM_ARGS_GET_LOCATION)(args, &mut at);
        }
        let mut kind = 0i32;
        if !target.is_null() {
            // SAFETY: a live target; get_Kind writes an enum value.
            unsafe { method::<unsafe extern "system" fn(Unknown, *mut i32) -> HRESULT>(target, slot::CM_TARGET_KIND)(target, &mut kind) };
        }
        // Audio and video (kinds 3 and 4): IE 4 and 5 had no menu for them; the engine's own stays.
        if kind == 3 || kind == 4 {
            // SAFETY: the references the getters gave us.
            unsafe {
                for object in [target, items] {
                    if !object.is_null() {
                        release(object);
                    }
                }
            }
            return S_OK;
        }
        let link = get_bool(target, slot::CM_TARGET_HAS_LINK).then(|| get_string(target, slot::CM_TARGET_LINK)).flatten();
        let (editable, selection) = (get_bool(target, slot::CM_TARGET_EDITABLE), get_bool(target, slot::CM_TARGET_HAS_SELECTION));
        let mut commands = Vec::new();
        if !items.is_null() {
            let mut count = 0u32;
            // SAFETY: a live collection; each item fetched is released after reading.
            unsafe {
                method::<unsafe extern "system" fn(Unknown, *mut u32) -> HRESULT>(items, slot::CM_ITEMS_COUNT)(items, &mut count);
                for i in 0..count.min(64) {
                    let mut item: Unknown = null_mut();
                    method::<unsafe extern "system" fn(Unknown, u32, *mut Unknown) -> HRESULT>(items, slot::CM_ITEMS_AT)(items, i, &mut item);
                    if item.is_null() {
                        continue;
                    }
                    let mut id = 0i32;
                    method::<unsafe extern "system" fn(Unknown, *mut i32) -> HRESULT>(item, slot::CM_ITEM_COMMAND)(item, &mut id);
                    if let Some(name) = get_string(item, slot::CM_ITEM_NAME)
                        && get_bool(item, slot::CM_ITEM_ENABLED)
                    {
                        commands.push((name, id));
                    }
                    release(item);
                }
            }
        }
        // SAFETY: live event arguments: the engine shows no menu of its own, and waits for the
        // deferral (the program's menu runs outside this call); references given back.
        unsafe {
            method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(args, slot::CM_ARGS_PUT_HANDLED)(args, 1);
            method::<unsafe extern "system" fn(Unknown, *mut Unknown) -> HRESULT>(args, slot::CM_ARGS_GET_DEFERRAL)(args, &mut deferral);
            for object in [target, items] {
                if !object.is_null() {
                    release(object);
                }
            }
        }
        add_ref(args);
        let request = MenuRequest { args, deferral, picture: kind == 1, editable, link, selection, commands, at: (at.x, at.y) };
        match p.try_borrow_mut() {
            Ok(mut p) => p.events.push(Event::ContextMenu(request)),
            Err(_) => drop(request),
        }
        S_OK
    });
}

/// A handler for a call whose answer is a string or nothing (ExecuteScript's, AddScript's).
fn string_done(iid: GUID, f: impl FnOnce(Option<String>) + 'static) -> Unknown {
    let f = RefCell::new(Some(f));
    handler(iid, move |first, second| {
        let hr = first as u32 as i32;
        if let Some(f) = f.borrow_mut().take() {
            // The string is the engine's (not ours to free): copied here.
            let text = (hr >= 0 && !second.is_null()).then(|| {
                let p = second as *const u16;
                let mut n = 0;
                // SAFETY: a NUL-terminated string the engine passes for this call only.
                unsafe {
                    while *p.add(n) != 0 && n < 4096 {
                        n += 1;
                    }
                    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
                }
            });
            f(text);
        }
        S_OK
    })
}

/// Adds `script` to every document from now on (taking away the one added before).
/// The id of a script added to every document comes later than it may be needed (the review's
/// D2): each add has a number; an id that arrives for an add that is no longer the wanted one (a
/// newer add, or the script switched off meanwhile) is taken away at once.
pub fn add_script(page: &Shared, script: &str) {
    remove_script(page);
    let w = pointers(page).1;
    if w.is_null() {
        return;
    }
    let number = {
        let mut p = page.borrow_mut();
        p.script_number += 1;
        p.script_wanted = true;
        p.script_number
    };
    let weak = Rc::downgrade(page);
    let h = string_done(IID_ADD_SCRIPT_COMPLETED, move |id| {
        let (Some(p), Some(id)) = (weak.upgrade(), id) else { return };
        let stale = match p.try_borrow_mut() {
            Ok(mut page) if page.script_wanted && page.script_number == number => {
                page.script_id = Some(id.clone());
                false
            }
            _ => true,
        };
        if stale {
            remove_script_id(&p, &id);
        }
    });
    let s = wide(script);
    // SAFETY: a live webview, NUL-terminated text, our handler (the engine takes a reference).
    unsafe {
        method::<unsafe extern "system" fn(Unknown, *const u16, Unknown) -> HRESULT>(w, slot::WV_ADD_SCRIPT)(w, s.as_ptr(), h);
        release(h);
    }
}

/// Takes the script added to every document away again (documents shown already keep it).
pub fn remove_script(page: &Shared) {
    let id = {
        let mut p = page.borrow_mut();
        p.script_wanted = false;
        p.script_id.take()
    };
    if let Some(id) = id {
        remove_script_id(page, &id);
    }
}

fn remove_script_id(page: &Shared, id: &str) {
    let w = pointers(page).1;
    if !w.is_null() {
        let id = wide(id);
        // SAFETY: a live webview and a NUL-terminated id it gave us.
        unsafe { method::<unsafe extern "system" fn(Unknown, *const u16) -> HRESULT>(w, slot::WV_REMOVE_SCRIPT)(w, id.as_ptr()) };
    }
}

/// Runs `script` in the page shown now (its answer is not wanted).
pub fn execute_script(page: &Shared, script: &str) {
    let w = pointers(page).1;
    if w.is_null() {
        return;
    }
    let h = string_done(IID_EXECUTE_SCRIPT_COMPLETED, |_| {});
    let s = wide(script);
    // SAFETY: a live webview, NUL-terminated text, our handler (the engine takes a reference).
    unsafe {
        method::<unsafe extern "system" fn(Unknown, *const u16, Unknown) -> HRESULT>(w, slot::WV_EXECUTE_SCRIPT)(w, s.as_ptr(), h);
        release(h);
    }
}

fn set_bounds(controller: Unknown, r: RECT) {
    if controller.is_null() {
        return;
    }
    // SAFETY: a live controller; put_Bounds takes the RECT by value.
    unsafe { method::<unsafe extern "system" fn(Unknown, RECT) -> HRESULT>(controller, slot::CTL_PUT_BOUNDS)(controller, r) };
}

fn set_visible(controller: Unknown, visible: bool) {
    if controller.is_null() {
        return;
    }
    // SAFETY: a live controller.
    unsafe { method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(controller, slot::CTL_PUT_IS_VISIBLE)(controller, i32::from(visible)) };
}

/// What the page view is asked to do (each takes the pointers out first and calls the engine with
/// nothing borrowed: an engine may call a handler back before it returns).
fn pointers(page: &Shared) -> (Unknown, Unknown, Unknown) {
    let p = page.borrow();
    (p.controller, p.webview, p.webview12)
}

pub fn place(page: &Shared, r: RECT) {
    page.borrow_mut().bounds = r;
    set_bounds(pointers(page).0, r);
}

pub fn show(page: &Shared, visible: bool) {
    page.borrow_mut().visible = visible;
    set_visible(pointers(page).0, visible);
}

pub fn moved(page: &Shared) {
    call0(pointers(page).0, slot::CTL_NOTIFY_POSITION);
}

/// The page takes the keyboard (as after Enter in the address bar).
pub fn focus(page: &Shared) {
    let c = pointers(page).0;
    if !c.is_null() {
        // SAFETY: a live controller; reason 0: programmatic.
        unsafe { method::<unsafe extern "system" fn(Unknown, i32) -> HRESULT>(c, slot::CTL_MOVE_FOCUS)(c, 0) };
    }
}

pub fn navigate(page: &Shared, uri: &str) -> bool {
    let w = pointers(page).1;
    if w.is_null() {
        return false;
    }
    let u = wide(uri);
    // SAFETY: a live webview and a NUL-terminated address.
    unsafe { method::<unsafe extern "system" fn(Unknown, *const u16) -> HRESULT>(w, slot::WV_NAVIGATE)(w, u.as_ptr()) >= 0 }
}

pub fn navigate_to_string(page: &Shared, html: &str) -> bool {
    let w = pointers(page).1;
    if w.is_null() {
        return false;
    }
    let h = wide(html);
    // SAFETY: a live webview and NUL-terminated text.
    unsafe { method::<unsafe extern "system" fn(Unknown, *const u16) -> HRESULT>(w, slot::WV_NAVIGATE_TO_STRING)(w, h.as_ptr()) >= 0 }
}

pub fn back(page: &Shared) {
    call0(pointers(page).1, slot::WV_GO_BACK);
}

pub fn forward(page: &Shared) {
    call0(pointers(page).1, slot::WV_GO_FORWARD);
}

pub fn stop(page: &Shared) {
    call0(pointers(page).1, slot::WV_STOP);
}

pub fn reload(page: &Shared) {
    call0(pointers(page).1, slot::WV_RELOAD);
}

pub fn source(page: &Shared) -> Option<String> {
    get_string(pointers(page).1, slot::WV_GET_SOURCE)
}

pub fn title(page: &Shared) -> Option<String> {
    get_string(pointers(page).1, slot::WV_GET_TITLE)
}

pub fn status_text(page: &Shared) -> Option<String> {
    get_string(pointers(page).2, slot::WV12_GET_STATUS_TEXT)
}

pub fn history(page: &Shared) -> (bool, bool) {
    let w = pointers(page).1;
    (get_bool(w, slot::WV_GET_CAN_GO_BACK), get_bool(w, slot::WV_GET_CAN_GO_FORWARD))
}

/// The window is going: the page view closes and every reference is given up.
pub fn close(page: &Shared) {
    let taken = {
        let mut p = page.borrow_mut();
        p.take_all()
    };
    shut(taken);
}

/// The view's references and its waiting events, taken out (the page is empty after).
type Taken = (Unknown, Unknown, Unknown, Unknown, Vec<Event>);

impl Page {
    fn take_all(&mut self) -> Taken {
        let all = (self.controller, self.webview, self.webview12, self.webview11, std::mem::take(&mut self.events));
        self.controller = null_mut();
        self.webview = null_mut();
        self.webview12 = null_mut();
        self.webview11 = null_mut();
        all
    }
}

/// A right-click or a new window still waiting is given back before the view goes; the view
/// closes and every reference is given up. Once only: the page is empty after `take_all`.
fn shut((c, w, w12, w11, events): Taken) {
    drop(events);
    call0(c, slot::CTL_CLOSE);
    for object in [w11, w12, w, c] {
        if !object.is_null() {
            // SAFETY: references we held.
            unsafe { release(object) };
        }
    }
}

/// A window that went without `close` (the review's D1: none is known, but should one) still
/// closes its view and gives everything back.
impl Drop for Page {
    fn drop(&mut self) {
        let taken = self.take_all();
        shut(taken);
    }
}

/// The data folder's name inside Bevel95's data folder (one name for the browser and Setup's
/// Remove: `state_file::WEB_DATA`).
pub const DATA_FOLDER: &str = bevel_winkit::state_file::WEB_DATA;
