//! Windows 3.1's Run dialog (Program Manager's File > Run...; captures 11 and 30b): a dialog 378 x
//! 161, "Command Line:" over an edit field, the "Run Minimized" check box, and OK (the default),
//! Cancel, Browse... and Help in a column at the right; its letters MS Sans Serif 8 bold (the
//! template's font, drawn bold as 3.1 drew it). What OK starts is the platform's (Bevel95's Run:
//! `winkit::shell::run_typed`); Help is grayed (Program Manager has no Help book in version 1).

use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::text::{Font, Fonts};
use crate::theme::Theme;

use super::controls::{ButtonState, Mark, check_box, push_button};
use super::frame::{self, Frame, Kind};
use super::{BLACK, DEFAULT, WHITE};

/// The parts of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Field,
    RunMinimized,
    Ok,
    Cancel,
    Browse,
    Help,
    SystemBox,
}

/// The window's size (capture 11: 104..481 x 99..259).
pub const SIZE: (i32, i32) = (378, 161);
/// Where the PC showed it, Program Manager at 68,48 (36 right of and 51 below its corner).
pub const REFERENCE_PLACE: (i32, i32) = (104, 99);
pub const FROM_OWNER: (i32, i32) = (36, 51);
const LABEL: (i32, i32) = (10, 44);
const FIELD: Rect = Rect::new(10, 61, 235, 20);
const CHECK: (i32, i32) = (10, 95);
const BUTTONS: [(Part, &str, i32); 4] = [(Part::Ok, "OK", 34), (Part::Cancel, "Cancel", 61), (Part::Browse, "&Browse...", 89), (Part::Help, "&Help", 123)];
const BUTTON_X: i32 = 294;

/// The dialog.
#[derive(Clone, Debug)]
pub struct RunDialog {
    edit: crate::edit::Edit,
    pub minimized: bool,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    caret_on: bool,
    copied: Option<String>,
    field_x: i32,
    advances: Vec<i32>,
}

impl Default for RunDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl RunDialog {
    pub fn new() -> RunDialog {
        RunDialog {
            edit: crate::edit::Edit::default().with_rule(Some(crate::edit::QUICK_SEARCH_LIMIT), crate::edit::Allow::Any),
            minimized: false,
            focus: Part::Field,
            pressed: None,
            active: true,
            caret_on: true,
            copied: None,
            field_x: 0,
            advances: Vec::new(),
        }
    }

    /// What was typed.
    pub fn text(&self) -> &str {
        &self.edit.text
    }

    /// Puts `text` into the field (Browse...'s file), the caret at its end.
    pub fn set_text(&mut self, text: &str) {
        self.edit.set(text);
        self.focus = Part::Field;
    }

    fn font() -> &'static Font {
        crate::text::ms_sans_serif_bold()
    }

    fn button_rect(part: Part) -> Option<Rect> {
        BUTTONS.iter().find(|(p, ..)| *p == part).map(|&(_, _, y)| Rect::new(BUTTON_X, y, 70, 23))
    }

    fn check_rect() -> Rect {
        let w = Self::font().measure_label("Run &Minimized");
        Rect::new(CHECK.0, CHECK.1 - 1, 13 + 6 + w + 2, 15)
    }

    /// The default button: the button that has the keyboard, else OK once something is typed (3.1's
    /// Run showed OK as the default only then: captures 11, empty, and 30b, "clock").
    fn default_button(&self) -> Option<Part> {
        if matches!(self.focus, Part::Ok | Part::Cancel | Part::Browse | Part::Help) {
            Some(self.focus)
        } else {
            (!self.edit.text.trim().is_empty()).then_some(Part::Ok)
        }
    }

    fn system_box() -> Rect {
        frame::layout(Kind::Dialog, Rect::new(0, 0, SIZE.0, SIZE.1), Default::default(), false).system_box
    }
}

impl Form for RunDialog {
    type Part = Part;

    fn title(&self) -> &str {
        "Run"
    }
    fn size(&self) -> (i32, i32) {
        SIZE
    }
    fn layout(&mut self, _fonts: &Fonts) {
        self.field_x = FIELD.x + 3;
        self.advances = Self::font().advances(&self.edit.text);
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, _fonts: &Fonts) {
        let font = Self::font();
        let s = &DEFAULT;
        frame::paint(fb, Rect::new(0, 0, SIZE.0, SIZE.1), &Frame { kind: Kind::Dialog, title: "Run", active: self.active, buttons: Default::default(), menu: false }, s, super::system());
        super::draw_label(fb, font, LABEL.0, LABEL.1, "&Command Line:", s.window_text, true);
        fb.fill(FIELD, WHITE);
        fb.frame(FIELD, BLACK, BLACK);
        let edit = self.edit.clone();
        crate::edit::paint_line(fb, font, &edit, FIELD.x + 3, FIELD.y + 3, FIELD.w - 5, self.focus == Part::Field, self.caret_on, &theme.colors);
        self.edit.scroll.set(edit.scroll.get());
        check_box(fb, CHECK.0, CHECK.1, "Run &Minimized", Mark { checked: self.minimized, pressed: self.pressed == Some(Part::RunMinimized) }, self.focus == Part::RunMinimized, s, font);
        let default = self.default_button();
        for (part, label, _) in BUTTONS {
            let st = ButtonState { default: Some(part) == default, pressed: self.pressed == Some(part), focused: self.focus == part, disabled: !self.enabled(part) };
            if let Some(r) = Self::button_rect(part) {
                push_button(fb, r, label, st, s, font);
            }
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if FIELD.contains(x, y) {
            return Some(Part::Field);
        }
        if Self::check_rect().contains(x, y) {
            return Some(Part::RunMinimized);
        }
        if Self::system_box().contains(x, y) {
            return Some(Part::SystemBox);
        }
        BUTTONS.iter().map(|(p, ..)| *p).find(|&p| Self::button_rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        match part {
            Part::Field => Some(FIELD),
            Part::RunMinimized => Some(Self::check_rect()),
            Part::SystemBox => Some(Self::system_box()),
            p => Self::button_rect(p),
        }
    }
    fn enabled(&self, part: Part) -> bool {
        part != Part::Help
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.focus = part;
    }
    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Field, Part::RunMinimized, Part::Ok, Part::Cancel, Part::Browse]
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {}
    /// Enter: the default button; with nothing typed it does nothing (`Part::Field` is not a button).
    fn enter(&self) -> Part {
        self.default_button().unwrap_or(Part::Field)
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.focus != Part::Field || matches!(key, Key::Tab | Key::Enter | Key::Escape) {
            return None;
        }
        let done = kit::field_key(&mut self.edit, key, mods, &mut self.copied)?;
        self.caret_on = true;
        Some(done.effects)
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Field && self.edit.type_char(ch) {
            self.caret_on = true;
        }
        Vec::new()
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match ch.to_ascii_lowercase() {
            'c' => self.focus = Part::Field,
            'm' => {
                self.focus = Part::RunMinimized;
                self.minimized = !self.minimized;
            }
            'b' => return vec![Effect::Activate(Part::Browse)],
            _ => {}
        }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::RunMinimized => {
                self.minimized = !self.minimized;
                Vec::new()
            }
            Part::Field => Vec::new(),
            p => kit::activate(self, p),
        }
    }
    fn press(&mut self, part: Option<Part>, x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Field) => {
                self.focus = Part::Field;
                let advances = &self.advances;
                let at = self.edit.index_at(&|i, _| advances.get(i).copied().unwrap_or(0), x - self.field_x);
                self.edit.press(at, false);
                Press::Grab(Part::Field, 0)
            }
            Some(Part::SystemBox) => Press::Act(Part::SystemBox),
            Some(p) if self.enabled(p) => {
                self.focus = p;
                Press::Hold(p)
            }
            _ => Press::Nothing,
        }
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        if part == Part::RunMinimized {
            self.minimized = !self.minimized;
            return Vec::new();
        }
        vec![Effect::Activate(part)]
    }
    fn drag(&mut self, part: Part, _grab_y: i32, _value: i32, x: i32, _y: i32) -> bool {
        if part != Part::Field {
            return false;
        }
        let advances = &self.advances;
        let at = self.edit.index_at(&|i, _| advances.get(i).copied().unwrap_or(0), x - self.field_x);
        let was = (self.edit.caret, self.edit.anchor);
        self.edit.drag(at);
        was != (self.edit.caret, self.edit.anchor)
    }
    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        // The system box: Close, as Cancel.
        Self::system_box().contains(x, y).then(|| vec![Effect::Activate(Part::Cancel)])
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn paste(&mut self, text: &str) {
        self.edit.paste(text);
    }
    fn take_copy(&mut self) -> Option<String> {
        self.copied.take()
    }
    fn has_caret(&self) -> bool {
        self.focus == Part::Field
    }
    fn blink(&mut self, on: bool) {
        self.caret_on = on;
    }
    fn pointer(&self, x: i32, y: i32) -> kit::Pointer {
        if FIELD.contains(x, y) { kit::Pointer::Text } else { kit::Pointer::Arrow }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_and_the_buttons() {
        let mut r = RunDialog::new();
        for ch in "clock".chars() {
            r.typed(ch);
        }
        assert_eq!(r.text(), "clock");
        assert_eq!(r.enter(), Part::Ok);
        assert_eq!(r.escape(), Part::Cancel);
        r.access('m');
        assert!(r.minimized);
        assert!(!r.enabled(Part::Help), "no Help book");
        assert_eq!(r.rect(Part::Ok), Some(Rect::new(294, 34, 70, 23)));
    }
}
