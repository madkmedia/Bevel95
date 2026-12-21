//! Positions from the Mouse control panel templates and the 96 dpi
//! captures of the four reference systems. Coordinates include the frame.
use super::*;
use crate::dialog::{OPTION_OFF, OPTION_ON, TitleButtons};
use crate::properties;

impl Page {
    pub(super) fn title(self, set: Set) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Pointers => "Pointers",
            Self::Motion if set == Set::WinXp => "Pointer Options",
            Self::Motion => "Motion",
        }
    }
}

impl MouseWindow {
    pub(super) fn font<'a>(&self, fonts: &Fonts<'a>) -> &'a Font {
        // The letters on both NT sheets match the 9x page at every ink pixel.
        if self.modern() { crate::text::ms_sans_serif() } else { fonts.regular }
    }
    pub(super) fn draw(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let (help, close) = dialog::title_button_rects(SIZE.0);
        let buttons = TitleButtons {
            help: Some((help, self.held == Some(Part::TitleHelp))),
            close: Some((close, self.held == Some(Part::TitleClose))),
        };
        dialog::window_frame(fb, theme, fonts, self.era(), self.title(), &buttons);
        let font = self.font(fonts);
        let c = &theme.colors;
        for &(page, r) in &self.tabs {
            if self.page != page {
                properties::tab(fb, c, r);
                font.draw(fb, r.x + 6, r.y + 3, page.title(self.set), c.text);
            }
        }
        properties::page_frame(fb, c, Rect::new(9, 49, 386, 360));
        // Luna tiles the 10-pixel-wide texture from the active page's origin
        // x=13. The common tab painter starts its fill two columns earlier.
        if c.luna && fb.width >= 391 {
            for row in fb.pixels.chunks_exact_mut(fb.width as usize).skip(51).take(354) {
                row[11..391].rotate_right(2);
            }
        }
        let selected = Part::Tab(self.page);
        if let Some(r) = self.rect(selected) {
            properties::front_tab(fb, c, r.inset(0, 0, 0, -1));
            if !c.luna {
                let start = r.x.max(11);
                fb.hline(start, r.bottom() + 1, r.right() - start, c.face);
            }
            font.draw(fb, r.x + 8, r.y + 3, self.page.title(self.set), c.text);
            if self.focus == selected && self.keys {
                dialog::focus_dots(fb, r.inset(3, 3, 3, 1), (0, 0), c.text);
            }
        }
        let mut page = Painter { fb, theme, font, w: self };
        match self.page {
            Page::Buttons if c.luna => page.xp_buttons(),
            Page::Buttons => page.buttons(),
            Page::Pointers => page.pointers(),
            Page::Motion if c.luna => page.xp_motion(),
            Page::Motion => page.motion(),
        }
        for ((part, r), name) in OPTIONS.into_iter().zip(["OK", "Cancel", "&Apply"]) {
            dialog::push_button(
                fb,
                theme,
                font,
                r,
                name,
                self.enter() == part,
                self.held == Some(part),
                self.focus == part && self.keys,
                self.enabled(part),
                self.keys,
            );
        }
    }

    pub(super) fn draw_list(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font, drop: Shown) {
        let c = &theme.colors;
        let r = Rect::new(0, 0, fb.width, fb.height);
        fb.fill(r, c.window);
        fb.frame(r, c.window_text, c.window_text);
        let (mut bar, _) = self.scroll_bar();
        let mut width = r.w - 2;
        if bar.total > bar.page {
            bar.bar = Rect::new(r.w - 17, 1, 16, r.h - 2);
            bar.paint(fb, c, drop.top, false, false);
            width -= 16;
        }
        for row in 0..bar.page {
            let i = drop.top + row;
            let item = Rect::new(1, 1 + row as i32 * 13, width, 13);
            let selected = drop.selected == Some(i);
            let color = if selected {
                fb.fill(item, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.window_text
            };
            let text = pointers::scheme_label(self.set, i);
            font.draw(fb, item.x + 2, item.y, &font.elide(&text, item.w - 4), color);
            if selected && self.keys {
                crate::datetime::invert_dots(fb, item, (item.x, item.y));
            }
        }
    }
}

struct Painter<'a> {
    fb: &'a mut Framebuffer,
    w: &'a MouseWindow,
    font: &'a Font,
    theme: &'a Theme,
}

impl Painter<'_> {
    fn label(&mut self, x: i32, y: i32, text: &str, enabled: bool) {
        let c = &self.theme.colors;
        if enabled {
            self.font.draw_label(self.fb, (x, y), text, i32::MAX, c.text, self.w.keys);
        } else if c.luna {
            self.font.draw_label(self.fb, (x, y), text, i32::MAX, c.shadow, self.w.keys);
        } else {
            dialog::grayed_label(self.fb, self.font, c, (x, y), text, self.w.keys);
        }
    }
    fn group(&mut self, r: Rect, text: &str) {
        properties::group_box(self.fb, &self.theme.colors, self.font, r.inset(0, 6, 0, 0), text, self.w.keys);
    }
    fn toggle(&mut self, part: Part, label: &str, checked: bool) {
        let r = self.w.rect(part).unwrap();
        let enabled = self.w.enabled(part);
        let held = self.w.held == Some(part);
        let option = matches!(part, Part::Hand(_) | Part::Acceleration(_));
        let y = if self.theme.colors.luna && part == Part::Snap { r.y + 1 } else { r.y + (r.h - 13) / 2 };
        let c = &self.theme.colors;
        if option {
            self.radio(r, checked, held, enabled);
        } else {
            properties::check_box(self.fb, c, r.x, y, checked, held, enabled);
        }
        let x = r.x + if c.luna { 16 } else { 18 };
        let text_y = if matches!(part, Part::Hand(_)) {
            r.y
        } else if part == Part::Snap || part == Part::Trails && !c.luna {
            y - 1
        } else {
            y
        };
        self.label(x, text_y, label, enabled);
        if self.w.focus == part && self.w.keys {
            let f = Rect::new(
                x - 1,
                if matches!(part, Part::Hand(_)) { text_y } else { text_y - 1 },
                self.font.measure_label(label) + 2,
                15,
            );
            if c.luna {
                crate::datetime::invert_dots(self.fb, f, (r.x, r.y));
            } else {
                dialog::focus_dots(self.fb, f, (r.x, r.y), c.text);
            }
        }
    }
    fn radio(&mut self, r: Rect, on: bool, held: bool, enabled: bool) {
        let c = &self.theme.colors;
        dialog::art(self.fb, if on { OPTION_ON } else { OPTION_OFF }, r.x + 1, r.y + (r.h - 13) / 2, |b| match b {
            b'g' => Some(c.shadow),
            b'#' => Some(c.dark_shadow),
            b'W' => Some(if held || !enabled { c.face } else { c.highlight }),
            b'l' => Some(c.light),
            _ => None,
        });
        if on {
            let dot = if enabled { c.text } else { c.shadow };
            let y = r.y + (r.h - 13) / 2;
            self.fb.fill(Rect::new(r.x + 6, y + 4, 2, 4), dot);
            self.fb.fill(Rect::new(r.x + 5, y + 5, 4, 2), dot);
        }
    }

    fn buttons(&mut self) {
        let nt = self.w.set == Set::Win2000;
        let left = self.w.edited.swapped.unwrap_or(false);
        self.group(
            Rect::new(24, 62, 356, if nt { 145 } else { 172 }),
            if nt { "Button configuration" } else { "&Button configuration" },
        );
        self.toggle(Part::Hand(false), " &Right-handed", !left);
        self.toggle(Part::Hand(true), " &Left-handed", left);
        let y = if nt { 111 } else { 118 };
        self.label(33, y, "Left Button:", true);
        self.label(268, y, "Right Button:", true);
        for (x, primary) in [(39, !left), (274, left)] {
            let pair = if primary {
                [" -  Normal Select", " -  Normal Drag"]
            } else {
                [" -  Context Menu", " -  Special Drag"]
            };
            self.label(x, y + 16, pair[0], true);
            self.label(x, y + 29, pair[1], true);
        }
        pictures::mouse(self.fb, self.theme, 160, if nt { 113 } else { 128 }, left);
        if nt {
            self.group(Rect::new(24, 214, 356, 62), "Files and Folders");
            pictures::folder(self.fb, self.theme, 39, 233);
            for (y, label, on) in [
                (231, "&Single-click to open an item (point to select)", false),
                (253, "&Double-click to open an item (single-click to select)", true),
            ] {
                self.radio(Rect::new(84, y, 285, 16), on, false, false);
                self.label(102, y + 1, label, false);
            }
            self.group(Rect::new(24, 285, 356, 109), "Double-click s&peed");
            self.label(39, 332, "Slow", true);
            self.label(229, 332, "Fast", true);
            self.label(282 - self.font.measure("Test area:"), 301, "Test area:", true);
        } else {
            self.group(Rect::new(24, 241, 356, 145), "&Double-click speed");
            self.label(33, 285, "Slow", true);
            self.label(223, 285, "Fast", true);
            self.label(268, 267, "Test area:", true);
        }
        self.slider(Part::DoubleClick);
        let r = self.w.rect(Part::Test).unwrap();
        let c = &self.theme.colors;
        self.fb.frame(r, c.shadow, c.highlight);
        self.fb.frame(r.inset(1, 1, 1, 1), c.dark_shadow, c.light);
        pictures::test(self.fb, self.theme, r.x + 16, r.y + 10, self.w.box_open);
    }

    fn motion(&mut self) {
        if self.w.set == Set::Win2000 {
            self.group(Rect::new(21, 59, 356, 89), "&Speed");
            pictures::speed(self.fb, self.theme, 33, 80);
            self.label(72, 84, "Adjust how fast your pointer moves", true);
            self.label(133 - self.font.measure("Slow"), 124, "Slow", true);
            self.label(268, 124, "Fast", true);
            self.group(Rect::new(21, 157, 356, 89), "Acceleration");
            pictures::speed(self.fb, self.theme, 33, 181);
            self.label(72, 181, "Adjust how much your pointer accelerates as", true);
            self.label(72, 194, "you move it faster", true);
            for (i, label) in ["&None", "&Low", "&Medium", "&High"].into_iter().enumerate() {
                self.toggle(Part::Acceleration(i), label, self.w.acceleration() == i);
            }
            self.group(Rect::new(21, 254, 356, 80), "Snap to &default");
            pictures::snap(self.fb, self.theme, 42, 282);
            self.toggle(
                Part::Snap,
                "Move pointer to the default button in dialog boxes",
                self.w.edited.snap == Some(true),
            );
        } else {
            self.group(Rect::new(24, 62, 356, 80), "Pointer &speed");
            pictures::speed(self.fb, self.theme, 45, 90);
            self.label(97, 93, "Slow", true);
            self.label(328, 93, "Fast", true);
            self.group(Rect::new(24, 149, 356, 102), "Pointer &trail");
            pictures::trails(self.fb, self.theme, 45, 176);
            let on = self.w.enabled(Part::Length);
            self.toggle(Part::Trails, " Sh&ow pointer trails", on);
            self.label(97, 205, "Short", on);
            self.label(328, 205, "Long", on);
            if !on {
                self.fb.hline(328, 218, 30, self.theme.colors.face);
            }
            self.slider(Part::Length);
        }
        self.slider(Part::Speed);
    }

    fn slider(&mut self, part: Part) {
        let c = &self.theme.colors;
        let r = self.w.rect(part).unwrap();
        let track = Rect::new(r.x + 8, r.y + 9, r.w - 16, 4);
        if self.w.focus == part && self.w.keys {
            crate::datetime::invert_dots(self.fb, r, (r.x, r.y));
        }
        if c.luna {
            let steps = self.w.slider(part).unwrap().0.len() as i32 - 1;
            pictures::xp_track(self.fb, track.x, track.y + 1, track.w);
            for n in 0..=steps {
                self.fb.vline(
                    r.x + 13 + (n * (r.w - 27) + steps / 2) / steps,
                    r.y + 25,
                    1,
                    crate::luna_controls::DISABLED_TEXT,
                );
            }
            pictures::xp_thumb(
                self.fb,
                self.w.point(part, r) - 5,
                r.y + 2,
                !self.w.enabled(part),
                self.w.focus == part || crate::luna_controls::is_hot(r),
            );
            return;
        }
        self.fb.frame(track, c.shadow, c.highlight);
        self.fb.frame(track.inset(1, 1, 1, 1), c.dark_shadow, c.light);
        let steps = if part == Part::DoubleClick { 1 } else { self.w.slider(part).unwrap().0.len() as i32 - 1 };
        for n in 0..=steps {
            self.fb.vline(r.x + 13 + (n * (r.w - 27) + steps / 2) / steps, r.y + 24, 2, c.text);
        }
        let x = self.w.point(part, r) - 5;
        let enabled = self.w.enabled(part);
        for row in 0..21 {
            let y = r.y + 2 + row;
            let inset = (row - 15).max(0);
            for i in inset..11 - inset {
                let pixel = if i == 10 - inset {
                    c.dark_shadow
                } else if row == 0 || i == inset {
                    c.highlight
                } else if i == 9 - inset {
                    c.shadow
                } else if i == 1 + inset || row == 1 {
                    c.light
                } else if !enabled && (x + i + y) % 2 == 0 {
                    c.highlight
                } else {
                    c.face
                };
                self.fb.set(x + i, y, pixel);
            }
        }
    }

    fn preview_frame(&mut self, r: Rect) {
        let c = &self.theme.colors;
        if c.luna {
            // The preview child repaints the page pattern from inside its one-pixel frame.
            for y in (r.y + 1..r.bottom() - 1).rev() {
                for x in (r.x + 1..r.right() - 1).rev() {
                    self.fb.set(x, y, self.fb.get(x - 1, y - 1));
                }
            }
        }
        self.fb.frame(r, c.shadow, c.highlight);
    }
    fn xp_buttons(&mut self) {
        self.group(Rect::new(24, 62, 357, 115), "Button configuration");
        let left = self.w.edited.swapped.unwrap_or(false);
        self.toggle(Part::Swap, "&Switch primary and secondary buttons", left);
        self.fb.fill(Rect::new(273, 72, 98, 101), self.theme.colors.face);
        pictures::mouse(self.fb, self.theme, 280, 82, left);
        self.label(33, 105, "Select this check box to make the button on the", true);
        self.label(33, 118, "right the one you use for primary functions such", true);
        self.label(33, 131, "as selecting and dragging.", true);
        self.group(Rect::new(24, 179, 357, 107), "Double-click speed");
        self.label(33, 196, "Double-click the folder to test your setting. If the", true);
        self.label(33, 209, "folder does not open or close, try using a slower", true);
        self.label(33, 222, "setting.", true);
        self.label(33, 244, "Spee&d:", true);
        self.label(81, 244, "Slow", true);
        self.label(225, 244, "Fast", true);
        self.slider(Part::DoubleClick);
        let c = &self.theme.colors;
        self.preview_frame(self.w.rect(Part::Test).unwrap());
        pictures::test(self.fb, self.theme, 323, 228, self.w.box_open);
        self.group(Rect::new(24, 288, 357, 106), "ClickLock");
        properties::check_box(self.fb, c, 33, 309, false, false, false);
        self.label(49, 309, "&Turn on ClickLock", false);
        dialog::push_button(
            self.fb,
            self.theme,
            self.font,
            Rect::new(274, 305, 95, 23),
            "S&ettings...",
            false,
            false,
            false,
            false,
            self.w.keys,
        );
        self.label(33, 332, "Enables you to highlight or drag without holding down the mouse", false);
        self.label(33, 345, "button. To set, briefly press the mouse button. To release, click the", false);
        self.label(33, 358, "mouse button again.", false);
    }
    fn xp_motion(&mut self) {
        self.group(Rect::new(24, 61, 357, 99), "Motion");
        pictures::speed(self.fb, self.theme, 33, 79);
        self.label(76, 82, "Sele&ct a pointer speed:", true);
        self.label(102 - self.font.measure("Slow"), 110, "Slow", true);
        self.label(228, 110, "Fast", true);
        self.slider(Part::Speed);
        self.toggle(
            Part::Precision,
            "&Enhance pointer precision",
            self.w.edited.acceleration.is_some_and(|a| a[2] != 0),
        );
        self.group(Rect::new(24, 166, 357, 62), "Snap To");
        pictures::snap(self.fb, self.theme, 33, 186);
        self.toggle(
            Part::Snap,
            "A&utomatically move pointer to the default button in a",
            self.w.edited.snap == Some(true),
        );
        self.label(92, 199, "dialog box", self.w.enabled(Part::Snap));
        self.group(Rect::new(24, 235, 357, 159), "Visibility");
        pictures::trails(self.fb, self.theme, 33, 254);
        pictures::hide(self.fb, self.theme, 33, 311);
        pictures::locate(self.fb, self.theme, 36, 352);
        let on = self.w.enabled(Part::Length);
        self.toggle(Part::Trails, "&Display pointer trails", on);
        self.label(76, 283, "Short", on);
        self.label(228, 283, "Long", on);
        self.slider(Part::Length);
        for (y, label) in
            [(320, "&Hide pointer while typing"), (361, "&Show location of pointer when I press the CTRL key")]
        {
            properties::check_box(self.fb, &self.theme.colors, 76, y, false, false, false);
            self.label(92, y, label, false);
        }
    }
    fn pointers(&mut self) {
        let c = &self.theme.colors;
        self.group(Rect::new(24, 62, 267, 86), "&Scheme");
        let field = self.w.scheme_field();
        let name = pointers::scheme_label(self.w.set, self.w.scheme);
        let focused = self.w.focus == Part::Scheme && self.w.drop.is_none();
        if self.w.pointers_enabled {
            crate::display::settings::paint_field(
                self.fb,
                self.theme,
                self.font,
                field,
                &self.font.elide(&name, field.w - 24),
                focused,
                false,
                self.w.keys,
            );
        } else {
            let inside = dialog::well(self.fb, field, c);
            self.fb.fill(inside, c.face);
            self.label(field.x + 4, field.y + 4, &self.font.elide(&name, field.w - 24), false);
            dialog::drop_down(self.fb, Rect::new(inside.right() - 16, inside.y, 16, inside.h), c, false);
        }
        for (x, y, text) in
            [(124, 114, "Sa&ve As..."), (205, 114, "&Delete"), (223, 370, "Use De&fault"), (304, 370, "&Browse...")]
        {
            dialog::push_button(
                self.fb,
                self.theme,
                self.font,
                Rect::new(x, y, 75, 23),
                text,
                false,
                false,
                false,
                false,
                self.w.keys,
            );
        }
        if self.w.modern() {
            self.label(24, 158, "&Customize:", true);
            self.toggle(Part::Shadow, "&Enable pointer shadow", self.w.edited.shadow == Some(true));
        }
        self.preview_frame(Rect::new(300, 69, 80, 78));
        let pic = |fb: &mut Framebuffer, r, i: usize| {
            pointers::paint_preview(fb, r, self.w.set, self.w.scheme, self.w.roles()[i].1)
        };
        pic(self.fb, Rect::new(324, 92, 32, 32), self.w.role);
        let r = self.w.role_list();
        let rows = dialog::well(self.fb, r, c);
        let bar = self.w.role_bar();
        bar.paint_from(self.fb, c, self.w.top, false, false, (rows.x, rows.y));
        for (i, &(label, _)) in self.w.roles().iter().enumerate().skip(self.w.top).take(bar.page + 1) {
            let y = rows.y + 34 * (i - self.w.top) as i32;
            if y >= rows.bottom() {
                break;
            }
            let row = Rect::new(rows.x, y, rows.w - 16, 34);
            if row.bottom() > rows.bottom() {
                // Windows 2000's list shows the top of the next pointer.
                let mut temp = Framebuffer::new(32, 32, c.window);
                pic(&mut temp, Rect::new(0, 0, 32, 32), i);
                for j in 0..rows.bottom() - y - 1 {
                    for k in 0..32 {
                        self.fb.set(row.right() - 37 - i32::from(c.luna) + k, y + 1 + j, temp.get(k, j));
                    }
                }
                break;
            }
            let ink = if self.w.role == i {
                self.fb.fill(row, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.window_text
            };
            self.font.draw(self.fb, row.x + 5, y + 10, label, ink);
            pic(self.fb, Rect::new(row.right() - 37 - i32::from(c.luna), y + 1, 32, 32), i);
            if i == self.w.role && self.w.focus == Part::Roles && self.w.keys {
                crate::datetime::invert_dots(self.fb, row, self.w.screen);
            }
        }
    }
}
