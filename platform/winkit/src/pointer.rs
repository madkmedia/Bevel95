//! The mouse pointers a window asks for (`bevel_core::kit::Pointer`): Windows' own where
//! today's Windows still has the shape (the I-beam, the hand, the two-sided arrow, the header
//! control's divider pointer in comctl32), Windows 95 Explorer's split pointer made from its
//! measured pixels; the plain arrow of each look (`arrow`). Each is made once per thread and kept
//! (never destroyed: shared or for the program's life).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevel_core::drag::Effect;
use bevel_core::kit::{CursorPixel, Pointer, PointerArt, SPLIT95};
use bevel_core::scale::Scale;
use bevel_core::theme::{BarStyle, Theme};
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateCursor, GetSystemMetrics, HCURSOR, IDC_HAND, IDC_IBEAM, IDC_SIZEWE, IMAGE_CURSOR, LR_DEFAULTCOLOR, LoadCursorW,
    LoadImageW, SM_CXCURSOR, SetCursor,
};

use crate::log::log_win32;
use crate::util::wide;

/// comctl32's own pointer for a header's divider (its resource 106, the same shape since
/// Windows 95).
const HEADER_DIVIDER: u16 = 106;

thread_local! {
    static MADE: RefCell<HashMap<(Pointer, i32), HCURSOR>> = RefCell::new(HashMap::new());
}

/// Shows `pointer`; false for the arrow (the window class's own is left to Windows).
pub fn show(pointer: Pointer) -> bool {
    show_at(pointer, 4)
}

/// Shows `pointer` for a window drawn at `quarters`/4 of 1x: a pointer of measured pixels (a
/// square, 95's split pointer, a program's own) follows the window's size (`factor`); Windows' own
/// are as big as Windows draws them.
pub fn show_at(pointer: Pointer, quarters: i32) -> bool {
    if pointer == Pointer::Arrow {
        return false;
    }
    // Windows' own pointers do not depend on the window's size: kept once.
    let key = (pointer, if matches!(pointer, Pointer::Square(_) | Pointer::Split95 | Pointer::Drawn(_)) { quarters } else { 0 });
    let made = MADE.with(|m| m.borrow().get(&key).copied());
    let cursor = made.unwrap_or_else(|| {
        let c = make(pointer, quarters);
        MADE.with(|m| m.borrow_mut().insert(key, c));
        c
    });
    if cursor.is_null() {
        return false;
    }
    // SAFETY: a cursor made or loaded above.
    unsafe { SetCursor(cursor) };
    true
}

/// Shows the arrow of the look `theme` draws, where Windows would show its own; false: left to
/// Windows. 95's and 98's (the same pixels) or 2000's: the plain arrow read off the Reference PCs
/// (`drag::pointer`'s move pointer); XP's is 2000's (measured), each drawn at the look's size
/// (`factor`). Windows 7's is today's
/// Windows' own; and a person who changed Windows' pointer (its scheme or size, often for
/// accessibility) keeps theirs.
pub fn arrow(theme: &Theme, scale: Scale) -> bool {
    if theme.bar_style == BarStyle::Seven || !plain_now() {
        return false;
    }
    let cursor = crate::dragdrop::drag_cursor(theme.era, Some(Effect::Move), factor(scale.quarters()));
    if cursor.is_null() {
        return false;
    }
    // SAFETY: a cursor made by the drag pointers (kept for the program's life).
    unsafe { SetCursor(cursor) };
    true
}

thread_local! {
    static PLAIN: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
}

/// `plain` for Windows' pointer settings (HKCU\Control Panel\Cursors), read again at most every
/// 2 seconds: asked at each move of the mouse, changed by the person at any time.
fn plain_now() -> bool {
    if let Some((at, plain)) = PLAIN.get()
        && at.elapsed() < Duration::from_secs(2)
    {
        return plain;
    }
    let (key, arrow_name, size_name) = (wide("Control Panel\\Cursors"), wide("Arrow"), wide("CursorBaseSize"));
    let mut arrow = [0u16; 520];
    let mut size = 32u32;
    let (mut arrow_bytes, mut size_bytes) = (size_of_val(&arrow) as u32, 4u32);
    // SAFETY: null-terminated names, buffers of the sizes given.
    let (a, s) = unsafe {
        (
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), arrow_name.as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, null_mut(), arrow.as_mut_ptr().cast(), &mut arrow_bytes),
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), size_name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut size).cast(), &mut size_bytes),
        )
    };
    // A missing value is Windows' own (no arrow file: the built-in arrow; no size: 32); one that
    // cannot be read counts as the person's.
    let found = |r: u32| r == 0 || r == ERROR_FILE_NOT_FOUND;
    if !(found(a) && found(s)) {
        static LOGGED: AtomicBool = AtomicBool::new(false);
        if !LOGGED.swap(true, Ordering::Relaxed) {
            crate::log::log(&format!("pointer: Windows' pointer settings unreadable ({a}, {s}); Windows' own arrow kept"));
        }
    }
    let text = String::from_utf16_lossy(&arrow[..arrow.iter().position(|&c| c == 0).unwrap_or(0)]);
    let plain = found(a) && found(s) && plain(&text, size);
    PLAIN.set(Some((Instant::now(), plain)));
    plain
}

/// Whether Windows shows its own arrow at its own size: the arrow file it comes with
/// (aero_arrow.cur, or none: the built-in arrow) and the base size 32.
fn plain(arrow: &str, base_size: u32) -> bool {
    let file = arrow.rsplit('\\').next().unwrap_or_default();
    (file.is_empty() || file.eq_ignore_ascii_case("aero_arrow.cur")) && base_size == 32
}

/// How many times a look's measured pixels are drawn for a window at `quarters`/4 of 1x: the
/// look's own size (Size in the bar's menu), the whole number nearest a size between, so the
/// pointer is as big as the pixels under it (the owner's screen, 2026-12-08: size 3 at 100%).
pub fn factor(quarters: i32) -> i32 {
    ((quarters + 2) / 4).max(1)
}

/// How many times Windows' own pointer pictures are drawn: as big as Windows draws them.
fn windows_factor() -> i32 {
    // SAFETY: a plain query.
    let size = unsafe { GetSystemMetrics(SM_CXCURSOR) };
    ((size + 16) / 32).max(1)
}

fn make(pointer: Pointer, quarters: i32) -> HCURSOR {
    // SAFETY: shared system cursors; comctl32 opened as a resource file only; CreateCursor gets
    // two planes of the size given.
    unsafe {
        let c = match pointer {
            Pointer::Arrow => return null_mut(),
            Pointer::Text => LoadCursorW(null_mut(), IDC_IBEAM),
            Pointer::Hand => LoadCursorW(null_mut(), IDC_HAND),
            Pointer::SizeWE => LoadCursorW(null_mut(), IDC_SIZEWE),
            Pointer::HeaderDivider => {
                let name: Vec<u16> = "comctl32.dll\0".encode_utf16().collect();
                let module = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
                let size = 32 * windows_factor();
                let c = if module.is_null() {
                    null_mut()
                } else {
                    LoadImageW(module, HEADER_DIVIDER as usize as *const u16, IMAGE_CURSOR, size, size, LR_DEFAULTCOLOR)
                };
                // Without comctl32's pointer: the two-sided arrow.
                if c.is_null() {
                    log_win32("LoadImageW (comctl32's header divider pointer)");
                    LoadCursorW(null_mut(), IDC_SIZEWE)
                } else {
                    c
                }
            }
            Pointer::Split95 => from_art(&SPLIT95, factor(quarters)),
            Pointer::Drawn(art) => {
                let k = factor(quarters);
                let (w, h) = art.size();
                planes(w * k, h * k, (art.hot.0 * k + k / 2, art.hot.1 * k + k / 2), |x, y| art.pixel(x / k, y / k))
            }
            Pointer::Square(n) => {
                let side = ((n.max(1) * quarters + 2) / 4).max(2);
                planes(side, side, (side / 2, side / 2), |x, y| {
                    if x >= side || y >= side {
                        CursorPixel::Clear
                    } else if x == 0 || y == 0 || x == side - 1 || y == side - 1 {
                        CursorPixel::Invert
                    } else {
                        CursorPixel::Clear
                    }
                })
            }
        };
        if c.is_null() {
            log_win32("a mouse pointer");
        }
        c
    }
}

/// A pointer `w` x `h` with its hot spot, each pixel black, white, see-through or inverted.
fn planes(w: i32, h: i32, hot: (i32, i32), pixel: impl Fn(i32, i32) -> CursorPixel) -> HCURSOR {
    let side = ((w.max(h) + 31) / 32 * 32).max(32);
    let row_bytes = (side / 8) as usize;
    // AND 1 + XOR 0: see-through; AND 1 + XOR 1: inverted; AND 0: XOR 0 black, 1 white.
    let mut and = vec![0xFFu8; row_bytes * side as usize];
    let mut xor = vec![0u8; row_bytes * side as usize];
    for y in 0..side {
        for x in 0..side {
            let at = y as usize * row_bytes + (x / 8) as usize;
            let bit = 0x80u8 >> (x % 8);
            match pixel(x, y) {
                CursorPixel::Clear => {}
                CursorPixel::Invert => xor[at] |= bit,
                CursorPixel::Black => and[at] &= !bit,
                CursorPixel::White => {
                    and[at] &= !bit;
                    xor[at] |= bit;
                }
            }
        }
    }
    // SAFETY: two planes of side × side bits each.
    unsafe { CreateCursor(null_mut(), hot.0.min(side - 1), hot.1.min(side - 1), side, side, and.as_ptr().cast(), xor.as_ptr().cast()) }
}

/// A black-and-white pointer from measured pixels, each drawn `k` times as big.
fn from_art(art: &PointerArt, k: i32) -> HCURSOR {
    let (w, h) = art.size();
    // Cursor planes are 32 pixels wide at least here, a multiple of 16 (word-aligned rows).
    let side = ((w.max(h) * k + 31) / 32 * 32).max(32);
    let row_bytes = (side / 8) as usize;
    // AND plane: 1 = see-through; XOR plane: 1 = white (with AND 0), 0 = black.
    let mut and = vec![0xFFu8; row_bytes * side as usize];
    let mut xor = vec![0u8; row_bytes * side as usize];
    for y in 0..side {
        for x in 0..side {
            let Some(black) = art.pixel(x / k, y / k) else { continue };
            let at = y as usize * row_bytes + (x / 8) as usize;
            let bit = 0x80u8 >> (x % 8);
            and[at] &= !bit;
            if !black {
                xor[at] |= bit;
            }
        }
    }
    let (hx, hy) = art.hot;
    // SAFETY: two planes of side × side bits each.
    unsafe { CreateCursor(null_mut(), hx * k + k / 2, hy * k + k / 2, side, side, and.as_ptr().cast(), xor.as_ptr().cast()) }
}

#[cfg(test)]
mod tests {
    use super::{factor, plain};

    /// The pointer's pixels follow the look's size, the whole number nearest a size between.
    #[test]
    fn the_pointer_follows_the_looks_size() {
        assert_eq!([4, 6, 8, 9, 10, 12, 1].map(factor), [1, 2, 2, 2, 3, 3, 1]);
    }

    /// Only Windows' own arrow at its own size gives way to the look's: a person's scheme or a
    /// larger pointer stays.
    #[test]
    fn only_windows_own_arrow_gives_way() {
        assert!(plain(r"C:\WINDOWS\cursors\aero_arrow.cur", 32));
        assert!(plain(r"%SystemRoot%\cursors\AERO_ARROW.CUR", 32));
        assert!(plain("", 32), "no file: Windows' built-in arrow");
        assert!(!plain(r"C:\WINDOWS\cursors\aero_arrow.cur", 48), "a larger pointer");
        assert!(!plain(r"C:\WINDOWS\cursors\aero_arrow_xl.cur", 32), "the extra large scheme");
        assert!(!plain(r"C:\Users\someone\AppData\Local\Microsoft\Windows\Cursors\arrow_eoa.cur", 32), "a colored pointer");
    }
}
