//! Windows XP's list of the windows behind one grouped task button (`MenuStyle::XpList`, Luna blue;
//! measured on the XP Reference PC's captures `winxp-truecolor-task-group-list` and `-hot`). It is no
//! menu in XP's white dress but a piece of the taskbar: the bar's blue with an orange line on top, each
//! window a row 22 high and 4 apart, its 16x16 picture 10 in and 3 down, its title in white Tahoma 35
//! in, the row under the pointer a lighter blue from edge to edge.
//!
//! PROVISIONAL (not on the captures, whose nine windows are all called "Untitled"): how wide the list
//! grows for longer titles (`PAD_RIGHT` after the longest, at most the classic list's 300 of title,
//! then "..."), and what it does when the windows do not fit the screen (further columns).

use crate::fb::{Framebuffer, Rect};
use crate::paint::{Menu, MenuLayout};
use crate::text::Fonts;

const ROW_H: i32 = 22;
const PITCH: i32 = 26;
/// The orange line above the first row, and the edge under the last.
const TOP: i32 = 2;
const BOTTOM: i32 = 2;
const ICON_X: i32 = 10;
const ICON_Y: i32 = 3;
const TEXT_X: i32 = 35;
/// The capitals' first row, from the row's top, and their height.
const CAP_Y: i32 = 7;
const CAP_H: i32 = 8;
/// The list's width with short titles, as captured.
const WIDTH: i32 = 169;
const PAD_RIGHT: i32 = 12;
const LONGEST: i32 = 300;
const TEXT: u32 = 0xFFFF_FFFF;

/// A row of pixels: its first four, the middle, its last two.
type Line = ([u32; 4], u32, [u32; 2]);
const ORANGE: [Line; 2] = [
    ([0xFFEB_972E, 0xFFE6_8B2C, 0xFFE6_8B2C, 0xFFE6_8B2C], 0xFFE6_8B2C, [0xFFE6_8B2C, 0xFFE4_973C]),
    ([0xFFDD_A153, 0xFFFF_D368, 0xFFFF_D368, 0xFFFF_D368], 0xFFFF_C73C, [0xFFF9_B838, 0xFFDD_A153]),
];
/// The second orange line's middle is laid from XP's piece 22 wide, which begins with these two.
const ORANGE_PIECE: i32 = 22;
const ORANGE_LIGHT: [u32; 2] = [0xFFFF_D368, 0xFFFF_CC4D];
const BLUE: Line = ([0xFF1E_4FC3, 0xFF3A_97F3, 0xFF25_60DE, 0xFF21_57D5], 0xFF21_57D5, [0xFF20_53CA, 0xFF1D_4AB5]);
const HOT: Line = ([0xFF4C_97FF, 0xFF6E_AEFF, 0xFF5A_A0FF, 0xFF4F_96FF], 0xFF4F_96FF, [0xFF4F_96FF, 0xFF4F_96FF]);
const FOOT: [Line; 2] = [
    ([0xFF1E_4FC3, 0xFF34_88E7, 0xFF20_53C6, 0xFF20_53C9], 0xFF20_53C9, [0xFF20_53C9, 0xFF1D_4AB5]),
    ([0xFF1E_4FC3, 0xFF26_63BD, 0xFF1E_50BC, 0xFF1D_4AB5], 0xFF1D_4AB5, [0xFF1D_4AB5, 0xFF1D_4AB5]),
];

fn line(fb: &mut Framebuffer, y: i32, w: i32, (first, middle, last): &Line) {
    fb.hline(0, y, w, *middle);
    for (x, &c) in first.iter().enumerate() {
        fb.set(x as i32, y, c);
    }
    for (x, &c) in last.iter().enumerate() {
        fb.set(w - 2 + x as i32, y, c);
    }
}

/// The width of the list (of each column).
pub fn column_width(fonts: &Fonts, menu: &Menu) -> i32 {
    let widest = menu.entries.iter().map(|e| fonts.regular.measure_label(&e.label)).max().unwrap_or(0);
    (TEXT_X + widest.min(LONGEST) + PAD_RIGHT).max(WIDTH)
}

/// Lays the list out for at most `max_h` rows of pixels.
pub fn layout(fonts: &Fonts, menu: &Menu, max_h: i32) -> MenuLayout {
    let w = column_width(fonts, menu);
    let per_column = ((max_h - TOP - BOTTOM + PITCH - ROW_H) / PITCH).max(1) as usize;
    let rects: Vec<Rect> = (0..menu.entries.len())
        .map(|i| Rect::new((i / per_column) as i32 * w, TOP + (i % per_column) as i32 * PITCH, w, ROW_H))
        .collect();
    let columns: Vec<(i32, i32)> = (0..menu.entries.len().div_ceil(per_column).max(1)).map(|c| (c as i32 * w, w)).collect();
    let rows = menu.entries.len().min(per_column).max(1) as i32;
    MenuLayout {
        width: w * columns.len() as i32,
        height: TOP + rows * PITCH - (PITCH - ROW_H) + BOTTOM,
        rects,
        shortcut_x: 0,
        frame: TOP,
        columns,
        lines: Vec::new(),
        scroll: None,
    }
}

/// Paints the list laid out by `layout` (`fb` the layout's size).
pub fn paint(fb: &mut Framebuffer, fonts: &Fonts, menu: &Menu, layout: &MenuLayout) {
    let (w, h) = (layout.width, layout.height);
    for y in 0..h {
        line(fb, y, w, &BLUE);
    }
    for (y, l) in ORANGE.iter().enumerate() {
        line(fb, y as i32, w, l);
    }
    for x in 3..w - 3 {
        if let Some(&c) = ORANGE_LIGHT.get(((x - 3) % ORANGE_PIECE) as usize) {
            fb.set(x, 1, c);
        }
    }
    // The last blue row's shade is one level off the ones above it.
    fb.set(w - 2, h - 3, 0xFF20_53C9);
    for (y, l) in FOOT.iter().enumerate() {
        line(fb, h - 2 + y as i32, w, l);
    }
    for (i, (e, &r)) in menu.entries.iter().zip(&layout.rects).enumerate() {
        if menu.hover == Some(i) {
            let mut row = Framebuffer::new(r.w, 1, 0);
            line(&mut row, 0, r.w, &HOT);
            for y in 0..r.h {
                fb.blit(&row, r.x, r.y + y);
            }
        }
        if let Some(icon) = &e.icon {
            fb.draw_icon(icon, r.x + ICON_X, r.y + ICON_Y + (16 - icon.height) / 2);
        }
        let font = e.font(fonts);
        let y = r.y + CAP_Y + CAP_H - font.ascent;
        font.draw_label(fb, (r.x + TEXT_X, y), &e.label, r.w - TEXT_X - PAD_RIGHT, TEXT, menu.show_keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::MenuEntry;
    use crate::text::Font;

    fn font() -> Font {
        Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap()
    }

    fn list(n: usize, title: &str) -> Menu {
        Menu::new((0..n).map(|_| MenuEntry::item(title, None)).collect())
    }

    #[test]
    fn the_captured_list_comes_out_the_same_size() {
        let f = font();
        let fonts = Fonts { regular: &f, bold: &f };
        let l = layout(&fonts, &list(9, "Untitled"), 570);
        assert_eq!((l.width, l.height), (169, 234), "nine windows");
        assert_eq!((l.rects[3].y, l.rects[3].bottom()), (80, 102), "the fourth row, 416 to 437 on the capture's 336");
        assert_eq!(l.rects[8].bottom(), 232);
    }

    #[test]
    fn long_titles_widen_the_list_only_so_far_and_many_windows_stay_on_the_screen() {
        let f = font();
        let fonts = Fonts { regular: &f, bold: &f };
        let long = "A rather long window title that never seems to come to its end at all, not even here".repeat(2);
        assert_eq!(layout(&fonts, &list(2, &long), 570).width, TEXT_X + LONGEST + PAD_RIGHT);
        for (n, h) in [(1, 570), (21, 570), (22, 570), (60, 570), (3, 10)] {
            let l = layout(&fonts, &list(n, "Untitled"), h);
            assert_eq!(l.rects.len(), n);
            assert!(l.height <= h.max(26), "{n} windows: {} high", l.height);
            assert!(l.rects.iter().all(|r| r.right() <= l.width && r.bottom() + BOTTOM <= l.height));
        }
        assert_eq!(layout(&fonts, &list(22, "Untitled"), 570).columns.len(), 2);
    }
}
