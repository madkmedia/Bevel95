//! Windows 3.1's desktop under the 3.1 style: only the minimized windows, as icons in rows from
//! the bottom-left (measured on captures 25 to 37): the cells 75 wide (Desktop > Icons Spacing 75),
//! the 32 x 32 picture centred in its cell (x = 75 i + 23); the label in MS Sans Serif 8 centred
//! under the picture, its first line 2 below it, wrapped at spaces into lines of at most `WRAP`
//! pixels; the active (selected) icon's label in a navy box with white letters, 2 wider than its
//! letters on each side.
//!
//! Real 3.1 (Wrap Title on, its default) drew a label as long as it was: a word wider than the
//! cell on one line running over its neighbours, every line of a long title running down over the
//! row below (captures L01 to L06, 2026-12-10). Bevel95 departs from that for today's long titles
//! and file names (the person's request): a word wider than the line is broken across lines, an
//! unselected label shows at most `MAX_LINES` lines (the last ending in "..." when cut), and only
//! the selected icon's label shows whole, on top of the others, as 3.1 drew it. Program Manager's
//! group icons keep 3.1's measured rows (`picture_at`); the desktop's rows (`screen_picture_at`) are
//! 1 pixel further apart and the bottom row 3 pixels higher than 3.1's, so that three lines of a
//! label fit between two rows and above the screen's bottom.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;

use super::Scheme;

/// The cells' width and height as 3.1 measured them (Program Manager's group icons).
pub const CELL: (i32, i32) = (75, 72);
/// The picture's left in its cell.
pub const ICON_X: i32 = 23;
/// The bottom row's picture: this far above the bottom (3.1's, Program Manager's group icons).
pub const BOTTOM_Y: i32 = 70;
/// The widest line of a label (3.1's "Wrap Title": "Character Map" stays on one line, "Clipboard
/// Viewer" does not).
pub const WRAP: i32 = 72;
/// From the picture's bottom to the label's first cell.
pub const LABEL_GAP: i32 = 2;
/// The most lines an unselected label shows (the selected one shows all of them).
pub const MAX_LINES: usize = 3;
/// The desktop's rows: the bottom row's picture this far above the screen's bottom, and the rows
/// this far apart: the picture (32), the gap (2) and three lines of 13 (39) = 73, so nothing of a
/// three-line label is cut by the screen's bottom or touches the row below.
pub const SCREEN_BOTTOM_Y: i32 = 73;
pub const SCREEN_ROW: i32 = 73;

/// How many icons a row holds on a screen `w` wide.
pub fn per_row(w: i32) -> usize {
    (w / CELL.0).max(1) as usize
}

/// The top left of the `i`-th icon's picture in an area `w` x `h` (1x pixels), on 3.1's measured
/// rows (Program Manager's group icons).
pub fn picture_at(i: usize, w: i32, h: i32) -> (i32, i32) {
    let n = per_row(w);
    let (col, row) = ((i % n) as i32, (i / n) as i32);
    (col * CELL.0 + ICON_X, h - BOTTOM_Y - CELL.1 * row)
}

/// The top left of the `i`-th minimized window's picture on a screen `w` x `h` (1x pixels, the
/// screen's whole pixels): rows from the bottom, left to right, a new row above when one is full.
pub fn screen_picture_at(i: usize, w: i32, h: i32) -> (i32, i32) {
    let n = per_row(w);
    let (col, row) = ((i % n) as i32, (i / n) as i32);
    (col * CELL.0 + ICON_X, h - SCREEN_BOTTOM_Y - SCREEN_ROW * row)
}

/// How many icons the screen `w` x `h` shows: whole rows whose picture and three label lines lie
/// on the screen. The windows minimized after them are reached by the Task List (Ctrl+Esc).
pub fn screen_holds(w: i32, h: i32) -> usize {
    let rows = if h < SCREEN_BOTTOM_Y { 0 } else { ((h - SCREEN_BOTTOM_Y) / SCREEN_ROW + 1) as usize };
    rows * per_row(w)
}

/// The longest start of `text` (at least one character) no wider than `width`, as a byte index.
fn fitting_prefix(font: &Font, text: &str, width: i32) -> usize {
    let mut end = 0;
    for (i, ch) in text.char_indices() {
        let next = i + ch.len_utf8();
        if end > 0 && font.measure(&text[..next]) > width {
            break;
        }
        end = next;
    }
    end
}

/// A label's lines, each with whether it was broken at a space (3.1 counted that space as part of
/// the line: `label_lines`). Runs of spaces count as one; a word wider than `WRAP` is broken across
/// lines (between any two characters; East Asian text also between its characters, `text::pieces`).
fn wrap_marked(font: &Font, text: &str) -> Vec<(String, bool)> {
    let mut lines: Vec<(String, bool)> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        for (k, piece) in crate::text::pieces(word).into_iter().enumerate() {
            let sep = if k == 0 && !line.is_empty() { " " } else { "" };
            let candidate = format!("{line}{sep}{piece}");
            if line.is_empty() || font.measure(&candidate) <= WRAP {
                line = candidate;
            } else {
                lines.push((std::mem::take(&mut line), k == 0));
                line = piece.to_string();
            }
            // A word wider than the line: broken where the line is full.
            while font.measure(&line) > WRAP {
                let cut = fitting_prefix(font, &line, WRAP);
                if cut >= line.len() {
                    break;
                }
                let rest = line.split_off(cut);
                lines.push((std::mem::replace(&mut line, rest), false));
            }
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push((line, false));
    }
    lines
}

/// A label wrapped into lines no wider than `WRAP`: at spaces, and a word wider than that broken
/// across lines.
pub fn wrap(font: &Font, text: &str) -> Vec<String> {
    wrap_marked(font, text).into_iter().map(|(l, _)| l).collect()
}

/// The lines a label shows: all of them when `selected`, else at most `MAX_LINES`, the last one
/// ending in "..." when there were more.
fn shown_marked(font: &Font, text: &str, selected: bool) -> Vec<(String, bool)> {
    let mut lines = wrap_marked(font, text);
    if selected || lines.len() <= MAX_LINES {
        return lines;
    }
    lines.truncate(MAX_LINES);
    let last = &mut lines[MAX_LINES - 1];
    let mut text = last.0.clone();
    while !text.is_empty() && font.measure(&format!("{text}...")) > WRAP {
        text.pop();
    }
    *last = (format!("{}...", text.trim_end()), false);
    lines
}

/// The lines a label shows (`shown_marked`).
pub fn shown_lines(font: &Font, text: &str, selected: bool) -> Vec<String> {
    shown_marked(font, text, selected).into_iter().map(|(l, _)| l).collect()
}

/// The lines shown, each with its place from the text's left, and the text's width. 3.1 (DrawText's
/// word break) counted the space a line was broken at as part of that line: the widest line with
/// its space sets the width, each line is centred in it with its space (Program Manager's
/// "Clipboard Viewer": "Clipboard " 47 wide, "Viewer" 7 in; capture 02).
fn placed(font: &Font, lines: Vec<(String, bool)>) -> (Vec<(String, i32)>, i32) {
    let space = font.measure(" ");
    let widths: Vec<i32> = lines.iter().map(|(l, at_space)| font.measure(l) + if *at_space { space } else { 0 }).collect();
    let w = widths.iter().copied().max().unwrap_or(0);
    (lines.into_iter().zip(widths).map(|((l, _), lw)| (l, (w - lw) / 2)).collect(), w)
}

/// A label's lines with their places and its width, as shown when `selected` or not.
pub fn label_lines_shown(font: &Font, text: &str, selected: bool) -> (Vec<(String, i32)>, i32) {
    placed(font, shown_marked(font, text, selected))
}

/// A label's lines (all of them) with their places and its width.
pub fn label_lines(font: &Font, text: &str) -> (Vec<(String, i32)>, i32) {
    label_lines_shown(font, text, true)
}

/// The label's box (the selection's navy) for a picture at (x, y), shown whole (selected).
pub fn label_box(font: &Font, text: &str, x: i32, y: i32) -> (Vec<String>, Rect) {
    label_box_shown(font, text, x, y, true, None)
}

/// The label's box for a picture at (x, y) as shown (`selected` or not), kept inside `within`
/// when given (a selected label is moved up and sideways onto the screen, never cut by its edge).
pub fn label_box_shown(font: &Font, text: &str, x: i32, y: i32, selected: bool, within: Option<Rect>) -> (Vec<String>, Rect) {
    let (lines, w) = label_lines_shown(font, text, selected);
    let centre = x + 16;
    let mut b = Rect::new(centre - (w + 4) / 2, y + 32 + LABEL_GAP, w + 4, font.height * lines.len() as i32);
    if let Some(area) = within {
        b.x = b.x.min(area.right() - b.w).max(area.x);
        b.y = b.y.min(area.bottom() - b.h).max(area.y);
    }
    (lines.into_iter().map(|(l, _)| l).collect(), b)
}

/// Paints one minimized window: its picture at (x, y) and its label; `selected`: the active icon.
#[allow(clippy::too_many_arguments)]
pub fn paint_icon(fb: &mut Framebuffer, x: i32, y: i32, picture: &Icon, label: &str, selected: bool, s: &Scheme, font: &Font) {
    paint_icon_in(fb, x, y, picture, label, selected, s, font, None);
}

/// `paint_icon`, its label kept inside `within` (the screen) when given.
#[allow(clippy::too_many_arguments)]
pub fn paint_icon_in(fb: &mut Framebuffer, x: i32, y: i32, picture: &Icon, label: &str, selected: bool, s: &Scheme, font: &Font, within: Option<Rect>) {
    fb.draw_icon(picture, x, y);
    let (_, b) = label_box_shown(font, label, x, y, selected, within);
    if selected {
        fb.fill(b, s.highlight);
    }
    let color = if selected { s.highlight_text } else { s.window_text };
    // The letters 1 in from the box's left (3 from its right), each line centred with the space it
    // was broken at (`placed`).
    // The desktop's icon titles round a half pixel to the right (capture 35: "(Untitled)" under
    // "Calendar - "), Program Manager's to the left (`progman::item_label`).
    let lines = shown_marked(font, label, selected);
    let space = font.measure(" ");
    let widths: Vec<i32> = lines.iter().map(|(l, at_space)| font.measure(l) + if *at_space { space } else { 0 }).collect();
    let w = widths.iter().copied().max().unwrap_or(0);
    for (k, ((line, _), lw)) in lines.iter().zip(widths).enumerate() {
        let dx = (w - lw + 1) / 2;
        font.draw(fb, b.x + 1 + dx, b.y + k as i32 * font.height, line, color);
    }
}

/// What a press at (x, y) of an area `w` x `h` hits, the icons on 3.1's measured rows
/// (`picture_at`): the icon's index, by its picture or its label (the whole label).
pub fn hit(font: &Font, labels: &[String], w: i32, h: i32, x: i32, y: i32) -> Option<usize> {
    labels.iter().enumerate().find_map(|(i, label)| {
        let (px, py) = picture_at(i, w, h);
        let pic = Rect::new(px, py, 32, 32);
        let (_, b) = label_box(font, label, px, py);
        (pic.contains(x, y) || b.contains(x, y)).then_some(i)
    })
}

/// What a press at (x, y) of the desktop's screen `w` x `h` hits (`screen_picture_at`): the
/// selected icon's whole label first (it lies on top), then each icon by its picture or its label
/// as shown. Only the icons the screen holds (`screen_holds`).
pub fn screen_hit(font: &Font, labels: &[String], selected: Option<usize>, w: i32, h: i32, x: i32, y: i32) -> Option<usize> {
    let area = Rect::new(0, 0, w, h);
    let shown = labels.len().min(screen_holds(w, h));
    let at = |i: usize| {
        let (px, py) = screen_picture_at(i, w, h);
        let (_, b) = label_box_shown(font, &labels[i], px, py, selected == Some(i), Some(area));
        Rect::new(px, py, 32, 32).contains(x, y) || b.contains(x, y)
    };
    if let Some(s) = selected.filter(|&s| s < shown)
        && at(s)
    {
        return Some(s);
    }
    (0..shown).find(|&i| at(i))
}

/// Paints the desktop's minimized windows on a screen `area` (1x, the screen's whole pixels): the
/// icons the screen holds, the selected one last (its whole label over the others).
pub fn paint_screen(fb: &mut Framebuffer, area: Rect, icons: &[(&Icon, &str)], selected: Option<usize>, s: &Scheme, font: &Font) {
    let shown = icons.len().min(screen_holds(area.w, area.h));
    let order = (0..shown).filter(|&i| Some(i) != selected).chain(selected.filter(|&i| i < shown));
    for i in order {
        let (x, y) = screen_picture_at(i, area.w, area.h);
        let (picture, label) = icons[i];
        paint_icon_in(fb, area.x + x, area.y + y, picture, label, selected == Some(i), s, font, Some(area));
    }
}

/// A picture of today's Windows reduced to 3.1's 16 colors at its own size (`super::reduce`).
pub fn sixteen(picture: &Icon) -> Icon {
    super::reduce::reduce(picture, picture.width.max(1))
}

/// One of 3.1's own pictures made smaller (Program Manager's 16 x 16 window picture): each pixel
/// the nearest of the 16, see-through below half alpha; no pattern (a crisp small drawing).
pub fn nearest_sixteen(picture: &Icon) -> Icon {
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

    /// Every line no wider than the line, every character kept, in order.
    fn sound(f: &Font, text: &str) {
        let lines = wrap(f, text);
        for l in &lines {
            assert!(f.measure(l) <= WRAP, "{l:?} of {text:?} is {} wide", f.measure(l));
        }
        let kept: String = lines.concat().chars().filter(|c| *c != ' ').collect();
        let given: String = text.chars().filter(|c| *c != ' ').collect();
        assert_eq!(kept, given, "{text:?}");
    }

    #[test]
    fn a_word_wider_than_the_line_is_broken() {
        let f = crate::win31::small();
        let long = "some_very_long_file_name_without_any_spaces_at_all.txt - Notepad";
        sound(f, long);
        let lines = wrap(f, long);
        assert!(lines.len() > 3);
        assert_eq!(lines.last().map(String::as_str), Some("Notepad"));
        sound(f, "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW");
        sound(f, "Notepad - WWWWWWWW.WWW");
        // A word that fits starts its own line; one that does not is broken where the line is full.
        assert_eq!(wrap(f, "Notepad - WWWWWWWW.WWW")[0], "Notepad -");
    }

    #[test]
    fn unselected_labels_show_three_lines_at_most() {
        let f = crate::win31::small();
        let long = "Program Manager - [Aaaa Bbbb Cccc Dddd Eeee Ffff ]";
        let all = wrap(f, long);
        assert!(all.len() >= 4, "{all:?}");
        let shown = shown_lines(f, long, false);
        assert_eq!(shown.len(), MAX_LINES);
        assert!(shown[2].ends_with("..."), "{shown:?}");
        assert!(shown.iter().all(|l| f.measure(l) <= WRAP));
        assert_eq!(shown_lines(f, long, true), all, "the selected label shows whole");
        // Three lines or fewer: no dots.
        assert_eq!(shown_lines(f, "Clipboard Viewer", false), vec!["Clipboard", "Viewer"]);
    }

    #[test]
    fn empty_and_blank_titles_have_one_empty_line() {
        let f = crate::win31::small();
        assert_eq!(wrap(f, ""), vec![""]);
        assert_eq!(wrap(f, "     "), vec![""]);
        assert_eq!(shown_lines(f, "   ", false), vec![""]);
        assert_eq!(wrap(f, "a   b"), vec!["a b"]);
    }

    #[test]
    fn east_asian_names_break_between_their_characters() {
        let f = crate::win31::small();
        // Through the extra characters' way (fetched from Windows, or "?" where it cannot be): a
        // name without spaces still breaks, and no line is wider than the line.
        let name = "新しいテキスト ドキュメント - メモ帳 新しいテキストドキュメントの長い名前";
        sound(f, name);
        assert!(wrap(f, name).len() > 1);
        sound(f, "한국어파일이름이아주길어요한국어파일이름이아주길어요");
    }

    #[test]
    fn no_label_runs_into_its_neighbours_cell() {
        let f = crate::win31::small();
        for title in ["some_long_name_without_spaces.txt - Notepad", "WWWWWWWWWWWWWW", "Program Manager - [Aaaa Bbbb Cccc Dddd Eeee Ffff ]", "x"] {
            let (px, _) = screen_picture_at(1, 640, 480);
            let (_, b) = label_box_shown(f, title, px, 400, false, None);
            // The letters lie inside the cell (75 i .. 75 (i + 1)); only the selected box may go wider.
            assert!(b.x + 1 >= CELL.0 && b.right() - 3 <= 2 * CELL.0, "{title}: {b:?}");
        }
    }

    #[test]
    fn three_lines_fit_above_the_screens_bottom_and_between_rows() {
        let f = crate::win31::small();
        assert_eq!(f.height, 13);
        let three = 32 + LABEL_GAP + MAX_LINES as i32 * f.height;
        assert_eq!(three, 73);
        assert!(SCREEN_BOTTOM_Y >= three && SCREEN_ROW >= three);
        // Sizes 1 to 3 on screens 768, 1080 and 1440 high (and one not a multiple of anything): the
        // desktop's 1x height is the screen's whole 1x pixels.
        for size in 1..=3 {
            for (sw, sh) in [(1366, 768), (1920, 1080), (2560, 1440), (1600, 1001)] {
                let (w, h) = (sw / size, sh / size);
                let n = screen_holds(w, h);
                assert!(n >= per_row(w), "{sw}x{sh} at {size}");
                let long = "Program Manager - [Aaaa Bbbb Cccc Dddd Eeee Ffff ]";
                for i in 0..n {
                    let (x, y) = screen_picture_at(i, w, h);
                    assert!(y >= 0 && x >= 0 && x + 32 <= w, "{i} at {sw}x{sh}/{size}");
                    let (_, b) = label_box_shown(f, long, x, y, false, None);
                    assert!(b.bottom() <= h, "bottom row cut at {sw}x{sh}/{size}: {b:?}");
                    if i >= per_row(w) {
                        // The row below: its picture starts at or after this label's end.
                        let (_, below) = screen_picture_at(i - per_row(w), w, h);
                        assert!(b.bottom() <= below, "overlap at {sw}x{sh}/{size}");
                    }
                }
                // The next icon would lie above the screen's top.
                let (_, y) = screen_picture_at(n, w, h);
                assert!(y < 0, "{sw}x{sh}/{size}");
            }
        }
    }

    #[test]
    fn a_selected_label_stays_on_the_screen() {
        let f = crate::win31::small();
        let area = Rect::new(0, 0, 640, 480);
        let long = "Program Manager - [Aaaa Bbbb Cccc Dddd Eeee Ffff ]";
        let (x, y) = screen_picture_at(0, 640, 480);
        let (lines, b) = label_box_shown(f, long, x, y, true, Some(area));
        assert!(lines.len() > MAX_LINES);
        assert!(b.bottom() <= 480 && b.x >= 0, "{b:?}");
    }

    #[test]
    fn sixty_icons_fill_rows_from_the_bottom_and_the_rest_wait_in_the_task_list() {
        // 60 minimized windows at size 2 on 2560 x 1440 (1280 x 720 at 1x): 17 a row, 9 rows.
        assert_eq!(per_row(1280), 17);
        assert_eq!(screen_holds(1280, 720), 17 * 9);
        let (x0, y0) = screen_picture_at(0, 1280, 720);
        let (x16, y16) = screen_picture_at(16, 1280, 720);
        let (x17, y17) = screen_picture_at(17, 1280, 720);
        assert_eq!((x0, y0), (23, 720 - 73));
        assert_eq!(y16, y0);
        assert!(x16 > x0);
        assert_eq!((x17, y17), (23, y0 - 73));
        // A small screen: 640 x 480 holds 6 rows of 8; the 49th and later are not drawn.
        assert_eq!(screen_holds(640, 480), 48);
        let labels: Vec<String> = (0..60).map(|i| format!("Window {i}")).collect();
        let (x, y) = screen_picture_at(55, 640, 480);
        assert_eq!(screen_hit(f(), &labels, None, 640, 480, x + 5, y + 5), None);
        let (x, y) = screen_picture_at(40, 640, 480);
        assert_eq!(screen_hit(f(), &labels, None, 640, 480, x + 5, y + 5), Some(40));
    }

    fn f() -> &'static Font {
        crate::win31::small()
    }

    #[test]
    fn the_selected_icons_whole_label_is_hit_first() {
        let mut labels: Vec<String> = (0..9).map(|i| format!("W{i}")).collect();
        labels[8] = "Program Manager - [Aaaa Bbbb Cccc Dddd Eeee Ffff ]".to_string();
        // Icon 8 is on the second row, above icon 0; selected, its whole label runs down over
        // icon 0's picture, and a press there is on the label (it lies on top).
        let (x0, y0) = screen_picture_at(0, 640, 480);
        let (x8, y8) = screen_picture_at(8, 640, 480);
        assert_eq!(x8, x0);
        let (_, b) = label_box_shown(f(), &labels[8], x8, y8, true, Some(Rect::new(0, 0, 640, 480)));
        let point = (x0 + 16, y0 + 8);
        assert!(b.contains(point.0, point.1), "{b:?}");
        assert_eq!(screen_hit(f(), &labels, Some(8), 640, 480, point.0, point.1), Some(8));
        assert_eq!(screen_hit(f(), &labels, None, 640, 480, point.0, point.1), Some(0));
    }
}
