//! Quick Launch on Windows XP's bar (decisions.md, "Quick Launch", XP; docs/theme-spec.md, "Quick
//! Launch on XP's bar"): the person's shortcuts and the built-in icons as small buttons right of the
//! Start button, drawn as XP drew them, from Luna's own pictures (bevel-art `xp/quick-*`).
//!
//! XP's taskbar is locked as it ships ("Lock the Taskbar" ticked) and Bevel95 has no such command:
//! the band is always drawn locked, so it has no grips and no width to drag. The band's rules that
//! are not XP's own (the folder, the icons, what a click starts, the menus' commands, the setting)
//! are `quick_launch`'s, shared with the classic looks; the layout is given to the bar in the same
//! `quick_launch::Layout`, so its clicks, tooltips and the "»" list work as there.

use crate::art::{self, Look};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::quick_launch::{Band, Control, Layout, Shape};
use crate::theme::TaskMetrics;

/// The first button from the Start button's right edge (the XP Reference PC: buttons from x 106 on a
/// bar whose Start button ends at 98, `ql-on-locked-0tasks`).
pub const FIRST_FROM_START: i32 = 8;
/// A button: 23 wide (the icons' step), from bar row 3, 25 rows tall (`ql-hot-ie`: x 106..128,
/// y 3..27); its icon 3 in and 4 down (x 109, y 7).
pub const BUTTON_W: i32 = 23;
pub const BUTTON_Y: i32 = 3;
pub const BUTTON_H: i32 = 25;
pub const ICON_X: i32 = 3;
pub const ICON_Y: i32 = 4;
/// The task buttons after the band's last button (two icons: the last button ends at 151, the
/// first task button starts at 158, `ql-on-locked-1task`).
pub const TASKS_AFTER: i32 = 6;

/// Luna's TaskBar::Toolbar.Button (TaskBandButtonNoEdge, 13x168: 6 states of 28; margins 8, 3,
/// 18, 8) and TaskBar::Rebar.Chevron's glyph (TaskbarChevron, 8x72: 6 states of 12).
const BUTTON_PIC: art::Pic = art::pic_exactly::<{ 13 * 168 * 4 }>("xp/quick-button", Look::WinXp);
const CHEVRON_PIC: art::Pic = art::pic_exactly::<{ 8 * 72 * 4 }>("xp/quick-chevron", Look::WinXp);
const BUTTON_MARGINS: (i32, i32, i32, i32) = (8, 3, 18, 8);

/// The button's states in Luna's picture (0-based): normal (see-through), under the pointer,
/// pressed.
const HOT: i32 = 1;
const PRESSED: i32 = 2;

fn picture(bytes: art::Pic, w: i32) -> Icon {
    crate::luna::icon_of(bytes, w)
}

/// The band of `shape`'s icons on XP's bar: the Start button `start`, the task area ending at
/// `tasks_right` (before the notification area), `task` the task buttons' measures (the band
/// leaves room for one task button at its full width and the scroll arrows, as the classic band
/// does: `quick_launch::max_width`). The icons that do not fit are left out and reached through
/// the "»" (XP's rebar chevron), as Windows 2000's band does.
pub fn layout(start: Rect, tasks_right: i32, shape: &Shape, task: &TaskMetrics, bar_h: i32) -> Layout {
    let first = start.right() + FIRST_FROM_START;
    let n = shape.icons;
    let need = task.width + task.spacing + task.scroll_w;
    // The room the band's buttons may take: up to where the task area keeps its one button.
    let room = (tasks_right - need - TASKS_AFTER - first).max(0);
    let at = |i: usize| Rect::new(first + i as i32 * BUTTON_W, BUTTON_Y, BUTTON_W, BUTTON_H);
    let all = n as i32 * BUTTON_W;
    let (shown, chevron) = if all <= room {
        (n, None)
    } else {
        // Whole buttons ending at least 4 columns before the "»", which ends 2 before the task
        // band (`ql-many-icons-unlocked-chevron`: the last button ends at 184, the "»" 189..205,
        // the task band's grip at 208).
        let room = room + TASKS_AFTER - CHEVRON_AFTER - CHEVRON_W - CHEVRON_GAP;
        let k = ((room.max(0) / BUTTON_W) as usize).min(n);
        (k, Some(Rect::new(first + k as i32 * BUTTON_W + CHEVRON_GAP, BUTTON_Y, CHEVRON_W, BUTTON_H)))
    };
    let buttons: Vec<Rect> = (0..shown).map(at).collect();
    let (end, tasks_left) = match chevron {
        Some(c) => (c.right(), c.right() + CHEVRON_AFTER),
        None => (first + shown as i32 * BUTTON_W, first + shown as i32 * BUTTON_W + TASKS_AFTER),
    };
    let left = start.right();
    let width = tasks_left - left;
    Layout {
        rect: Rect::new(left, 0, width, bar_h),
        line: left,
        grip: left,
        buttons,
        view: (first, end),
        left: None,
        right: None,
        chevron,
        hidden: (shown..n).collect(),
        scroll: 0,
        max_scroll: 0,
        width,
        min_width: width,
        max_width: width,
        // Locked: no grip (`Layout::grip_zone` is empty, so nothing on the band drags its width).
        end_line: tasks_left,
        end_grip: tasks_left,
        tasks_right: tasks_right.max(tasks_left),
        tray_line: None,
    }
}

/// The "»" of XP's rebar when not every icon fits (TaskBar::Rebar.Chevron): a box 17x25 like the
/// buttons' (`ql-many-chevron-hot`: x 189..205, y 3..27), 4 columns after the last button shown,
/// the task band 2 after it; its glyph 4 in (`ql-many-icons-unlocked-chevron`). Measured on the
/// unlocked bar (no chevron was seen locked; the locked band is the unlocked one without its grip).
pub const CHEVRON_W: i32 = 17;
pub const CHEVRON_GAP: i32 = 4;
pub const CHEVRON_AFTER: i32 = 2;
const CHEVRON_GLYPH_X: i32 = 4;

/// Paints the band: each button shown with its picture, under the pointer Luna's hot button,
/// held down its pressed one (XP's toolbar buttons; the normal state is see-through, so the bar
/// shows), the icon on it; the "»" when icons are left out.
pub fn paint(fb: &mut Framebuffer, band: &Layout, q: &Band, later: impl Fn(usize) -> bool) {
    let button = picture(BUTTON_PIC, 13);
    for (i, r) in band.buttons.iter().enumerate() {
        let state = if q.pressed == Some(i) {
            Some(PRESSED)
        } else if q.hot == Some(i) {
            Some(HOT)
        } else {
            None
        };
        if let Some(state) = state {
            // (over the bar's whole height, as the task buttons: the picture's own see-through rows
            // leave the visible button at rows 3..27; above size 1 upscaled, from its master)
            crate::xp4::paint_part_as(crate::xp4::Master::QuickButton, fb, &button, 6, state, BUTTON_MARGINS, Rect::new(r.x, 0, r.w, fb.height), false);
        }
        if later(i) {
            continue;
        }
        if let Some(Some(icon)) = q.icons.get(i) {
            // Held down, the icon moves one column right, not down (`ql-pressed-showdesktop`).
            let x = r.x + ICON_X + if state == Some(PRESSED) { PRESSED_DX } else { 0 };
            let y = r.y + ICON_Y;
            match as_drawn(icon) {
                Some(cut) => lay_premultiplied(fb, &cut, x, y),
                None => fb.draw_icon(icon, x, y),
            }
        }
    }
    if let Some(r) = band.chevron {
        let state = if q.pressed_control == Some(Control::Chevron) || q.list_open {
            Some(PRESSED)
        } else if q.hot_control == Some(Control::Chevron) {
            Some(HOT)
        } else {
            None
        };
        if let Some(state) = state {
            crate::xp4::paint_part_as(crate::xp4::Master::QuickButton, fb, &button, 6, state, BUTTON_MARGINS, Rect::new(r.x, 0, r.w, fb.height), false);
        }
        // (the glyph has no master: above size 1 it is the exact way's picture)
        let glyph = picture(CHEVRON_PIC, 8);
        // (VAlign Top of the part laid over the bar's height: the glyph's own see-through rows put
        // its "»" at rows 7..11; its states as the button's: 7BB6E8, white under the pointer,
        // 7BB6E8 held)
        let g = Rect::new(r.x + CHEVRON_GLYPH_X, 0, 8, 12);
        crate::xp::paint_part(fb, &glyph, 6, state.unwrap_or(0), (0, 0, 0, 0), g, false);
    }
}

/// How far a held button's icon moves right (it does not move down).
pub const PRESSED_DX: i32 = 1;

/// Internet Explorer and Show Desktop as XP drew them (bevel-art `xp/quick-icons`: XP's
/// premultiplied colours, cut from the XP Reference PC's capture, with the icon files' alpha).
const DRAWN_PIC: art::Pic = art::pic_exactly::<{ 16 * 32 * 4 }>("xp/quick-icons", Look::WinXp);

/// The picture XP drew for `icon` when it is one of the band's own (Internet Explorer's or Show
/// Desktop's 16-pixel picture, pixel for pixel), premultiplied; `None` for any other picture (the
/// person's shortcuts, Windows Explorer), which is laid as it is.
fn as_drawn(icon: &Icon) -> Option<Icon> {
    use crate::quick_launch::{Builtin, xp_picture};
    if (icon.width, icon.height) != (16, 16) {
        return None;
    }
    let k = [Builtin::InternetExplorer, Builtin::ShowDesktop].iter().position(|&b| crate::xp_icons::icon(xp_picture(b), 16).pixels == icon.pixels)?;
    let all = picture(DRAWN_PIC, 16);
    Some(Icon { width: 16, height: 16, pixels: all.pixels[k * 256..(k + 1) * 256].to_vec() })
}

/// Lays a premultiplied picture as XP does: its colour plus `(d * (255 - a) + 127) / 255` of what
/// is under it (`xp_start::over_fill`).
fn lay_premultiplied(fb: &mut Framebuffer, icon: &Icon, x0: i32, y0: i32) {
    for y in 0..icon.height {
        for x in 0..icon.width {
            let p = icon.pixels[(y * icon.width + x) as usize];
            let a = p >> 24;
            let (fx, fy) = (x0 + x, y0 + y);
            if a == 0 || fx < 0 || fy < 0 || fx >= fb.width || fy >= fb.height {
                continue;
            }
            let d = fb.get(fx, fy);
            let c = |s: u32| (((p >> s) & 255) + ((((d >> s) & 255) * (255 - a) + 127) / 255)).min(255);
            fb.set(fx, fy, 0xFF00_0000 | (c(16) << 16) | (c(8) << 8) | c(0));
        }
    }
}

/// The 1x boxes of the icons' pictures (16x16 on each button shown, a held one's a column to the
/// right), for the pictures drawn at the final size.
pub fn icon_boxes(band: &Layout, q: &Band) -> Vec<(usize, Rect)> {
    let dx = |i: usize| if q.pressed == Some(i) { PRESSED_DX } else { 0 };
    band.buttons.iter().enumerate().map(|(i, r)| (i, Rect::new(r.x + ICON_X + dx(i), r.y + ICON_Y, 16, 16))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quick_launch::Part;
    use crate::theme::WINXP;

    const START: Rect = Rect { x: 0, y: 0, w: 98, h: 30 };

    fn band(icons: usize, tasks_right: i32) -> Layout {
        layout(START, tasks_right, &Shape::all(icons), &WINXP.task, 30)
    }

    /// The XP Reference PC (`xp-quick-launch`): two icons at 106 and 129, their icons at 109 and 132,
    /// row 7; the first task button at 158; locked, so nothing on the band is a grip.
    #[test]
    fn the_band_sits_where_the_reference_pc_has_it() {
        let b = band(2, 700);
        assert_eq!(b.buttons, [Rect::new(106, 3, 23, 25), Rect::new(129, 3, 23, 25)]);
        assert_eq!(icon_boxes(&b, &Band::default()).iter().map(|(_, r)| (r.x, r.y)).collect::<Vec<_>>(), [(109, 7), (132, 7)]);
        assert_eq!(b.rect.right(), 158, "the first task button");
        assert_eq!((b.chevron, b.hidden.len()), (None, 0));
        for x in 98..158 {
            for y in 0..30 {
                assert_ne!(b.part_at(x, y), Some(Part::Grip), "locked: no grip at {x},{y}");
            }
        }
        // Hit-testing: the buttons touch; the gap before the first and after the last is no icon.
        assert_eq!((b.part_at(106, 10), b.part_at(128, 10), b.part_at(129, 10)), (Some(Part::Icon(0)), Some(Part::Icon(0)), Some(Part::Icon(1))));
        assert_eq!((b.part_at(105, 10), b.part_at(152, 10), b.part_at(110, 2)), (None, None, None));
        // A held icon's picture moves one column right.
        let held = Band { pressed: Some(1), ..Band::default() };
        assert_eq!(icon_boxes(&b, &held)[1].1.x, 133);
    }

    /// No icons (every built-in one taken off, an empty folder): the task buttons 6 after where the
    /// first button would be. A few: as wide as they are. Too many for the bar: whole buttons ending
    /// at least 4 before the "»" (17 wide), the task band 2 after it, one task button's room kept.
    #[test]
    fn zero_few_and_too_many_icons() {
        let none = band(0, 700);
        assert!(none.buttons.is_empty() && none.chevron.is_none());
        assert_eq!(none.rect.right(), 112);
        for n in 1..=8 {
            let b = band(n, 700);
            assert_eq!(b.buttons.len(), n);
            assert_eq!(b.rect.right(), 106 + n as i32 * 23 + 6);
        }
        // On a bar with 300 columns for the band and the tasks: room for one task button (160 and
        // the arrows) is kept.
        let need = WINXP.task.width + WINXP.task.spacing + WINXP.task.scroll_w;
        for n in [5, 12, 40] {
            let b = band(n, 400);
            let c = b.chevron.expect("a chevron");
            assert_eq!((c.w, c.h, c.y), (17, 25, 3));
            let last = b.buttons.last().map_or(106, |r| r.right());
            assert_eq!(c.x, last + 4);
            assert_eq!(b.rect.right(), c.right() + 2);
            assert!(b.tasks_right - b.rect.right() >= need, "{n} icons: a task button's room");
            assert_eq!(b.hidden, (b.buttons.len()..n).collect::<Vec<_>>());
            assert_eq!(b.part_at(c.x + 3, 10), Some(Part::Control(Control::Chevron)));
            assert!(b.buttons.iter().all(|r| r.right() <= c.x - 4));
        }
        // A bar with no room at all: no button, the "»" alone, never a negative width.
        let b = band(3, 120);
        assert!(b.buttons.is_empty());
        assert_eq!(b.hidden, [0, 1, 2]);
        assert!(b.tasks_right >= b.rect.right());
    }

    /// The bar above size 1 is the 1x layout enlarged: a screen point is found on the band by its
    /// 1x pixel (`Scale::old`), at sizes 1 to 4.
    #[test]
    fn hit_testing_at_sizes_one_to_four() {
        let b = band(3, 700);
        for n in 1..=4 {
            let s = crate::scale::Scale::whole(n);
            for (x, want) in [(106, Some(Part::Icon(0))), (151, Some(Part::Icon(1))), (174, Some(Part::Icon(2))), (175, None), (105, None)] {
                let r = s.rect(Rect::new(x, 10, 1, 1));
                for sx in r.x..r.right() {
                    assert_eq!(b.part_at(s.old(sx), s.old(r.y)), want, "size {n}, 1x column {x}");
                }
            }
        }
    }

    /// The pictures: under the pointer Luna's hot button over rows 3..27 (its own see-through rows
    /// above and below), the normal state draws nothing, a held icon one column right.
    #[test]
    fn hot_and_pressed_buttons_paint_lunas_states() {
        let b = band(2, 700);
        let paint_with = |q: &Band| {
            let mut fb = Framebuffer::new(200, 30, 0xFF10_2030);
            paint(&mut fb, &b, q, |_| true);
            fb
        };
        let plain = paint_with(&Band::default());
        assert!(plain.pixels.iter().all(|&p| p == 0xFF10_2030), "the normal state draws nothing");
        let hot = paint_with(&Band { hot: Some(0), ..Band::default() });
        let changed = |fb: &Framebuffer, y: i32| (0..200).any(|x| fb.get(x, y) != 0xFF10_2030);
        assert!(!changed(&hot, 2) && changed(&hot, 3) && changed(&hot, 27) && !changed(&hot, 28));
        assert!((0..200).filter(|&x| hot.get(x, 15) != 0xFF10_2030).all(|x| (106..129).contains(&x)));
        let held = paint_with(&Band { hot: Some(0), pressed: Some(0), ..Band::default() });
        assert_ne!(held.pixels, hot.pixels);
    }
}