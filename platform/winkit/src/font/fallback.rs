//! The letters the stored fonts lack: Chinese, Japanese and Korean ones
//! (`bevel_core::text::set_glyph_fallback`).
//!
//! The stored letters (`bevel_core::text::stored`) hold code page 1252 and a few other alphabets;
//! a title or file name in Chinese, Japanese or Korean used to show as "?". For such a character
//! only, and only when it is first drawn, Windows is asked for one letter: a scratch bitmap, a
//! face with that character, `NONANTIALIASED_QUALITY` at the cell's size (so that MingLiU, SimSun,
//! MS Gothic and Gulim give their own embedded pixel letters, as Windows 2000 drew them), and the
//! ink read back. The result is kept per cell size and weight (`Font::fallback_glyph`).
//!
//! Nothing here can stop a program: every failure (no scratch bitmap, no face with the character)
//! gives `None`, and the character shows as '?' as it did before. It is never asked at a start:
//! only when a character that wants it is drawn or measured.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Once;

use bevel_core::text::Glyph;
use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject, FF_DONTCARE, FW_BOLD, FW_NORMAL, GdiFlush,
    GetGlyphIndicesW, GetTextExtentPoint32W, GetTextMetricsW, HBITMAP, HDC, HGDIOBJ, NONANTIALIASED_QUALITY,
    OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TEXTMETRICW, TRANSPARENT, TextOutW,
};

use super::DpiUnaware;
use crate::log::log;

/// Windows' DEFAULT_CHARSET: the face's own character set, whichever it is.
const DEFAULT_CHARSET: u32 = 1;
/// `GetGlyphIndicesW`'s flag: a character the face lacks gets index 0xFFFF.
const GGI_MARK_NONEXISTING_GLYPHS: u32 = 1;
const GDI_ERROR: u32 = 0xFFFF_FFFF;
const NO_GLYPH: u16 = 0xFFFF;

/// The scratch bitmap and where a letter's pen starts in it (room around it for ink that leans out).
const W: i32 = 64;
const H: i32 = 64;
const ORIGIN_X: i32 = 16;
const ORIGIN_Y: i32 = 16;

// Faces to try, in order, for the first one that has the character. The first of each list is a
// face with embedded pixel letters at the small sizes; the person's own Windows language puts the
// regional forms of the shared Han characters first (Taiwan's before China's and Japan's).
const TRADITIONAL: &[&str] =
    &["MingLiU", "PMingLiU", "Microsoft JhengHei", "MS Gothic", "SimSun", "Gulim", "Microsoft YaHei", "Malgun Gothic"];
const SIMPLIFIED: &[&str] =
    &["SimSun", "NSimSun", "Microsoft YaHei", "MS Gothic", "MingLiU", "Gulim", "Microsoft JhengHei", "Malgun Gothic"];
const JAPANESE: &[&str] =
    &["MS Gothic", "MS PGothic", "Meiryo", "Yu Gothic", "SimSun", "MingLiU", "Gulim", "Microsoft YaHei"];
const KOREAN: &[&str] =
    &["Gulim", "GulimChe", "Malgun Gothic", "MS Gothic", "SimSun", "MingLiU", "Microsoft YaHei", "Microsoft JhengHei"];

/// Makes `bevel_core::text` ask this module for the letters the stored fonts lack. Once per
/// process; `font::letters` calls it, so every program has it.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| bevel_core::text::set_glyph_fallback(rasterize));
}

/// The faces for the person's Windows language (`GetUserDefaultUILanguage`).
fn faces() -> &'static [&'static str] {
    // SAFETY: a plain query of the user's UI language; no arguments.
    let lang = unsafe { GetUserDefaultUILanguage() };
    match lang & 0x3FF {
        // Chinese: Taiwan, Hong Kong and Macao write the traditional characters.
        0x04 if matches!(lang, 0x0404 | 0x0C04 | 0x1404) => TRADITIONAL,
        0x04 => SIMPLIFIED,
        0x11 => JAPANESE,
        0x12 => KOREAN,
        _ => SIMPLIFIED,
    }
}

/// What one letter is asked for: the character and the cell it is set in.
struct Ask {
    ch: char,
    /// The letters' em in pixels.
    px: i32,
    bold: bool,
    /// The font cell's height and baseline (`bevel_core::text::Font`).
    height: i32,
    ascent: i32,
}

/// The glyph of `ch` for a cell `height` tall with its baseline `ascent` below the top
/// (`bevel_core::text::GlyphFallback`). One Basic Multilingual Plane character at a time; `None`
/// when no face has it or Windows would not give a scratch bitmap.
fn rasterize(ch: char, height: i32, ascent: i32, bold: bool) -> Option<Glyph> {
    let mut buf = [0u16; 2];
    let units: &[u16] = ch.encode_utf16(&mut buf);
    if units.len() != 1 {
        return None;
    }
    // The letters' em: one pixel less than the cell, the way a 12 px CJK face sits in a 13 px cell
    // of MS Sans Serif or Tahoma 8 pt.
    let ask = Ask { ch, px: (height - 1).max(12), bold, height, ascent };
    let _dpi = DpiUnaware::enter();
    let Some(scratch) = Scratch::new() else {
        static SAID: Once = Once::new();
        SAID.call_once(|| log("font: no scratch bitmap for Chinese, Japanese and Korean letters; they show as '?'"));
        return None;
    };
    faces().iter().find_map(|face| scratch.glyph(face, &ask, units))
}

/// A memory DC with a 32-bit top-down DIB; text is drawn white on black. Released on drop.
struct Scratch {
    dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    bits: *mut u32,
}

impl Scratch {
    fn new() -> Option<Scratch> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: W,
                biHeight: -H, // negative = top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: every handle is checked before use; what was made is released on each path out.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old_bitmap = SelectObject(dc, bitmap);
            SetTextColor(dc, 0x00FF_FFFF);
            SetBkMode(dc, TRANSPARENT as i32);
            Some(Scratch { dc, bitmap, old_bitmap, bits: bits.cast() })
        }
    }

    /// `ch` from `face` at `px`, if `face` really has it; `None` otherwise (the next face is tried).
    fn glyph(&self, face: &str, ask: &Ask, units: &[u16]) -> Option<Glyph> {
        let face_w: Vec<u16> = face.encode_utf16().chain([0]).collect();
        let weight = if ask.bold { FW_BOLD } else { FW_NORMAL };
        // SAFETY: the font is checked, selected, and deselected and deleted before returning; every
        // pointer handed to Windows is from a live slice or local, with its length.
        unsafe {
            let font = CreateFontW(
                -ask.px,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                u32::from(OUT_DEFAULT_PRECIS),
                u32::from(CLIP_DEFAULT_PRECIS),
                u32::from(NONANTIALIASED_QUALITY),
                u32::from(DEFAULT_PITCH | FF_DONTCARE),
                face_w.as_ptr(),
            );
            if font.is_null() {
                return None;
            }
            let old_font = SelectObject(self.dc, font);
            let glyph = self.draw_and_read(units, ask);
            SelectObject(self.dc, old_font);
            DeleteObject(font);
            glyph
        }
    }

    /// With the font selected: whether it has `ch`, then its ink, set on the cell's baseline.
    ///
    /// # Safety
    /// `self.dc` has the face selected; `units` is one UTF-16 unit.
    unsafe fn draw_and_read(&self, units: &[u16], ask: &Ask) -> Option<Glyph> {
        let Ask { ch, height, ascent, .. } = *ask;
        // A face that lacks the character is not asked to draw it (Windows would draw a box, or
        // another face's letter by font linking, a different one each time).
        let mut index = NO_GLYPH;
        // SAFETY: valid DC, a one-unit string and a one-unit result.
        let got = unsafe { GetGlyphIndicesW(self.dc, units.as_ptr(), 1, &mut index, GGI_MARK_NONEXISTING_GLYPHS) };
        if got == GDI_ERROR || index == NO_GLYPH {
            return None;
        }
        // SAFETY: TEXTMETRICW is plain numbers, for which all zeros is a valid value.
        let mut metrics: TEXTMETRICW = unsafe { std::mem::zeroed() };
        // SAFETY: valid DC and an out-pointer to a local.
        if unsafe { GetTextMetricsW(self.dc, &mut metrics) } == 0 {
            return None;
        }
        let top = ORIGIN_Y + ascent - metrics.tmAscent;
        if top < 0 || top + metrics.tmHeight > H || ORIGIN_Y + height > H {
            return None;
        }
        // SAFETY: `bits` is the DIB's W * H 32-bit pixels, alive as long as `self`.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (W * H) as usize) }.fill(0);
        let mut size = SIZE { cx: 0, cy: 0 };
        // SAFETY: valid DC, a live one-unit slice, a valid out-pointer; GdiFlush makes sure the
        // drawing reached the bitmap before it is read.
        unsafe {
            TextOutW(self.dc, ORIGIN_X, top, units.as_ptr(), 1);
            GdiFlush();
            GetTextExtentPoint32W(self.dc, units.as_ptr(), 1, &mut size);
        }
        let (mut min_x, mut max_x) = (i32::MAX, i32::MIN);
        for y in ORIGIN_Y..ORIGIN_Y + height {
            for x in 0..W {
                if self.ink(x, y) {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        // Ink at the bitmap's edge may have been cut off: not a letter to trust.
        if min_x == 0 || max_x == W - 1 {
            return None;
        }
        let (ink_x, ink_w) = if max_x < min_x { (0, 0) } else { (min_x - ORIGIN_X, max_x - min_x + 1) };
        let mut ink = Vec::with_capacity((ink_w * height) as usize);
        for y in 0..height {
            for x in 0..ink_w {
                ink.push(self.ink(min_x + x, ORIGIN_Y + y));
            }
        }
        let advance = if size.cx > 0 { size.cx } else { (ink_x + ink_w).max(1) };
        Some(Glyph { ch, advance, ink_x, ink_w, ink })
    }

    fn ink(&self, x: i32, y: i32) -> bool {
        assert!(x >= 0 && y >= 0 && x < W && y < H);
        // SAFETY: in bounds (asserted above) of the DIB's pixels, which live as long as `self`.
        let p = unsafe { self.bits.add((y * W + x) as usize).read() };
        p & 0x00FF_FFFF != 0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // SAFETY: deselect before deleting, in reverse order of creation.
        unsafe {
            SelectObject(self.dc, self.old_bitmap);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
