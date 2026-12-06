//! Which of File Explorer's windows show the Control Panel or one of its pages (2026-12-05: with
//! grouping on, Windows 11's "Programs and Features" sat among the folder windows). On today's
//! Windows the Control Panel and its pages are File Explorer windows; in 95, 98 and 2000 the
//! Control Panel was a window of its own kind, so its windows get a button of their own
//! (`ClassicWindow::own_group`).
//!
//! A window's title says nothing sound about it (it is in Windows' language, and Explorer can show
//! a full path), so the place is asked of the window's shell view: Windows' list of shell windows
//! (`IShellWindows`), each one's browser (`IShellBrowser`), its active view's folder
//! (`IFolderView::GetFolder`, `IPersistFolder2::GetCurFolder`; for a page that is no folder view,
//! the shell window's own location, `SHGetIDListFromObject`) and that place's desktop-absolute
//! parsing name ("::{26EE0668-...}\8\::{...}"), which `window_icons::is_control_panel_place`
//! judges. Those calls go into Explorer's process, so they are made on a thread of their own,
//! never the bar's: the bar takes the last answer and asks again when a window's title changed
//! (a navigation changes it); the thread posts `WM_PLACES_READ` when an answer changed. Nothing of
//! a title or a place goes into the log, only counts.

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{LazyLock, Mutex, OnceLock};

use bevel_core::window_icons::{ShellPlace, is_control_panel_place};
use bevel_winkit::com::{method, release};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::System::Variant::{VARIANT, VT_I4};
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{SHGetNameFromIDList, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, ShellWindows};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GA_ROOT, GetAncestor, GetWindowTextLengthW, GetWindowTextW, PostMessageW,
};
use windows_sys::core::{GUID, HRESULT};

use crate::log::log;
use crate::util::wide;

/// What the thread last read about one of Explorer's top-level windows: the title it had just
/// before its place was read (so a later navigation, which changes the title, asks again), and
/// that place as its shell view gave it (None: not read).
#[derive(Clone)]
struct Answer {
    title: String,
    place: Option<ShellPlace>,
}

impl Answer {
    fn control_panel(&self) -> bool {
        self.place.as_ref().is_some_and(|p| is_control_panel_place(&p.parsing))
    }
}

#[derive(Default)]
struct State {
    known: HashMap<usize, Answer>,
    /// A read is waiting or running (the next request only marks `again`).
    busy: bool,
    again: bool,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));
static READER: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

/// The place File Explorer's window `hwnd` (class `CabinetWClass`), whose title is now `title`,
/// shows, as its shell view gave it (`window_icons::classify` and `classic_title` decide by it, in
/// any language): the last answer read, when it was read with this very title. Otherwise a new read
/// is asked for, and meanwhile None (the title is the fallback), except that a window last read at
/// the Control Panel keeps that answer until the new one comes (a page opened from another stays on
/// Control Panel's button, as before 2026-12-06). Never waits.
pub fn place_of(hwnd: HWND, title: &str) -> Option<ShellPlace> {
    let Ok(mut state) = STATE.lock() else { return None };
    let known = state.known.get(&(hwnd as usize)).cloned();
    match known {
        Some(a) if a.title == title => a.place,
        other => {
            ask(&mut state);
            other.and_then(|a| a.place).filter(|p| is_control_panel_place(&p.parsing))
        }
    }
}

/// Starts a read on the thread, or marks one more after the running one.
fn ask(state: &mut State) {
    if state.busy {
        state.again = true;
        return;
    }
    let sender = READER.get_or_init(|| {
        let (tx, rx) = channel();
        if std::thread::Builder::new().name("explorer places".into()).spawn(move || reader(rx)).is_err() {
            log("explorer places: the thread could not be started; Control Panel's windows count as folders");
        }
        Mutex::new(tx)
    });
    if sender.lock().is_ok_and(|s| s.send(()).is_ok()) {
        state.busy = true;
    }
}

fn reader(requests: Receiver<()>) {
    let mut logged = false;
    while requests.recv().is_ok() {
        loop {
            // A single-threaded apartment for the read only: IOleWindow::GetWindow is an
            // input-synchronous call, which Explorer refuses from the multithreaded apartment
            // (RPC_E_CANTCALLOUT_ININPUTSYNCCALL, measured); left at once, so the waiting thread
            // is in no apartment that would want its messages pumped.
            // SAFETY: plain calls, paired on this thread.
            let read = unsafe {
                let ok = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;
                let read = read_all();
                if ok {
                    CoUninitialize();
                }
                read
            };
            let changed = {
                let Ok(mut state) = STATE.lock() else { return };
                // Only an answer that changed matters: a window not known yet counts as a folder.
                let was = |h: &usize| state.known.get(h).and_then(|k| k.place.clone());
                let changed = read.iter().any(|(h, a)| was(h) != a.place);
                state.known = read;
                if !logged {
                    let control = state.known.values().filter(|a| a.control_panel()).count();
                    log(&format!("explorer places: first read, {} windows, {control} of them Control Panel's", state.known.len()));
                    logged = true;
                }
                if state.again {
                    state.again = false;
                    None
                } else {
                    state.busy = false;
                    Some(changed)
                }
            };
            match changed {
                None => continue,
                Some(true) => tell_bar(),
                Some(false) => {}
            }
            break;
        }
    }
}

/// Has the bar read its windows again (only reads and paints).
fn tell_bar() {
    let bar = crate::bar::BAR_HWND.load(Ordering::SeqCst) as HWND;
    if !bar.is_null() {
        // SAFETY: posting to the bar's window from any thread; it may be gone (then it fails).
        unsafe { PostMessageW(bar, crate::bar::WM_PLACES_READ, 0, 0) };
    }
}

fn title_of(hwnd: HWND) -> String {
    // SAFETY: the buffer is sized to the length Windows reported, plus the terminator.
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n.min(len)])
    }
}

/// Every top-level File Explorer window now, with its answer: those Windows' list of shell windows
/// has, by their active view's place; the others (none, normally) as folders.
fn read_all() -> HashMap<usize, Answer> {
    let mut read: HashMap<usize, Answer> = HashMap::new();
    let class = wide("CabinetWClass");
    let mut hwnd: HWND = null_mut();
    loop {
        // SAFETY: plain call with a valid class name; the windows are only read.
        hwnd = unsafe { FindWindowExW(null_mut(), hwnd, class.as_ptr(), std::ptr::null()) };
        if hwnd.is_null() {
            break;
        }
        // The title first: a navigation after it changes the title, so the bar asks again.
        read.insert(hwnd as usize, Answer { title: title_of(hwnd), place: None });
    }
    for (top, place) in shown_places() {
        if let Some(answer) = read.get_mut(&top) {
            answer.place = Some(place);
        }
    }
    read
}

type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type GetCount = unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT;
type Item = unsafe extern "system" fn(*mut c_void, VARIANT, *mut *mut c_void) -> HRESULT;
type QueryService = unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type GetWindow = unsafe extern "system" fn(*mut c_void, *mut HWND) -> HRESULT;
type QueryActiveShellView = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
type GetFolder = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type GetCurFolder = unsafe extern "system" fn(*mut c_void, *mut *mut ITEMIDLIST) -> HRESULT;

const IID_SHELL_WINDOWS: GUID = GUID::from_u128(0x85cb6900_4d95_11cf_960c_0080c7f4ee85);
const IID_SERVICE_PROVIDER: GUID = GUID::from_u128(0x6d5140c1_7436_11ce_8034_00aa006009fa);
const SID_TOP_LEVEL_BROWSER: GUID = GUID::from_u128(0x4c96be40_915c_11cf_99d3_00aa004ae837);
const IID_SHELL_BROWSER: GUID = GUID::from_u128(0x000214e2_0000_0000_c000_000000000046);
const IID_FOLDER_VIEW: GUID = GUID::from_u128(0xcde725b0_ccc9_4519_917e_325d72fab4ce);
const IID_PERSIST_FOLDER2: GUID = GUID::from_u128(0x1ac3d9f0_175c_11d1_95be_00609797ea4f);

/// IShellWindows: IUnknown's 3 and IDispatch's 4, then get_Count, Item.
const GET_COUNT: usize = 7;
const ITEM: usize = 8;
/// IServiceProvider::QueryService, after IUnknown's 3.
const QUERY_SERVICE: usize = 3;
/// IShellBrowser: IOleWindow::GetWindow is the first after IUnknown's; QueryActiveShellView the
/// 13th of its own (InsertMenusSB .. SendControlMsg before it).
const GET_WINDOW: usize = 3;
const QUERY_ACTIVE_SHELL_VIEW: usize = 15;
/// IFolderView::GetFolder: after GetCurrentViewMode and SetCurrentViewMode.
const GET_FOLDER: usize = 5;
/// IPersistFolder2::GetCurFolder: after IPersist::GetClassID and IPersistFolder::Initialize.
const GET_CUR_FOLDER: usize = 5;

/// The place each shown shell view of Explorer's windows is at: (its top-level window, the
/// place's desktop-absolute parsing name). With Windows 11's tabs a window has a view per tab;
/// only the tab in front counts (its title is the window's).
fn shown_places() -> Vec<(usize, ShellPlace)> {
    let mut found = Vec::new();
    let mut windows: *mut c_void = null_mut();
    // SAFETY: CoCreateInstance with valid GUIDs; every method through the interfaces' documented
    // places with valid out-pointers; every reference obtained is released and every item list
    // and name the shell hands out is freed.
    unsafe {
        if CoCreateInstance(&ShellWindows, null_mut(), CLSCTX_ALL, &IID_SHELL_WINDOWS, &mut windows) < 0 || windows.is_null() {
            return found;
        }
        let mut count = 0i32;
        if method::<GetCount>(windows, GET_COUNT)(windows, &mut count) < 0 {
            count = 0;
        }
        for i in 0..count.clamp(0, 1000) {
            let mut index = VARIANT::default();
            index.Anonymous.Anonymous.vt = VT_I4;
            index.Anonymous.Anonymous.Anonymous.lVal = i;
            let mut item: *mut c_void = null_mut();
            let hr = method::<Item>(windows, ITEM)(windows, index, &mut item);
            if hr != 0 || item.is_null() {
                continue;
            }
            if let Some(place) = view_place(item) {
                found.push(place);
            }
            release(item);
        }
        release(windows);
    }
    found
}

/// # Safety
/// `item` is a live reference to one of `IShellWindows`' items.
unsafe fn view_place(item: *mut c_void) -> Option<(usize, ShellPlace)> {
    // SAFETY: as in `shown_places`.
    unsafe {
        let mut provider: *mut c_void = null_mut();
        if method::<QueryInterface>(item, 0)(item, &IID_SERVICE_PROVIDER, &mut provider) < 0 || provider.is_null() {
            return None;
        }
        let mut browser: *mut c_void = null_mut();
        let hr = method::<QueryService>(provider, QUERY_SERVICE)(provider, &SID_TOP_LEVEL_BROWSER, &IID_SHELL_BROWSER, &mut browser);
        release(provider);
        if hr < 0 || browser.is_null() {
            WAYS.lock().map(|mut w| w.3 += 1).ok();
            return None;
        }
        let mut found = None;
        let mut view_window: HWND = null_mut();
        let hr = method::<GetWindow>(browser, GET_WINDOW)(browser, &mut view_window);
        if hr >= 0 && !view_window.is_null() {
            let top = GetAncestor(view_window, GA_ROOT);
            if !top.is_null() && in_front(top, view_window) {
                // The view's folder; a page that is no folder view (System, Network and Sharing
                // Center and others, drawn by Windows' DirectUI) answers no IFolderView: then the
                // shell window's own location (`location_of`; the review of 2026-12-06, finding 11).
                found = match browser_place(browser) {
                    Some(place) => {
                        WAYS.lock().map(|mut w| w.0 += 1).ok();
                        Some(place)
                    }
                    None => {
                        let other = location_of(item);
                        WAYS.lock().map(|mut w| if other.is_some() { w.1 += 1 } else { w.2 += 1 }).ok();
                        other
                    }
                }
                .map(|place| (top as usize, place));
            } else {
                WAYS.lock().map(|mut w| w.4 += 1).ok();
            }
        }
        release(browser);
        found
    }
}

/// How the places of the readings were found: (by the view's folder, by the window's own location,
/// not at all, a shell window without a browser, a view not in front: a tab behind). Counts only,
/// for the ignored test.
static WAYS: Mutex<(usize, usize, usize, usize, usize)> = Mutex::new((0, 0, 0, 0, 0));

/// The place a shell window shows, from the window object itself (`SHGetIDListFromObject`: the
/// browser's `IPersistIDList`, the location it navigated to, whatever kind of page it shows).
///
/// # Safety
/// `item` is a live reference to one of `IShellWindows`' items.
unsafe fn location_of(item: *mut c_void) -> Option<ShellPlace> {
    // SAFETY: as in `shown_places`; the item list is freed.
    unsafe {
        let mut list: *mut ITEMIDLIST = null_mut();
        if windows_sys::Win32::UI::Shell::SHGetIDListFromObject(item, &mut list) < 0 || list.is_null() {
            return None;
        }
        let place = place_of_list(list);
        CoTaskMemFree(list as *const c_void);
        place
    }
}

/// Whether the view window `view` (a tab's window, or the top-level window itself) is the one
/// shown in `top`: Windows 11 keeps a window per tab, the one in front first among them.
fn in_front(top: HWND, view: HWND) -> bool {
    if view == top {
        return true;
    }
    let class = wide("ShellTabWindowClass");
    // SAFETY: plain call with a valid class name; only read.
    let first = unsafe { FindWindowExW(top, null_mut(), class.as_ptr(), std::ptr::null()) };
    first.is_null() || first == view
}

/// # Safety
/// `browser` is a live `IShellBrowser`.
unsafe fn browser_place(browser: *mut c_void) -> Option<ShellPlace> {
    // SAFETY: as in `shown_places`.
    unsafe {
        let mut view: *mut c_void = null_mut();
        let hr = method::<QueryActiveShellView>(browser, QUERY_ACTIVE_SHELL_VIEW)(browser, &mut view);
        if hr < 0 || view.is_null() {
            return None;
        }
        let mut found = None;
        let mut folder_view: *mut c_void = null_mut();
        let hr = method::<QueryInterface>(view, 0)(view, &IID_FOLDER_VIEW, &mut folder_view);
        if hr >= 0 && !folder_view.is_null() {
            let mut persist: *mut c_void = null_mut();
            let hr = method::<GetFolder>(folder_view, GET_FOLDER)(folder_view, &IID_PERSIST_FOLDER2, &mut persist);
            if hr >= 0 && !persist.is_null() {
                let mut list: *mut ITEMIDLIST = null_mut();
                let hr = method::<GetCurFolder>(persist, GET_CUR_FOLDER)(persist, &mut list);
                if hr >= 0 && !list.is_null() {
                    found = place_of_list(list);
                    CoTaskMemFree(list as *const c_void);
                }
                release(persist);
            }
            release(folder_view);
        }
        release(view);
        found
    }
}

/// A place's parsing name and the name Explorer shows for it (none when the parsing name cannot be had).
///
/// # Safety
/// `list` is a live absolute item list.
unsafe fn place_of_list(list: *const ITEMIDLIST) -> Option<ShellPlace> {
    // SAFETY: as the caller promises.
    unsafe {
        let parsing = name_of(list, SIGDN_DESKTOPABSOLUTEPARSING)?;
        let display = name_of(list, SIGDN_NORMALDISPLAY).unwrap_or_default();
        Some(ShellPlace { parsing, display })
    }
}

/// # Safety
/// `list` is a live absolute item list.
unsafe fn name_of(list: *const ITEMIDLIST, kind: SIGDN) -> Option<String> {
    let mut text: windows_sys::core::PWSTR = null_mut();
    // SAFETY: a valid item list and out-pointer; the name is freed with the COM allocator.
    unsafe {
        if SHGetNameFromIDList(list, kind, &mut text) != 0 || text.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        CoTaskMemFree(text as *const c_void);
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    /// On this PC (ignored): for the test's own Explorer windows only (their handles in
    /// `BEVEL95_OWN_WINDOWS`, separated by commas), the kind and the button text the title alone
    /// gives (the way before 2026-12-06, the Control Panel by the view) beside what the view gives
    /// now. Prints counts per kind and how many texts are equal, never a title.
    #[test]
    #[ignore = "reads the test's own Explorer windows on the PC it runs on (counts only)"]
    fn the_views_place_classifies_as_the_title_did_in_english() {
        use bevel_core::window_icons::{Places, classic_title, classify};
        let own: Vec<usize> = std::env::var("BEVEL95_OWN_WINDOWS").unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
        assert!(!own.is_empty(), "BEVEL95_OWN_WINDOWS names the test's windows");
        // SAFETY: plain call (as the reader does it).
        unsafe { super::CoInitializeEx(std::ptr::null(), super::COINIT_APARTMENTTHREADED as u32) };
        let all = super::read_all();
        let places: &Places = crate::window_list::places_for_tests();
        let (mut before, mut after) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
        let (mut same_text, mut read) = (0, 0);
        for h in &own {
            let Some(a) = all.get(h) else { continue };
            read += usize::from(a.place.is_some());
            let cp = a.place.clone().filter(|p| super::is_control_panel_place(&p.parsing));
            let old = classify("explorer.exe", "CabinetWClass", &a.title, places, cp.as_ref());
            let new = classify("explorer.exe", "CabinetWClass", &a.title, places, a.place.as_ref());
            *before.entry(format!("{old:?}")).or_insert(0) += 1;
            *after.entry(format!("{new:?}")).or_insert(0) += 1;
            if classic_title("explorer.exe", "CabinetWClass", &a.title, places, cp.as_ref()) == classic_title("explorer.exe", "CabinetWClass", &a.title, places, a.place.as_ref()) {
                same_text += 1;
            }
        }
        println!("own windows {}, places read {read}; by the title: {before:?}; by the view: {after:?}; equal button texts {same_text}", own.len());
        assert_eq!(before, after);
        assert_eq!(same_text, own.len());
    }

    /// On this PC (ignored: it reads the person's open Explorer windows, counts only): every view
    /// in front gives a place, and the Control Panel's are told apart.
    #[test]
    #[ignore = "reads the open Explorer windows of the PC it runs on (counts only)"]
    fn reads_the_places_of_explorers_windows() {
        // SAFETY: plain call (as the reader does it).
        unsafe { super::CoInitializeEx(std::ptr::null(), super::COINIT_APARTMENTTHREADED as u32) };
        *super::WAYS.lock().unwrap() = (0, 0, 0, 0, 0);
        let views = super::shown_places();
        let (by_view, by_location, none, no_browser, behind) = *super::WAYS.lock().unwrap();
        let all = super::read_all();
        let control = all.values().filter(|a| a.control_panel()).count();
        let tops: std::collections::HashSet<usize> = views.iter().map(|(t, _)| *t).collect();
        // What kind the windows without a view are (no title is read): shown, minimized, cloaked
        // (Windows keeps Explorer windows ready, out of sight).
        for k in all.keys().filter(|k| !tops.contains(k)) {
            let h = *k as super::HWND;
            let mut cloaked = 0u32;
            // SAFETY: plain queries of a window; a cloak state of 4 bytes.
            let (shown, small) = unsafe {
                windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows_sys::Win32::Graphics::Dwm::DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
                (windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(h) != 0, windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(h) != 0)
            };
            println!("a window with no view read: shown {shown}, minimized {small}, cloaked {cloaked}");
        }
        println!(
            "explorer windows {}, views in front with a place {} (by the view's folder {by_view}, by the window's location {by_location}, none {none}; shell windows without a browser {no_browser}, views behind {behind}; windows with no view read {}), control panel {control}",
            all.len(),
            views.len(),
            all.keys().filter(|k| !tops.contains(k)).count()
        );
    }
}
