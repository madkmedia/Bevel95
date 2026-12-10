//! Aero's glass behind the bar (the 7 style's Aero look): the screen behind the bar, blurred and
//! coloured as Windows 7's DWM did (`bevel_core::seven::glass`), its reflection over it.
//!
//! The screen is read through Windows' magnifier with the bar left out of the magnifier's own
//! picture (`MagSetWindowFilterList`): the bar stays in screen captures, where it must, for a
//! screen that reaches its person through one (a remote desktop's stream, a virtual machine's
//! window); kept out of them the bar vanished there (the owner, 2026-12-08).
//!
//! The bar's glass is kept on a thread of its own (`watch`): a read at the bar's size takes about
//! 13 ms (2,580×47 on the owner's PC, 2026-12-10: mostly waiting, 1 to 4 ms of processor) and its
//! blur 3 to 4 ms more, which on the bar's thread held every animation back by a frame or two
//! whenever the screen behind changed. The thread reads every 100 ms while the screen behind stays
//! still and at a 60 Hz screen's pace (one read every 16.7 ms at most) while it moves, and has
//! the bar painted when the glass changed, as Windows 7's DWM followed what was behind.
//! shortcut: Bevel95's own windows by the bar (a tooltip, the Start menu) are blurred into its top
//! rows, where Windows 7 left windows above the bar out; upgrade by leaving them out too.

use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock, mpsc};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::seven::glass::{self, Colorization, REACH_X, REACH_Y};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{HRGN, InvalidateRect};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::Magnification::{
    MAGIMAGEHEADER, MW_FILTERMODE_EXCLUDE, MagInitialize, MagSetImageScalingCallback, MagSetWindowFilterList,
    MagSetWindowSource, WC_MAGNIFIER,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DestroyWindow, DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, LWA_ALPHA, MSG, OBJID_WINDOW, PM_REMOVE, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, PeekMessageW, SetLayeredWindowAttributes,
    WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::log::log;
use crate::util::wide;

/// What the bar's glass is made for: the bar window, its place and monitor (screen pixels), the
/// colour.
#[derive(Clone, Copy, PartialEq)]
struct Watch {
    hwnd: usize,
    bar: Rect,
    monitor: Rect,
    color: Colorization,
}

/// The bar's glass last made, and what it was made for and from.
struct Made {
    watch: Watch,
    /// The screen around the bar, the bar left out, as read.
    around: Framebuffer,
    glass: Framebuffer,
}

/// The glass the watcher keeps (None: the bar has no clear glass, and nothing is read).
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
static MADE: Mutex<Option<Made>> = Mutex::new(None);

/// Our other windows the glass never shows (Windows 7's previews and box of hidden icons, which
/// stand over the bar's top rows with their shadow: DWM's glass showed no window above it), and
/// how many times that list changed (every thread's magnifiers take it again).
static ALSO_OUT: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static OUT_CHANGES: AtomicU32 = AtomicU32::new(0);

fn rect(r: &RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// The screen the blur reads around `bar`, kept on `monitor` (Windows repeats the edge pixels).
fn reach(bar: Rect, monitor: Rect) -> Rect {
    let (x, y) = ((bar.x - REACH_X).max(monitor.x), (bar.y - REACH_Y).max(monitor.y));
    let (right, bottom) =
        ((bar.right() + REACH_X).min(monitor.right()), (bar.bottom() + REACH_Y).min(monitor.bottom()));
    Rect::new(x, y, right - x, bottom - y)
}

thread_local! {
    /// What the magnifier last showed (its callback runs inside `MagSetWindowSource`, on the
    /// reading thread: the bar's thread and the watcher read at the same time).
    static SHOWN: std::cell::RefCell<Option<Framebuffer>> = const { std::cell::RefCell::new(None) };
}

/// The magnifier's picture, kept as the screen's own pixels: 32-bit, blue first.
unsafe extern "system" fn shown(
    _: HWND,
    src: *mut core::ffi::c_void,
    head: MAGIMAGEHEADER,
    _: *mut core::ffi::c_void,
    _: MAGIMAGEHEADER,
    _: RECT,
    _: RECT,
    _: HRGN,
) -> windows_sys::core::BOOL {
    let (w, h, stride) = (head.width as usize, head.height as usize, head.stride as usize);
    if src.is_null() || stride < 4 * w || head.cbSize < stride * h {
        return 0;
    }
    // SAFETY: the magnifier hands `cbSize` bytes of picture at `src` for the call.
    let bytes = unsafe { std::slice::from_raw_parts(src.cast::<u8>(), head.cbSize) };
    let mut fb = Framebuffer::new(w as i32, h as i32, 0);
    for (y, row) in bytes.chunks_exact(stride).take(h).enumerate() {
        for (x, p) in row.as_chunks::<4>().0.iter().take(w).enumerate() {
            fb.set(x as i32, y as i32, 0xFF00_0000 | u32::from_le_bytes([p[0], p[1], p[2], 0]));
        }
    }
    SHOWN.set(Some(fb));
    1
}

/// One magnifier, made for the one size it reads and never resized: the bar it leaves out (null:
/// its filter is set at the next read) and `OUT_CHANGES` when it was set, and the read it last
/// served.
#[derive(Clone, Copy)]
struct Reader {
    mag: HWND,
    left_out: HWND,
    changes: u32,
    size: (i32, i32),
    used: u32,
}

const NO_READER: Reader = Reader { mag: null_mut(), left_out: null_mut(), changes: 0, size: (0, 0), used: 0 };

/// The magnifiers' host window (never shown) and one magnifier for each size read lately (the
/// bar's, the previews', a flyout's): making one costs about 90 ms, a read at its size about 5.
#[derive(Clone, Copy)]
struct Mag {
    host: HWND,
    readers: [Reader; 3],
    reads: u32,
}

thread_local! {
    /// Each thread's magnifiers (the bar's thread's, the watcher's); null until made.
    static MAGNIFIER: Cell<Mag> = const { Cell::new(Mag { host: null_mut(), readers: [NO_READER; 3], reads: 0 }) };
}

fn also_out() -> std::sync::MutexGuard<'static, Vec<usize>> {
    ALSO_OUT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Leaves `hwnd` out of every glass read from now on, as the bar is.
pub fn leave_out(hwnd: HWND) {
    let mut out = also_out();
    if !out.contains(&(hwnd as usize)) {
        out.push(hwnd as usize);
        OUT_CHANGES.fetch_add(1, Ordering::SeqCst);
    }
}

/// Takes `hwnd` off the windows left out (before it is destroyed: the magnifier refuses a list
/// that names a window gone).
pub fn let_in(hwnd: HWND) {
    also_out().retain(|&w| w != hwnd as usize);
    OUT_CHANGES.fetch_add(1, Ordering::SeqCst);
}

/// The bar and the windows left out with it.
fn left_out(bar: HWND) -> Vec<HWND> {
    std::iter::once(bar).chain(also_out().iter().map(|&w| w as HWND)).collect()
}

/// The screen's `r` without the window `bar`, read through Windows' magnifier on the glass's
/// thread. None: the magnifier could not be made or read (logged).
fn behind(bar: HWND, r: Rect) -> Option<Framebuffer> {
    let bar = bar as usize;
    on_glass(move || read_behind(bar as HWND, r)).flatten()
}

/// A read for the glass's thread; it sends its own answer back.
type Job = Box<dyn FnOnce() + Send>;

static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();

thread_local! {
    /// True on the glass's thread.
    static ON_GLASS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `job` on the glass's thread, where every magnifier is: Windows' magnifier serves only the
/// first thread that used it (on a second, `MagSetImageScalingCallback` fails: 2026-12-10,
/// Windows 11; the bar's glass then never changed). None: the thread could not start or answer.
fn on_glass<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if ON_GLASS.get() {
        return Some(job());
    }
    let (tx, rx) = mpsc::channel();
    JOBS.get_or_init(start)
        .send(Box::new(move || {
            let _ = tx.send(job());
        }))
        .ok()?;
    rx.recv_timeout(Duration::from_secs(2)).ok()
}

/// The glass's thread: the reads asked of it, and the bar's glass kept (`serve`).
fn start() -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel();
    if let Err(e) = bevel_winkit::worker::spawn("glass", move || serve(&rx)) {
        log(&format!("Aero: the glass's thread could not start ({e}); the bar is drawn as Basic"));
    }
    tx
}

/// Reads the screen behind `bar` at `r` (on the glass's thread).
fn read_behind(bar: HWND, r: Rect) -> Option<Framebuffer> {
    let mut m = MAGNIFIER.get();
    // SAFETY: plain calls; the class names are valid null-terminated strings, the windows are ours.
    let k = unsafe {
        let module = GetModuleHandleW(null());
        if m.host.is_null() {
            let stat = wide("Static");
            if MagInitialize() != 0 {
                m.host = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                    stat.as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    module,
                    null(),
                );
            }
            if m.host.is_null() {
                log("Aero: Windows' magnifier could not be made; the bar is drawn as Basic");
                return None;
            }
            SetLayeredWindowAttributes(m.host, 0, 255, LWA_ALPHA);
        }
        // A magnifier whose window changes size after it read once fails inside Windows (an access
        // violation in magnification.dll, 2026-12-09: the bar's read, then a preview's): one is
        // made for each size read instead, in place of the one read least lately.
        m.reads = m.reads.wrapping_add(1);
        let k = match m.readers.iter().position(|x| !x.mag.is_null() && x.size == (r.w, r.h)) {
            Some(k) => k,
            None => {
                let k = (0..m.readers.len()).min_by_key(|&k| if m.readers[k].mag.is_null() { 0 } else { m.readers[k].used }).unwrap_or(0);
                if !m.readers[k].mag.is_null() {
                    DestroyWindow(m.readers[k].mag);
                }
                let mag = CreateWindowExW(0, WC_MAGNIFIER, null(), WS_CHILD | WS_VISIBLE, 0, 0, r.w, r.h, m.host, null_mut(), module, null());
                if mag.is_null() || MagSetImageScalingCallback(mag, Some(shown)) == 0 {
                    log("Aero: Windows' magnifier could not be made; the bar is drawn as Basic");
                    if !mag.is_null() {
                        DestroyWindow(mag);
                    }
                    m.readers[k] = NO_READER;
                    MAGNIFIER.set(m);
                    return None;
                }
                m.readers[k] = Reader { mag, left_out: null_mut(), changes: 0, size: (r.w, r.h), used: 0 };
                k
            }
        };
        m.readers[k].used = m.reads;
        k
    };
    let reader = &mut m.readers[k];
    let changes = OUT_CHANGES.load(Ordering::SeqCst);
    if reader.left_out != bar || reader.changes != changes {
        let mut out = left_out(bar);
        // SAFETY: `reader.mag` is our magnifier; `out` holds that many windows.
        if unsafe { MagSetWindowFilterList(reader.mag, MW_FILTERMODE_EXCLUDE, out.len() as i32, out.as_mut_ptr()) } == 0 {
            log("Aero: the magnifier would not leave the bar out");
            MAGNIFIER.set(m);
            return None;
        }
        reader.left_out = bar;
        reader.changes = changes;
    }
    let mag = reader.mag;
    MAGNIFIER.set(m);
    let source = RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
    // SAFETY: `mag` is our magnifier; its picture comes back through `shown`, within the call.
    let read = unsafe { MagSetWindowSource(mag, source) != 0 };
    let fb = SHOWN.take();
    fb.filter(|f| read && f.width == r.w && f.height == r.h)
}

/// The glass behind the bar window `hwnd` at `bar` on `monitor` (screen pixels), as the watcher
/// last made it (`watch`), else made now; with Enable transparency cleared (`clear` false) one
/// opaque colour, nothing read. None: the screen could not be read, and the bar is drawn as Basic.
pub fn glass_for(hwnd: HWND, bar: &RECT, monitor: &RECT, color: Colorization, clear: bool) -> Option<Framebuffer> {
    let watch = Watch { hwnd: hwnd as usize, bar: rect(bar), monitor: rect(monitor), color };
    *WATCH.lock().unwrap_or_else(|e| e.into_inner()) = clear.then_some(watch);
    if !clear {
        let mut g = Framebuffer::new(watch.bar.w.max(0), watch.bar.h.max(0), color.opaque());
        reflect(&mut g, &watch);
        return Some(g);
    }
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.as_ref().filter(|m| m.watch == watch) {
        return Some(m.glass.clone());
    }
    let around = behind(hwnd, reach(watch.bar, watch.monitor))?;
    let glass = make(&watch, &around);
    *made = Some(Made { watch, around, glass: glass.clone() });
    Some(glass)
}

/// Stops the watcher reading (the bar is no longer drawn with glass).
pub fn unwatch() {
    *WATCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// DWM's reflection over the glass, stretched over the bar's screen.
fn reflect(g: &mut Framebuffer, w: &Watch) {
    glass::reflect(g, w.bar.x - w.monitor.x, w.bar.y - w.monitor.y, w.monitor.w, w.monitor.h);
}

/// The bar's glass from the screen `around` it.
fn make(w: &Watch, around: &Framebuffer) -> Framebuffer {
    let at = reach(w.bar, w.monitor);
    let mut g = glass::glass(around, w.bar.x - at.x, w.bar.y - at.y, w.bar.w, w.bar.h, &w.color);
    reflect(&mut g, w);
    g
}

/// Starts the glass's thread, which keeps the bar's glass: it reads the screen behind the bar
/// every 100 ms, at once when a window moved, showed, hid or came to the front (a hook), and at most
/// every 16.7 ms (a 60 Hz screen's frame) once it changed until it stays still for `STILL_READS`
/// reads; each change is made into glass there and the bar painted. Its magnifiers are made again
/// when the windows left out change: one that has read takes a new list only about 100 ms later
/// (2026-12-10, Windows 11), and the bar's glass showed a preview or a flyout that had just opened
/// over it, then lost it. Called on the bar's thread (the hook's).
pub fn watch() {
    JOBS.get_or_init(start);
    // SAFETY: hooks of this thread, which pumps messages; `moved` only notes the time.
    unsafe {
        for (first, last) in [(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE), (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND)] {
            if SetWinEventHook(first, last, null_mut(), Some(moved), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS).is_null() {
                log("Aero: the glass could not hear windows move; it reads every 100 ms");
            }
        }
    }
}

/// When a window first moved since the glass's thread last looked.
static MOVED: Mutex<Option<Instant>> = Mutex::new(None);

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW || child != CHILDID_SELF as i32 || WATCH.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        return;
    }
    let first = {
        let mut at = MOVED.lock().unwrap_or_else(|e| e.into_inner());
        let first = at.is_none();
        at.get_or_insert_with(Instant::now);
        first
    };
    if first && let Some(jobs) = JOBS.get() {
        // Wakes the thread.
        let _ = jobs.send(Box::new(|| {}));
    }
}

fn serve(jobs: &mpsc::Receiver<Job>) {
    const STILL_READS: u32 = 30;
    ON_GLASS.set(true);
    let (mut still, mut changes, mut next, mut since) = (STILL_READS, OUT_CHANGES.load(Ordering::SeqCst), Instant::now(), None);
    let (mut reads, mut steps) = (crate::frame::Times::new("Aero: the glass's reads"), crate::frame::Times::new("Aero: the glass's steps (read, blur)"));
    let mut lag = crate::frame::Times::new("Aero: from a window's move to the bar's glass made");
    loop {
        // The thread's own windows (the magnifiers' host) answer the messages sent them.
        let mut msg = MSG::default();
        // SAFETY: a plain message pump of this thread.
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&msg) };
        }
        if let Some(at) = MOVED.lock().unwrap_or_else(|e| e.into_inner()).take() {
            (still, next, since) = (0, Instant::now(), since.or(Some(at)));
        }
        match jobs.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(job) => {
                job();
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        let began = Instant::now();
        next = began + Duration::from_millis(100);
        let watch = *WATCH.lock().unwrap_or_else(|e| e.into_inner());
        let Some(w) = watch else { continue };
        let now_changes = OUT_CHANGES.load(Ordering::SeqCst);
        if now_changes != changes {
            changes = now_changes;
            forget_readers();
        }
        let Some(around) = read_behind(w.hwnd as HWND, reach(w.bar, w.monitor)) else { continue };
        let read = began.elapsed();
        let same = MADE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|m| m.watch == w && m.around == around);
        if same {
            still = still.saturating_add(1);
        } else {
            still = 0;
            let glass = make(&w, &around);
            *MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Made { watch: w, around, glass });
            // SAFETY: the bar's window, only a repaint queued (from any thread).
            unsafe { InvalidateRect(w.hwnd as HWND, null(), 0) };
            if let Some(at) = since.take() {
                lag.add(at.elapsed());
            }
        }
        reads.add(read);
        steps.add(began.elapsed());
        if still < STILL_READS {
            next = began + Duration::from_micros(16_667);
        } else {
            since = None;
        }
    }
}

/// This thread's magnifiers go, made again at their next read.
fn forget_readers() {
    let mut m = MAGNIFIER.get();
    for r in &mut m.readers {
        if !r.mag.is_null() {
            // SAFETY: this thread's own magnifier.
            unsafe { DestroyWindow(r.mag) };
        }
        *r = NO_READER;
    }
    MAGNIFIER.set(m);
}

/// The glass behind `r` (screen pixels) on `monitor`, the bar `bar` and the windows `leave_out`
/// was given unseen, without the reflection (a flyout's frame lays its own: `seven::flyout`); with
/// Enable transparency cleared (`clear` false) one opaque colour. None: the screen could not be read.
pub fn bare_glass_at(bar: HWND, r: Rect, monitor: &RECT, color: Colorization, clear: bool) -> Option<Framebuffer> {
    if !clear {
        return Some(Framebuffer::new(r.w.max(0), r.h.max(0), color.opaque()));
    }
    let at = reach(r, rect(monitor));
    Some(glass::glass(&behind(bar, at)?, r.x - at.x, r.y - at.y, r.w, r.h, &color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_reads_around_the_bar_on_its_monitor() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        assert_eq!(reach(Rect::new(0, 1040, 1920, 40), monitor), Rect::new(0, 1033, 1920, 47));
        assert_eq!(reach(Rect::new(100, 0, 500, 40), monitor), Rect::new(90, 0, 520, 47));
    }

    /// Two sizes read in turn, as the bar's glass and a preview's are: a magnifier resized after a
    /// read failed inside Windows (2026-12-09). It reads the screen and touches nothing.
    #[test]
    fn the_glass_reads_two_sizes_in_turn() {
        let stat = wide("Static");
        // SAFETY: a window of ours, never shown, stands for the bar.
        let bar = unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW, stat.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null())
        };
        let sizes = [Rect::new(0, 0, 640, 47), Rect::new(0, 0, 210, 150)];
        // No magnifier where no desktop shows (a service's session): nothing to try.
        if behind(bar, sizes[0]).is_some() {
            for i in 1..40 {
                let r = sizes[i % 2];
                let fb = behind(bar, r).expect("read again");
                assert_eq!((fb.width, fb.height), (r.w, r.h));
            }
        }
        // SAFETY: ours.
        unsafe { DestroyWindow(bar) };
    }

    /// The watcher reads on its own thread while the bar's thread reads too: each gets its own
    /// picture back.
    #[test]
    fn two_threads_read_at_once() {
        let read = |r: Rect| {
            move || {
                let stat = wide("Static");
                // SAFETY: a window of ours, never shown, stands for the bar.
                let bar = unsafe {
                    CreateWindowExW(WS_EX_TOOLWINDOW, stat.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null())
                };
                // No magnifier where no desktop shows (a service's session): nothing to try.
                let all = (0..10).all(|_| behind(bar, r).is_some_and(|fb| (fb.width, fb.height) == (r.w, r.h)));
                // SAFETY: ours.
                unsafe { DestroyWindow(bar) };
                all
            }
        };
        // The bar's thread reads first, as in the app (its first paint); then both at once.
        if !read(Rect::new(0, 0, 200, 30))() {
            return; // no magnifier where no desktop shows (a service's session)
        }
        let other = std::thread::spawn(read(Rect::new(0, 0, 300, 47)));
        assert!(read(Rect::new(0, 0, 200, 30))());
        assert!(other.join().unwrap(), "the watcher's thread could not read");
    }
}
