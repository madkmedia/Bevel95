//! Tooltips: the small pale yellow boxes that name what is under the pointer (a notification
//! icon, the clock's date). Windows' tooltip control draws them the same way in 95, 98 and
//! 2000: a 1px Window Frame border, Info Background inside, Info Text in the menu font, the
//! text 2px in from the border at the sides and 1px at the top and bottom (one line is 17
//! high). Measured on screenshots S10 (2000) and S13 (98), whose wrapped lines count their
//! trailing space, as DrawText does.

use crate::fb::{Framebuffer, Rect};
use crate::scale::Scale;
use crate::text::Font;
use crate::theme::{Era, Theme};

/// Space between the border and the text, at the sides and at the top and bottom.
const PAD_X: i32 = 2;
const PAD_Y: i32 = 1;

/// The lines of a tooltip: a program's text may hold line breaks.
pub(crate) fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|line| line.trim_end_matches('\r'))
}

/// The tooltip's size for `text`, border included.
pub fn size(font: &Font, text: &str) -> (i32, i32) {
    let letters = font.taskbar(12);
    let widest = lines(text).map(|line| letters.measure(line)).max().unwrap_or(0);
    let count = lines(text).count() as i32;
    (1 + PAD_X + widest + PAD_X + 1, 1 + PAD_Y + count * font.height + PAD_Y + 1)
}

/// Where a tooltip `w`×`h` goes (its top-left corner) for the pointer at `pointer`, the way
/// Windows' tooltip control places it: at the pointer's x and `below` under it; when that runs
/// past `work`'s bottom (the bar is there), on top of the thing it describes, its bottom edge on
/// `tool`'s top edge; then moved left to end `margin` inside the screen's right edge. Windows 98
/// on the reference PC: the clock's tooltip stays put whichever part of the clock the pointer
/// is on, and ends 1px before the right edge. Works in any units (the platform uses screen
/// pixels).
#[allow(clippy::too_many_arguments)]
pub fn place(pointer: (i32, i32), w: i32, h: i32, tool: Rect, screen: Rect, work: Rect, below: i32, margin: i32) -> (i32, i32) {
    let mut y = pointer.1 + below;
    if y + h > work.bottom() {
        y = tool.y - h;
    }
    let x = pointer.0.min(screen.right() - margin - w).max(screen.x);
    (x, y.max(screen.y))
}

/// Where a Quick Launch icon's tooltip `w`×`h` goes (the Reference PCs' captures, docs/theme-spec.md
/// "Quick Launch"): Windows 98 as the notification area's, at the pointer's x with its bottom edge
/// on the button's top (rows 559..575 over buttons from 576); Windows 2000 over the bar, one pixel
/// left of the pointer, its bottom row 16 below the bar's top (588 with the bar at 572; a two-line
/// tooltip grows upward). Then kept `margin` inside the screen's right edge. `unit`: the bar's
/// scale (the platform works in screen pixels).
#[allow(clippy::too_many_arguments)]
pub fn place_quick_launch(era: Era, pointer: (i32, i32), w: i32, h: i32, tool: Rect, bar_top: i32, screen: Rect, margin: i32, unit: Scale) -> (i32, i32) {
    let (x, y) = match era {
        Era::Win2000 => (pointer.0 - unit.len(1), bar_top + unit.at(17) - h),
        _ => (pointer.0, tool.y - h),
    };
    (x.min(screen.right() - margin - w).max(screen.x), y.max(screen.y))
}

/// Where a Quick Launch icon's tooltip `w`×`h` goes on XP's bar (the XP Reference PC,
/// `xp-quick-launch/ql-tooltip-ie` and `-showdesktop`, the bar at 570): over the bar, its left edge
/// at the pointer's x, its bottom row 15 below the bar's top (585; XP's drop shadow below it to 589
/// is not drawn); a two-line tooltip grows upward. Then kept `margin` inside the screen's right edge.
pub fn place_quick_launch_xp(pointer: (i32, i32), w: i32, h: i32, bar_top: i32, screen: Rect, margin: i32, unit: Scale) -> (i32, i32) {
    let (x, y) = (pointer.0, bar_top + unit.at(16) - h);
    (x.min(screen.right() - margin - w).max(screen.x), y.max(screen.y))
}

/// Paints a tooltip for `text` filling the framebuffer (made `size` big).
pub fn paint(fb: &mut Framebuffer, theme: &Theme, font: &Font, text: &str) {
    let c = &theme.colors;
    let all = Rect::new(0, 0, fb.width, fb.height);
    crate::colors16::fill(fb, theme, all, c.tip_face);
    fb.frame(all, c.tip_border, c.tip_border);
    let letters = font.taskbar(12);
    for (i, line) in lines(text).enumerate() {
        letters.draw(fb, 1 + PAD_X, 1 + PAD_Y + i as i32 * font.height, line, c.tip_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltips_sit_on_top_of_the_tray_and_inside_the_screen() {
        // Windows 98 on an 800×600 screen, the bar from y = 572: the clock's tooltip (142×17)
        // for the pointer at (759, 589) or (759, 583) is at (657, 561), on top of the clock
        // (from y = 578); the first icon's (123×17, the icon from y = 579) at (676, 562).
        let screen = Rect::new(0, 0, 800, 600);
        let work = Rect::new(0, 0, 800, 572);
        let clock = Rect::new(744, 578, 52, 18);
        assert_eq!(place((759, 589), 142, 17, clock, screen, work, 20, 1), (657, 561));
        assert_eq!(place((759, 583), 142, 17, clock, screen, work, 20, 1), (657, 561));
        assert_eq!(place((705, 589), 123, 17, Rect::new(703, 579, 16, 16), screen, work, 20, 1), (676, 562));
        // With room below the pointer: at the pointer, below it.
        assert_eq!(place((100, 100), 50, 17, Rect::new(90, 95, 16, 16), screen, work, 20, 1), (100, 120));
    }

    #[test]
    fn quick_launch_tooltips_sit_where_each_look_put_them() {
        // The captures: 98's Show Desktop tooltip (76×17) for the pointer at x 126 over the third
        // button (y 576): x 126..201, y 559..575. 2000's (74×17) for the pointer at 82: x 81..154,
        // y 572..588; its two-line Internet Explorer tooltip (302×30) at 105: x 104..405, y 559..588.
        let screen = Rect::new(0, 0, 800, 600);
        let button = Rect::new(115, 576, 23, 22);
        assert_eq!(place_quick_launch(Era::Win98, (126, 586), 76, 17, button, 572, screen, 1, Scale::ONE), (126, 559));
        assert_eq!(place_quick_launch(Era::Win2000, (82, 586), 74, 17, button, 572, screen, 1, Scale::ONE), (81, 572));
        assert_eq!(place_quick_launch(Era::Win2000, (105, 586), 302, 30, button, 572, screen, 1, Scale::ONE), (104, 559));
        // XP's (the bar at 570): Show Desktop's 79×17 for the pointer at 139: x 139..217, y
        // 569..585; Internet Explorer's two lines 307×30 at 117: x 117..423, y 556..585.
        assert_eq!(place_quick_launch_xp((139, 586), 79, 17, 570, screen, 1, Scale::ONE), (139, 569));
        assert_eq!(place_quick_launch_xp((117, 586), 307, 30, 570, screen, 1, Scale::ONE), (117, 556));
    }

    #[test]
    fn one_line_is_17_high_and_6_wider_than_its_text() {
        let font = Font::new(
            "t".into(),
            false,
            13,
            11,
            vec![
                crate::text::Glyph { ch: '?', advance: 5, ink_x: 0, ink_w: 0, ink: Vec::new() },
                crate::text::Glyph { ch: 'a', advance: 6, ink_x: 0, ink_w: 0, ink: Vec::new() },
            ],
        )
        .expect("a font");
        assert_eq!(size(&font, "aa"), (18, 17));
        assert_eq!(size(&font, "a\naaa\r\n"), (24, 43));
    }
}
