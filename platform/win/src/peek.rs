//! Aero Peek (Windows 7's style under Aero): the pointer resting on a window's preview shows that
//! window alone over the desktop; resting on the bar's Show desktop button shows the desktop; the
//! others leave glass sheets (`bevel_core::seven::peek`), and each change fades in 200 ms.
//!
//! DWM's own peek (dwmapi's ordinal 113, Explorer's) is not used: on Windows 11 it hides every
//! window at once, ours with them whatever DWMWA_EXCLUDED_FROM_PEEK says (2026-12-10, the owner's
//! log: our windows were there and never seen). So the peek is ours: one opaque window covering the
//! windows it hides, holding the desktop read without them through the magnifier and the sheets
//! drawn over it, under the window peeked at (left itself) or over every window for the desktop;
//! and for each change the screen read as it was into a picture window over everything but the
//! bar and the previews, then faded away.
//! shortcut: the peek covers the bar's monitor; windows on another monitor stay. Upgrade with a
//! picture and a sheets window per monitor.
//! shortcut: other programs' topmost windows stay over a window's peek (our cover lies under the
//! window peeked at). Upgrade by covering them in a second window.
//! shortcut: the sheets are drawn when the peek comes or moves; a window moved or closed during
//! the peek keeps its sheet until then. Upgrade by drawing them again on Windows' window events.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::seven::peek::{self as look, Sheet};
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_EXCLUDED_FROM_PEEK, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, EnumWindows, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetTopWindow, GetWindow, GetWindowLongPtrW,
    HWND_TOPMOST, GetWindowRect, IsIconic, IsWindow, IsZoomed, IsWindowVisible, KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, WS_DLGFRAME, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME,
};

use crate::log::{log, log_win32};
use crate::util::wide;
use crate::window_list;

/// What the pointer rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A window's preview: that window.
    Window(HWND),
    /// The Show desktop button.
    Desktop,
}

/// How long the pointer rests before the peek (the VM's films at 100%, about 23 ms a frame: the
/// other windows began to go 300 ms after it came onto a preview, 580 ms onto Show desktop).
const WINDOW_AFTER_MS: u32 = 300;
const DESKTOP_AFTER_MS: u32 = 580;

struct State {
    /// The target waiting for its timer, the one shown.
    pending: Option<Target>,
    shown: Option<Target>,
    timer: usize,
    /// Our windows every peek leaves in sight.
    kept: Vec<HWND>,
    /// The screen as it was, fading; the sheets. Made at the first peek, kept.
    picture: HWND,
    sheets: HWND,
    /// Where both stand (the bar's monitor), when the fade began.
    area: Rect,
    began: Option<Instant>,
    /// What the peek waited for will show, made during the wait.
    ready: Option<Ready>,
}

/// A peek at `t` made ahead: the screen before, the cover (the desktop and the sheets), its
/// sheets' count, and the windows it covers with their frames and the active one (made again at
/// the peek if they changed).
struct Ready {
    t: Target,
    area: Rect,
    key: Key,
    before: Framebuffer,
    cover: Framebuffer,
    sheets: usize,
}

type Key = (Vec<(HWND, Option<Rect>)>, HWND);

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            pending: None,
            shown: None,
            timer: 0,
            kept: Vec::new(),
            picture: null_mut(),
            sheets: null_mut(),
            area: Rect::new(0, 0, 0, 0),
            began: None,
            ready: None,
        })
    };
}

/// Keeps `hwnd` (one of ours) in sight through every peek.
pub fn keep(hwnd: HWND) {
    let yes: i32 = 1;
    // SAFETY: our own window and a sized value.
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_EXCLUDED_FROM_PEEK as u32, (&yes as *const i32).cast(), 4) };
    STATE.with_borrow_mut(|s| {
        // SAFETY: a plain query on any handle.
        s.kept.retain(|&w| unsafe { IsWindow(w) } != 0 && w != hwnd);
        s.kept.push(hwnd);
    });
}

/// The pointer rests on `t` from now: its peek after the wait, at once while another shows.
pub fn rest(t: Target) {
    let peeking = STATE.with_borrow_mut(|s| {
        if s.pending == Some(t) || s.shown == Some(t) {
            return None;
        }
        stop(s);
        Some(s.shown.is_some())
    });
    match peeking {
        Some(true) => show(t),
        Some(false) => {
            // Our windows made and shown (see-through) during the wait, not at the peek's instant.
            window(true);
            window(false);
            // The peek made ahead after the bar's repaint (a timer comes after WM_PAINT).
            // SAFETY: a timer of this thread, which pumps messages; `prepare` is its procedure.
            unsafe { SetTimer(null_mut(), 0, 1, Some(prepare)) };
            let ms = if t == Target::Desktop { DESKTOP_AFTER_MS } else { WINDOW_AFTER_MS };
            // SAFETY: a timer of this thread, which pumps messages; `fire` is its procedure.
            let timer = unsafe { SetTimer(null_mut(), 0, ms, Some(fire)) };
            STATE.with_borrow_mut(|s| {
                s.pending = Some(t);
                s.timer = timer;
            });
        }
        None => {}
    }
}

/// The pointer left the Show desktop button (`desktop`) or the previews: their peek ends, or is
/// no longer waited for.
pub fn leave(desktop: bool) {
    let ours = |t: Option<Target>| t.is_some_and(|t| (t == Target::Desktop) == desktop);
    if STATE.with_borrow(|s| ours(s.pending) || ours(s.shown)) {
        end();
    }
}

/// Every peek ends (a press, the previews gone): the windows fade back.
pub fn end() {
    let (shown, area, sheets) = STATE.with_borrow_mut(|s| {
        stop(s);
        s.ready = None;
        (s.shown.take(), s.area, s.sheets)
    });
    if shown.is_none() {
        return;
    }
    let frozen = freeze(area);
    log(&format!("Aero Peek: ends, screen read {frozen}"));
    if frozen {
        raise(STATE.with_borrow(|s| s.picture));
    }
    clear(sheets);
    if frozen {
        fade();
    }
}

/// Every peek ends at once (the bar's exit).
pub fn end_now() {
    let (picture, sheets) = STATE.with_borrow_mut(|s| {
        stop(s);
        stop_fade(s);
        s.shown = None;
        (s.picture, s.sheets)
    });
    // SAFETY: our own windows (null ones are refused harmlessly).
    unsafe {
        ShowWindow(picture, SW_HIDE);
        ShowWindow(sheets, SW_HIDE);
    }
}

fn stop(s: &mut State) {
    s.pending = None;
    if s.timer != 0 {
        // SAFETY: a timer of this thread's.
        unsafe { KillTimer(null_mut(), s.timer) };
        s.timer = 0;
    }
}

unsafe extern "system" fn fire(_: HWND, _: u32, _: usize, _: u32) {
    let t = STATE.with_borrow_mut(|s| {
        let t = s.pending;
        stop(s);
        t
    });
    if let Some(t) = t {
        show(t);
    }
}

unsafe extern "system" fn prepare(_: HWND, _: u32, id: usize, _: u32) {
    // SAFETY: this one-shot timer of this thread's.
    unsafe { KillTimer(null_mut(), id) };
    let Some(t) = STATE.with_borrow(|s| s.pending) else { return };
    let ready = make(t);
    STATE.with_borrow_mut(|s| s.ready = ready);
}

/// The peek shows `t`, coming or moving from another target: the screen fades from how it was.
fn show(t: Target) {
    let began = Instant::now();
    let area = monitor_of(bar());
    let ahead = STATE.with_borrow_mut(|s| s.ready.take()).filter(|r| r.t == t && r.area == area && r.key == key_of(t));
    let made_ahead = ahead.is_some();
    let ready = ahead.or_else(|| make(t));
    let (picture, cover) = (window(true), window(false));
    let shown = match ready {
        Some(r) if crate::layered::present(picture, area, &r.before, &vec![255; r.before.pixels.len()])
            && crate::layered::present(cover, area, &r.cover, &vec![255; r.cover.pixels.len()]) =>
        {
            match t {
                Target::Desktop => raise(cover),
                // SAFETY: our own window, put under another program's.
                Target::Window(w) => unsafe {
                    SetWindowPos(cover, w, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    ShowWindow(cover, SW_SHOWNOACTIVATE);
                },
            }
            raise(picture);
            Some(r.sheets)
        }
        _ => None,
    };
    log(&format!(
        "Aero Peek: {} on {area:?}: {}, made ahead {made_ahead}, {} ms",
        if t == Target::Desktop { "the desktop" } else { "a window" },
        shown.map_or("the screen could not be read".to_string(), |n| format!("{n} sheet(s)")),
        began.elapsed().as_millis()
    ));
    let Some(_) = shown else { return };
    STATE.with_borrow_mut(|s| {
        s.shown = Some(t);
        s.area = area;
    });
    fade();
}

fn bar() -> HWND {
    crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND
}

/// The bar's monitor, in screen pixels.
fn monitor_of(bar: HWND) -> Rect {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a plain query and a sized out-buffer.
    unsafe { GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut info) };
    let r = info.rcMonitor;
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// One of our two windows, made at the first use (null if Windows refused): see-through to the
/// pointer, never activated, kept through every peek.
fn window(picture: bool) -> HWND {
    let hwnd = STATE.with_borrow(|s| if picture { s.picture } else { s.sheets });
    if !hwnd.is_null() {
        return hwnd;
    }
    let class = wide("Static");
    // SAFETY: a window of a system class.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(Aero Peek)");
        return hwnd;
    }
    // Shown at once, wholly see-through (the pointer passes), and never hidden after: DWM's peek
    // hid them when they were made or shown at the peek's instant (2026-12-10, Windows 11), where
    // the previews, made like this and shown long before, stay.
    clear(hwnd);
    // SAFETY: our own window.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    keep(hwnd);
    STATE.with_borrow_mut(|s| if picture { s.picture = hwnd } else { s.sheets = hwnd });
    hwnd
}

/// The screen's `area` as it shows now (a fade still going included) into the picture window,
/// opaque, not yet shown. False if it could not be read: the change then shows at once.
fn freeze(area: Rect) -> bool {
    if area.w <= 0 || area.h <= 0 {
        return false;
    }
    let Some(now) = crate::glass::screen(area) else { return false };
    let picture = window(true);
    !picture.is_null() && crate::layered::present(picture, area, &now, &vec![255; (area.w * area.h) as usize])
}

/// Puts our window `hwnd` just under our lowest window kept in sight in front of every other (the
/// bar, the previews) and shows it.
fn raise(hwnd: HWND) {
    let (kept, picture, sheets) = STATE.with_borrow(|s| (s.kept.clone(), s.picture, s.sheets));
    let mut under = null_mut();
    // SAFETY: plain walks of Windows' order.
    unsafe {
        let mut w = GetTopWindow(null_mut());
        while !w.is_null() {
            if kept.contains(&w)
                && w != picture
                && w != sheets
                && IsWindowVisible(w) != 0
                && GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
            {
                under = w;
            }
            w = GetWindow(w, GW_HWNDNEXT);
        }
    }
    // SAFETY: our own window.
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if !under.is_null() {
            SetWindowPos(hwnd, under, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    // Again once shown: a window never shown may not keep it (unverified on Windows 11).
    keep(hwnd);
}

/// The windows a peek at `t` covers with their frames, and the active window.
fn key_of(t: Target) -> Key {
    let shown = match t {
        Target::Window(w) => w,
        Target::Desktop => null_mut(),
    };
    let kept = STATE.with_borrow(|s| s.kept.clone());
    (hidden_windows(shown, &kept).into_iter().map(|w| (w, frame_of(w))).collect(), window_list::foreground())
}

/// A peek at `t` on the bar's monitor made in memory: the screen as it shows now, and the cover of
/// every window the peek hides, the desktop read without them with their sheets over it (shown
/// over every window for the desktop, just under the window peeked at, which stays itself). None
/// if the screen could not be read.
fn make(t: Target) -> Option<Ready> {
    let area = monitor_of(bar());
    let (picture, cover) = (window(true), window(false));
    if picture.is_null() || cover.is_null() || area.w <= 0 || area.h <= 0 {
        return None;
    }
    let key = key_of(t);
    let before = crate::glass::screen(area)?;
    let shown = match t {
        Target::Window(w) => Some(w),
        Target::Desktop => None,
    };
    let out: Vec<HWND> = key.0.iter().map(|k| k.0).chain(shown).chain([picture, cover]).collect();
    let Some(mut desktop) = crate::glass::screen_without(area, &out) else {
        log(&format!("Aero Peek: the desktop could not be read ({} window(s) left out)", out.len()));
        return None;
    };
    // A check: inside a covered window the desktop read must differ from the screen.
    let same = key.0.iter().filter_map(|k| k.1).find(|r| r.w > 8 && r.h > 8).map(|r| {
        (1..8).all(|k| {
            let (x, y) = (r.x + r.w * k / 8 - area.x, r.y + r.h * k / 8 - area.y);
            !(0..area.w).contains(&x) || !(0..area.h).contains(&y) || desktop.get(x, y) == before.get(x, y)
        })
    });
    log(&format!(
        "Aero Peek: desktop read with {} window(s) left out{}",
        out.len(),
        if same == Some(true) { ": it still shows the windows" } else { "" }
    ));
    let sheets: Vec<Sheet> =
        key.0.iter().filter(|k| framed(k.0)).filter_map(|&(w, rect)| rect.map(|rect| Sheet { rect, active: w == key.1, maximized: is_zoomed(w) })).collect();
    let names: Vec<String> = key.0.iter().filter(|k| framed(k.0)).map(|k| window_list::class_name(k.0)).collect();
    log(&format!("Aero Peek: sheets {:?} of {names:?}", sheets.iter().map(|s| (s.rect, s.active)).collect::<Vec<_>>()));
    let (over_black, coverage) = look::paint(area, area, &sheets);
    for ((d, &p), &a) in desktop.pixels.iter_mut().zip(&over_black.pixels).zip(&coverage) {
        let ch = |k: u32| (p >> k & 255) + ((*d >> k & 255) * (255 - u32::from(a)) + 127) / 255;
        *d = 0xFF00_0000 | ch(16).min(255) << 16 | ch(8).min(255) << 8 | ch(0).min(255);
    }
    Some(Ready { t, area, key, before, cover: desktop, sheets: sheets.len() })
}

fn is_zoomed(w: HWND) -> bool {
    // SAFETY: a plain query on any handle.
    unsafe { IsZoomed(w) != 0 }
}

/// Where a window's frame shows, in screen pixels: a maximized window's whole window, partly off
/// the screen, as Windows 7 placed its sheet (Windows 11's frame bounds stop at the screen).
fn frame_of(w: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    if is_zoomed(w) {
        // SAFETY: a plain query, a sized out-buffer.
        return (unsafe { GetWindowRect(w, &mut r) } != 0 && r.right > r.left && r.bottom > r.top)
            .then(|| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
    }
    // SAFETY: a plain query on another program's window, a sized out-buffer.
    let ok = unsafe {
        DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32)
    } >= 0;
    (ok && r.right > r.left && r.bottom > r.top).then(|| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
}

/// The windows a peek at `shown` (null: the desktop) hides, the back one first: shown, not
/// minimized nor cloaked, not ours kept in sight, not the desktop.
fn hidden_windows(shown: HWND, kept: &[HWND]) -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the &mut Vec<HWND> given to EnumWindows below.
        unsafe { (*(lparam as *mut Vec<HWND>)).push(hwnd) };
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes into the Vec passed through `lparam`, which outlives the call.
    unsafe { EnumWindows(Some(collect), &mut all as *mut Vec<HWND> as LPARAM) };
    all.into_iter()
        .rev()
        .filter(|&w| {
            // SAFETY: plain queries that accept any handle.
            let (seen, ex) = unsafe { (IsWindowVisible(w) != 0 && IsIconic(w) == 0, GetWindowLongPtrW(w, GWL_EXSTYLE) as u32) };
            seen && w != shown
                && ex & WS_EX_TRANSPARENT == 0
                && !kept.contains(&w)
                && !window_list::is_cloaked(w)
                && !matches!(window_list::class_name(w).as_str(), "Progman" | "WorkerW")
        })
        .collect()
}

/// Whether Windows 7 left a sheet for `w`: framed (a caption or a sizing border; none for a
/// borderless window), not a tool window (none either).
fn framed(w: HWND) -> bool {
    // SAFETY: plain queries that accept any handle.
    let (style, ex) = unsafe { (GetWindowLongPtrW(w, GWL_STYLE) as u32, GetWindowLongPtrW(w, GWL_EXSTYLE) as u32) };
    style & (WS_DLGFRAME | WS_THICKFRAME) != 0 && ex & WS_EX_TOOLWINDOW == 0
}

/// The picture fades away from now (`look::fading`), a fade still going started again.
fn fade() {
    STATE.with_borrow_mut(|s| {
        s.began = Some(Instant::now());
        crate::frame::start(crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND, crate::bar::PEEK_FADE);
    });
}

fn stop_fade(s: &mut State) {
    s.began = None;
    crate::frame::stop(crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND, crate::bar::PEEK_FADE);
}

/// One frame of the fade (the frame clock's step on the bar: `bar::PEEK_FADE`).
pub fn fade_step() {
    let (picture, ms) = STATE.with_borrow(|s| (s.picture, s.began.map(|b| b.elapsed().as_millis().min(10_000) as u32)));
    let alpha = ms.map_or(0, look::fading);
    crate::layered::fade(picture, alpha);
    if alpha == 0 {
        STATE.with_borrow_mut(stop_fade);
        clear(picture);
    }
}

/// Our window `hwnd` left shown as one see-through pixel: nothing to see or catch the pointer.
fn clear(hwnd: HWND) {
    crate::layered::present(hwnd, Rect::new(0, 0, 1, 1), &bevel_core::fb::Framebuffer::new(1, 1, 0xFF00_0000), &[0]);
}
