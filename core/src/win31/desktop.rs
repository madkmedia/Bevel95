//! Windows 3.1's desktop under the 3.1 style: only the minimized windows, as icons in rows from
//! the bottom-left (measured on captures 25 to 37): the cells 75 wide (Desktop > Icons Spacing 75)
//! and 72 high, the 32 x 32 picture centred in its cell (x = 75 i + 22), the bottom row's pictures 72
//! above the screen's bottom, the next row 72 higher; the label in MS Sans Serif 8 centred under the
//! picture, its first line 4 below it, wrapped at spaces into lines of at most `WRAP` pixels; the
//! active (selected) icon's label in a navy box with white letters, 2 wider than its letters on each
//! side.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;

use super::Scheme;

/// The cells' width and height.
pub const CELL: (i32, i32) = (75, 72);
/// The picture's left in its cell.
pub const ICON_X: i32 = 23;
/// The bottom row's picture: this far above the screen's bottom.
pub const BOTTOM_Y: i32 = 70;
/// The widest line of a label (3.1's "Wrap Title": "Character Map" stays on one line, "Clipboard
/// Viewer" does not).
pub const WRAP: i32 = 72;
/// From the picture's bottom to the label's first cell.
pub const LABEL_GAP: i32 = 2;

/// How many icons a row holds on a screen `w` wide.
pub fn per_row(w: i32) -> usize {
    (w / CELL.0).max(1) as usize
}

/// The top left of the `i`-th icon's picture on a screen `w` x `h` (1x pixels).
pub fn picture_at(i: usize, w: i32, h: i32) -> (i32, i32) {
    let n = per_row(w);
    let (col, row) = ((i % n) as i32, (i / n) as i32);
    (col * CELL.0 + ICON_X, h - BOTTOM_Y - CELL.1 * row)
}

/// A label wrapped at spaces into lines no wider than `WRAP` (a single word wider than that stays
/// whole on its line).
pub fn wrap(font: &Font, text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && font.measure(&candidate) > WRAP {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// A wrapped label's lines, each with its place from the text's left, and the text's width. 3.1
/// (DrawText's word break) counted the space a line was broken at as part of that line: the widest
/// line with its space sets the width, each line is centred in it with its space (Program Manager's
/// "Clipboard Viewer": "Clipboard " 47 wide, "Viewer" 7 in; capture 02).
pub fn label_lines(font: &Font, text: &str) -> (Vec<(String, i32)>, i32) {
    let lines = wrap(font, text);
    let n = lines.len();
    let space = font.measure(" ");
    let widths: Vec<i32> = lines.iter().enumerate().map(|(k, l)| font.measure(l) + if k + 1 < n { space } else { 0 }).collect();
    let w = widths.iter().copied().max().unwrap_or(0);
    (lines.into_iter().zip(widths).map(|(l, lw)| (l, (w - lw) / 2)).collect(), w)
}

/// The label's lines and their box (the selection's navy), for a picture at (x, y).
pub fn label_box(font: &Font, text: &str, x: i32, y: i32) -> (Vec<String>, Rect) {
    let (lines, w) = label_lines(font, text);
    let centre = x + 16;
    let bx = centre - (w + 4) / 2;
    (lines.into_iter().map(|(l, _)| l).collect::<Vec<_>>(), Rect::new(bx, y + 32 + LABEL_GAP, w + 4, font.height * wrap(font, text).len() as i32))
}

/// Paints one minimized window: its picture at (x, y) and its label; `selected`: the active icon.
#[allow(clippy::too_many_arguments)]
pub fn paint_icon(fb: &mut Framebuffer, x: i32, y: i32, picture: &Icon, label: &str, selected: bool, s: &Scheme, font: &Font) {
    fb.draw_icon(picture, x, y);
    let (_, b) = label_box(font, label, x, y);
    if selected {
        fb.fill(b, s.highlight);
    }
    let color = if selected { s.highlight_text } else { s.window_text };
    // The letters 1 in from the box's left (3 from its right), each line centred with the space it
    // was broken at (`label_lines`).
    // The desktop's icon titles round a half pixel to the right (capture 35: "(Untitled)" under
    // "Calendar - "), Program Manager's to the left (`progman::item_label`).
    let (lines, w) = label_lines(font, label);
    let (n, space) = (lines.len(), font.measure(" "));
    for (k, (line, _)) in lines.iter().enumerate() {
        let lw = font.measure(line) + if k + 1 < n { space } else { 0 };
        let dx = (w - lw + 1) / 2;
        font.draw(fb, b.x + 1 + dx, b.y + k as i32 * font.height, line, color);
    }
}

/// What a press at (x, y) of the desktop hits: the icon's index, by its picture or its label.
pub fn hit(font: &Font, labels: &[String], w: i32, h: i32, x: i32, y: i32) -> Option<usize> {
    labels.iter().enumerate().find_map(|(i, label)| {
        let (px, py) = picture_at(i, w, h);
        let pic = Rect::new(px, py, 32, 32);
        let (_, b) = label_box(font, label, px, py);
        (pic.contains(x, y) || b.contains(x, y)).then_some(i)
    })
}

/// A picture of today's Windows reduced to 3.1's 16 colors: each pixel the nearest of the 16, see-
/// through below half alpha (3.1 knew no other kind of icon).
pub fn sixteen(picture: &Icon) -> Icon {
    let pixels = picture
        .pixels
        .iter()
        .map(|&p| if p >> 24 < 0x80 { 0 } else { crate::colors16::convert(crate::theme::Era::Win2000, p | 0xFF00_0000) })
        .collect();
    Icon { width: picture.width, height: picture.height, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_is_the_captures() {
        assert_eq!(per_row(640), 8);
        assert_eq!(picture_at(0, 640, 480), (23, 410));
        assert_eq!(picture_at(7, 640, 480), (548, 410));
        assert_eq!(picture_at(8, 640, 480), (23, 338));
    }

    #[test]
    fn labels_wrap_as_3_1_wrapped_them() {
        let f = crate::win31::small();
        assert_eq!(wrap(f, "Character Map"), vec!["Character Map"]);
        assert_eq!(wrap(f, "Clipboard Viewer"), vec!["Clipboard", "Viewer"]);
        assert_eq!(wrap(f, "Write - (Untitled)"), vec!["Write -", "(Untitled)"]);
        assert_eq!(wrap(f, "Program Manager"), vec!["Program", "Manager"]);
    }
}
