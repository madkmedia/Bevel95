//! Supplement the theme's letters with stored Chinese bitmaps for text supplied by other programs.

use super::Font;
use crate::fb::Framebuffer;

const HAN: crate::art::Pic = crate::art::pic("letters/taskbar-han", crate::art::ANY);
const CELL: i32 = 12;
const ASCENT: i32 = 10;
// tools/dev/taskbar-han.py writes sorted records: a Unicode scalar and 144 bits, MSB first.
type Record = [u8; 22];

pub(crate) struct TaskbarFont<'a> {
    base: &'a Font,
    px: i32,
}

impl Font {
    pub(crate) fn taskbar(&self, px: i32) -> TaskbarFont<'_> {
        TaskbarFont { base: self, px }
    }
}

impl TaskbarFont<'_> {
    fn fallback(&self, ch: char) -> Option<&'static Record> {
        // Keep the original font's real glyphs, including any it gains in the future.
        if ch < '\u{3000}' || self.base.glyph(ch).ch == ch {
            return None;
        }
        let (records, _) = HAN.bytes().as_chunks::<22>();
        let i = records.binary_search_by_key(&(ch as u32), |r| u32::from_le_bytes([r[0], r[1], r[2], r[3]])).ok()?;
        Some(&records[i])
    }

    fn advance(&self, ch: char) -> i32 {
        if self.fallback(ch).is_some() { self.px } else { self.base.glyph(ch).advance }
    }

    pub(crate) fn measure(&self, text: &str) -> i32 {
        text.chars().map(|ch| self.advance(ch)).sum()
    }

    pub(crate) fn elide(&self, text: &str, max_w: i32) -> String {
        Font::elide_by(text, max_w, |ch| self.advance(ch))
    }

    pub(crate) fn measure_label(&self, label: &str) -> i32 {
        self.measure(&super::split_access_key(label).0)
    }

    pub(crate) fn draw_label(
        &self,
        fb: &mut Framebuffer,
        (x, y): (i32, i32),
        label: &str,
        max_w: i32,
        color: u32,
        keys: bool,
    ) {
        let (shown, underline) = Font::fit_label(label, max_w, keys, |ch| self.advance(ch));
        self.draw(fb, x, y, &shown, color);
        if let Some((dx, w)) = underline {
            fb.hline(x + dx, y + self.base.height - 1, w + self.base.overhang, color);
        }
    }

    pub(crate) fn draw(&self, fb: &mut Framebuffer, x: i32, y: i32, text: &str, color: u32) -> i32 {
        let top = y + self.base.ascent - ASCENT * self.px / CELL;
        let mut pen = x;
        let mut start = 0;
        for (at, ch) in text.char_indices() {
            let Some(record) = self.fallback(ch) else { continue };
            // Let the theme draw each uninterrupted run, preserving its ClearType blending.
            if start < at {
                pen += self.base.draw(fb, pen, y, &text[start..at], color);
            }
            for dy in 0..self.px {
                let row = dy * CELL / self.px;
                for dx in 0..self.px {
                    let col = dx * CELL / self.px;
                    // Keep the source strokes on bold buttons too: thickening an 11px-wide
                    // ideograph would close the one-pixel spaces between its strokes.
                    let bit = (row * CELL + col) as usize;
                    if record[4 + bit / 8] & (0x80 >> (bit % 8)) != 0 {
                        fb.set(pen + dx, top + dy, color);
                    }
                }
            }
            pen += self.px;
            start = at + ch.len_utf8();
        }
        if start < text.len() {
            pen += self.base.draw(fb, pen, y, &text[start..], color);
        }
        pen - x
    }
}
