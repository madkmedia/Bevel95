//! 2000's and XP's Edit > Go To...: the "Goto line" window, each from its NOTEPAD.EXE's dialog 14
//! (dialog units of MS Shell Dlg 8: x * 3 / 2, y * 13 / 8; the client at (3, 22)). 2000's: the number
//! box alone, OK and Cancel beside it (138 x 47; `win2000-truecolor-notepad-dlg-goto`); XP's: "Line
//! Number:" before the box, OK and Cancel under it (180 x 57). The box opens with the caret's line,
//! selected; only digits can be typed (ES_NUMBER).

use crate::edit::Edit;
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, ButtonLook, Frame, TitleButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Field,
    Ok,
    Cancel,
    Help,
    Close,
}

type Du = (i32, i32, i32, i32);

/// Each template: (size, label (XP's only), field, OK, Cancel).
const T_2000: ((i32, i32), Option<Du>, Du, Du, Du) = ((138, 47), None, (7, 7, 57, 16), (81, 7, 50, 14), (81, 24, 50, 14));
const T_XP: ((i32, i32), Option<Du>, Du, Du, Du) = ((180, 57), Some((7, 9, 50, 10)), (55, 7, 57, 12), (7, 34, 50, 14), (78, 34, 50, 14));

fn px(t: Du) -> Rect {
    let (x, y, w, h) = t;
    let (x0, y0) = ((x * 3 + 1) / 2, (y * 13 + 4) / 8);
    let (x1, y1) = (((x + w) * 3 + 1) / 2, ((y + h) * 13 + 4) / 8);
    Rect::new(window::FRAME + x0, window::CLIENT_Y + y0, x1 - x0, y1 - y0)
}

pub struct GoToDialog {
    pub era: Era,
    xp: bool,
    pub field: Edit,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    caret_on: bool,
    copy: Option<String>,
}

impl GoToDialog {
    /// Opened with `line` (the caret's, from 1) selected; `xp`: XP's template.
    pub fn new(era: Era, xp: bool, line: usize) -> GoToDialog {
        let mut field = Edit::new(&line.to_string()).with_rule(Some(9), crate::edit::Allow::Any);
        field.select_all();
        GoToDialog { era, xp, field, focus: Part::Field, pressed: None, active: true, keys: era.always_shows_keys(), caret_on: true, copy: None }
    }

    fn template(&self) -> ((i32, i32), Option<Du>, Du, Du, Du) {
        if self.xp { T_XP } else { T_2000 }
    }

    /// The line asked for (None: no number).
    pub fn line(&self) -> Option<usize> {
        self.field.text.trim().parse().ok()
    }
}

impl Form for GoToDialog {
    type Part = Part;

    fn title(&self) -> &str {
        "Goto line"
    }

    fn size(&self) -> (i32, i32) {
        let (w, h) = self.template().0;
        let r = px((0, 0, w, h));
        (r.w + 2 * window::FRAME, r.h + window::CLIENT_Y + window::FRAME)
    }

    fn layout(&mut self, _: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let col = &theme.colors;
        let w = self.size().0;
        let buttons = [
            ButtonLook { button: TitleButton::Help, rect: window::title_button_rect(w, TitleButton::Help), pressed: self.pressed == Some(Part::Help), enabled: true },
            ButtonLook { button: TitleButton::Close, rect: window::title_button_rect(w, TitleButton::Close), pressed: self.pressed == Some(Part::Close), enabled: true },
        ];
        window::paint_frame(fb, theme, fonts, &Frame { era: self.era, title: "Goto line", active: self.active, icon: None, buttons: &buttons });
        let font = fonts.regular;
        let (_, label, field, ok, cancel) = self.template();
        if let Some(l) = label {
            let l = px(l);
            font.draw_label(fb, (l.x, l.y - 1), "&Line Number:", i32::MAX, col.text, self.keys);
        }
        let f = px(field);
        crate::dialog::well(fb, f, col);
        let focused = self.focus == Part::Field && self.active;
        crate::edit::paint_line(fb, font, &self.field, f.x + 3, f.y + 3, f.w - 5, focused, self.caret_on, col);
        let default = if self.focus == Part::Cancel { Part::Cancel } else { Part::Ok };
        crate::dialog::push_button(fb, theme, font, px(ok), "OK", default == Part::Ok, self.pressed == Some(Part::Ok), self.focus == Part::Ok && self.active, true, self.keys);
        crate::dialog::push_button(fb, theme, font, px(cancel), "Cancel", default == Part::Cancel, self.pressed == Some(Part::Cancel), self.focus == Part::Cancel && self.active, true, self.keys);
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let w = self.size().0;
        let (_, _, field, ok, cancel) = self.template();
        Some(match part {
            Part::Field => px(field),
            Part::Ok => px(ok),
            Part::Cancel => px(cancel),
            Part::Help => window::title_button_rect(w, TitleButton::Help),
            Part::Close => window::title_button_rect(w, TitleButton::Close),
        })
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Field, Part::Ok, Part::Cancel, Part::Help, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|q| q.contains(x, y)))
    }

    fn enabled(&self, _: Part) -> bool {
        true
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        if matches!(part, Part::Help | Part::Close) {
            return;
        }
        if part == Part::Field && self.focus != Part::Field {
            self.field.select_all();
        }
        self.focus = part;
    }

    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Field, Part::Ok, Part::Cancel]
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn show_keys(&mut self) {
        self.keys = true;
    }

    fn enter(&self) -> Part {
        if self.focus == Part::Cancel { Part::Cancel } else { Part::Ok }
    }

    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.focus != Part::Field {
            return None;
        }
        Some(kit::field_key::<Part>(&mut self.field, key, mods, &mut self.copy)?.effects)
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        // ES_NUMBER: digits only.
        if self.focus == Part::Field {
            if ch.is_ascii_digit() {
                self.field.type_char(ch);
            }
            return Vec::new();
        }
        self.access(ch)
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.xp && ch.eq_ignore_ascii_case(&'l') {
            self.set_focus(Part::Field);
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::Ok | Part::Cancel => kit::activate(self, self.focus),
            _ => Vec::new(),
        }
    }

    fn press(&mut self, part: Option<Part>, x: i32, _: i32) -> Press<Part> {
        let Some(part) = part else { return Press::Nothing };
        if part == Part::Field {
            let font = crate::text::ms_sans_serif();
            let f = self.rect(Part::Field).unwrap_or_default();
            let at = self.field.index_at_in(font, x - f.x - 3);
            self.field.press(at, false);
            self.focus = Part::Field;
            return Press::Done;
        }
        self.set_focus(part);
        Press::Hold(part)
    }

    fn paste(&mut self, text: &str) {
        if self.focus == Part::Field {
            let digits: String = text.chars().filter(char::is_ascii_digit).collect();
            self.field.paste(&digits);
        }
    }

    fn take_copy(&mut self) -> Option<String> {
        self.copy.take()
    }

    fn has_caret(&self) -> bool {
        self.focus == Part::Field && self.active
    }

    fn blink(&mut self, on: bool) {
        self.caret_on = on;
    }

    fn pointer(&self, x: i32, y: i32) -> kit::Pointer {
        if self.rect(Part::Field).is_some_and(|f| f.contains(x, y)) { kit::Pointer::Text } else { kit::Pointer::Arrow }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each template's window, the caret's line selected, digits only.
    #[test]
    fn goto_line_takes_digits_only() {
        let mut d = GoToDialog::new(Era::Win2000, false, 3);
        assert_eq!(d.size(), (213, 101));
        assert_eq!(d.line(), Some(3));
        d.typed('x');
        d.typed('1');
        d.typed('2');
        assert_eq!(d.line(), Some(12));
        let x = GoToDialog::new(Era::Win2000, true, 1);
        assert_eq!(x.size().0, 276);
    }
}
