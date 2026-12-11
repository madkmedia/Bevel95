//! Notepad's Find window: Windows 98's common Find dialog (COMMDLG's template 1540: dialog units of
//! MS Sans Serif 8, x * 3 / 2 and y * 13 / 8 pixels, the client at (3, 22)) as Notepad opened it:
//! "Match whole word only" and Help hidden. It stays open; Find Next is grey while "Find what" is
//! empty (`dlg-find-2`). The search itself is the window's (`NotepadWindow::find_next`).

use crate::edit::Edit;
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, ButtonLook, Frame, TitleButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Field,
    MatchCase,
    Up,
    Down,
    FindNext,
    Cancel,
    Help,
    Close,
    /// The Replace window's (2000's and XP's Edit > Replace...): "Replace with", Replace, Replace All.
    With,
    Replace,
    ReplaceAll,
}

/// What to look for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub what: String,
    pub match_case: bool,
    pub down: bool,
}

fn px(x: i32, y: i32, w: i32, h: i32) -> Rect {
    let (x0, y0) = ((x * 3 + 1) / 2, (y * 13 + 4) / 8);
    let (x1, y1) = (((x + w) * 3 + 1) / 2, ((y + h) * 13 + 4) / 8);
    Rect::new(window::FRAME + x0, window::CLIENT_Y + y0, x1 - x0, y1 - y0)
}

const FIND_WHAT: (i32, i32, i32, i32) = (4, 8, 42, 8);
const FIELD: (i32, i32, i32, i32) = (47, 7, 128, 12);
const MATCH_CASE: (i32, i32, i32, i32) = (4, 42, 64, 12);
const GROUP: (i32, i32, i32, i32) = (107, 26, 68, 28);
const UP: (i32, i32, i32, i32) = (111, 38, 25, 12);
const DOWN: (i32, i32, i32, i32) = (138, 38, 35, 12);
const FIND_NEXT: (i32, i32, i32, i32) = (182, 5, 50, 14);
const CANCEL: (i32, i32, i32, i32) = (182, 23, 50, 14);

/// The Replace window: COMMDLG's template 1541 (230 x 94), "Match whole word only" and Help hidden as
/// Notepad had them (2000's `dlg-replace`: the window 350 x 177, Find Next at client x 261).
const R_SIZE: (i32, i32) = (230, 94);
const R_FIND_WHAT: (i32, i32, i32, i32) = (4, 9, 48, 8);
const R_FIELD: (i32, i32, i32, i32) = (54, 7, 114, 12);
const R_WITH_LABEL: (i32, i32, i32, i32) = (4, 26, 48, 8);
const R_WITH: (i32, i32, i32, i32) = (54, 24, 114, 12);
const R_MATCH_CASE: (i32, i32, i32, i32) = (5, 62, 59, 12);
const R_FIND_NEXT: (i32, i32, i32, i32) = (174, 4, 50, 14);
const R_REPLACE: (i32, i32, i32, i32) = (174, 21, 50, 14);
const R_REPLACE_ALL: (i32, i32, i32, i32) = (174, 38, 50, 14);
const R_CANCEL: (i32, i32, i32, i32) = (174, 55, 50, 14);

fn r(t: (i32, i32, i32, i32)) -> Rect {
    px(t.0, t.1, t.2, t.3)
}

pub struct FindDialog {
    pub era: Era,
    /// The Replace window rather than Find.
    pub replace: bool,
    /// Its "Replace with" (the Replace window's).
    pub with: Edit,
    pub field: Edit,
    pub match_case: bool,
    pub down: bool,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    caret_on: bool,
    copy: Option<String>,
}

impl FindDialog {
    /// Opened with the last search (98 kept it), its text selected.
    pub fn new(era: Era, last: &Search) -> FindDialog {
        let mut field = Edit::new(&last.what).with_rule(Some(crate::edit::HELP_QUERY_LIMIT), crate::edit::Allow::Any);
        field.select_all();
        FindDialog {
            era,
            replace: false,
            with: Edit::new("").with_rule(Some(crate::edit::HELP_QUERY_LIMIT), crate::edit::Allow::Any),
            field,
            match_case: last.match_case,
            down: last.down || last.what.is_empty(),
            focus: Part::Field,
            pressed: None,
            active: true,
            keys: era.always_shows_keys(),
            caret_on: true,
            copy: None,
        }
    }

    /// The Replace window (2000's and XP's), opened with the last search and the last replacement.
    pub fn new_replace(era: Era, last: &Search, with: &str) -> FindDialog {
        let mut d = FindDialog::new(era, last);
        d.replace = true;
        d.down = true;
        d.with = Edit::new(with).with_rule(Some(crate::edit::HELP_QUERY_LIMIT), crate::edit::Allow::Any);
        d
    }

    pub fn search(&self) -> Search {
        Search { what: self.field.text.clone(), match_case: self.match_case, down: self.down }
    }

    /// The replacement typed (the Replace window).
    pub fn replacement(&self) -> String {
        self.with.text.clone()
    }

    /// Where `part` stands (each window's own template).
    fn place(&self, part: Part) -> Option<Rect> {
        Some(r(match (self.replace, part) {
            (false, Part::Field) => FIELD,
            (false, Part::MatchCase) => MATCH_CASE,
            (false, Part::Up) => UP,
            (false, Part::Down) => DOWN,
            (false, Part::FindNext) => FIND_NEXT,
            (false, Part::Cancel) => CANCEL,
            (true, Part::Field) => R_FIELD,
            (true, Part::With) => R_WITH,
            (true, Part::MatchCase) => R_MATCH_CASE,
            (true, Part::FindNext) => R_FIND_NEXT,
            (true, Part::Replace) => R_REPLACE,
            (true, Part::ReplaceAll) => R_REPLACE_ALL,
            (true, Part::Cancel) => R_CANCEL,
            _ => return None,
        }))
    }

    /// The edit box with the keyboard, if one has it.
    fn edit_mut(&mut self) -> Option<&mut Edit> {
        match self.focus {
            Part::Field => Some(&mut self.field),
            Part::With => Some(&mut self.with),
            _ => None,
        }
    }

    fn edit_box(fb: &mut Framebuffer, theme: &Theme, font: &crate::text::Font, f: Rect, e: &Edit, focused: bool, caret_on: bool) {
        let col = &theme.colors;
        crate::dialog::well(fb, f, col);
        crate::edit::paint_line(fb, font, e, f.x + 3, f.y + 3, f.w - 5, focused, caret_on, col);
    }

    /// The Replace window's inside.
    fn paint_replace(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let col = &theme.colors;
        let font = fonts.regular;
        for (t, label) in [(R_FIND_WHAT, "Fi&nd what:"), (R_WITH_LABEL, "Re&place with:")] {
            let l = r(t);
            font.draw_label(fb, (l.x, l.y - 2), label, i32::MAX, col.text, self.keys);
        }
        Self::edit_box(fb, theme, font, r(R_FIELD), &self.field, self.focus == Part::Field && self.active, self.caret_on);
        Self::edit_box(fb, theme, font, r(R_WITH), &self.with, self.focus == Part::With && self.active, self.caret_on);
        self.match_case_box(fb, theme, fonts, r(R_MATCH_CASE));
        let can = !self.field.is_empty();
        let default = if self.focus == Part::Cancel { Part::Cancel } else { Part::FindNext };
        for (part, t, label) in [(Part::FindNext, R_FIND_NEXT, "&Find Next"), (Part::Replace, R_REPLACE, "&Replace"), (Part::ReplaceAll, R_REPLACE_ALL, "Replace &All")] {
            let is_default = part == default && can;
            crate::dialog::push_button(fb, theme, font, r(t), label, is_default, self.pressed == Some(part), self.focus == part && self.active, can, self.keys);
        }
        crate::dialog::push_button(fb, theme, font, r(R_CANCEL), "Cancel", default == Part::Cancel, self.pressed == Some(Part::Cancel), self.focus == Part::Cancel && self.active, true, self.keys);
    }

    fn match_case_box(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, m: Rect) {
        let col = &theme.colors;
        let font = fonts.regular;
        crate::properties::check_box(fb, col, m.x, m.y + (m.h - 13) / 2, self.match_case, false, true);
        let ty = m.y + (m.h - font.height) / 2;
        let tx = crate::dialog::luna_label_x(col, m.x, false, m.x + 16);
        font.draw_label(fb, (tx, ty), "Match &case", i32::MAX, col.text, self.keys);
        if self.focus == Part::MatchCase && self.active {
            dotted(fb, Rect::new(tx - 2, ty - 1, font.measure_label("Match &case") + 4, font.height + 2), col.text);
        }
    }

    #[allow(clippy::too_many_arguments)] // a painter's inputs: a struct would only rename them
    fn radio(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, part: Part, at: Rect, label: &str, on: bool) {
        let col = &theme.colors;
        let (x, y) = (at.x, at.y + (at.h - 12) / 2);
        let rows: &[&str] = if crate::dialog::luna_option(fb, col, x, y, on, false, true) {
            &[]
        } else if on {
            crate::dialog::OPTION_ON
        } else {
            crate::dialog::OPTION_OFF
        };
        crate::dialog::art(fb, rows, x, y, |b| match b {
            b'g' => Some(col.shadow),
            b'#' => Some(col.dark_shadow),
            b'W' => Some(if self.pressed != Some(part) { col.highlight } else { col.face }),
            b'l' => Some(col.light),
            _ => None,
        });
        if on {
            fb.fill(Rect::new(x + 4, y + 5, 4, 2), col.text);
            fb.fill(Rect::new(x + 5, y + 4, 2, 4), col.text);
        }
        let font = fonts.regular;
        let ty = at.y + (at.h - font.height) / 2;
        let tx = crate::dialog::luna_label_x(col, at.x, true, at.x + 17);
        font.draw_label(fb, (tx, ty), label, i32::MAX, col.text, self.keys);
        if self.focus == part && self.active {
            dotted(fb, Rect::new(tx - 2, ty - 1, font.measure_label(label) + 4, font.height + 2), col.text);
        }
    }
}

fn dotted(fb: &mut Framebuffer, r: Rect, color: u32) {
    for x in r.x..r.right() {
        for y in [r.y, r.bottom() - 1] {
            if (x + y) % 2 == 0 {
                fb.set(x, y, color);
            }
        }
    }
    for y in r.y..r.bottom() {
        for x in [r.x, r.right() - 1] {
            if (x + y) % 2 == 0 {
                fb.set(x, y, color);
            }
        }
    }
}

impl Form for FindDialog {
    type Part = Part;

    fn title(&self) -> &str {
        if self.replace { "Replace" } else { "Find" }
    }

    fn size(&self) -> (i32, i32) {
        let r = if self.replace { px(0, 0, R_SIZE.0, R_SIZE.1) } else { px(0, 0, 236, 62) };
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
        window::paint_frame(fb, theme, fonts, &Frame { era: self.era, title: self.title(), active: self.active, icon: None, buttons: &buttons });
        if self.replace {
            self.paint_replace(fb, theme, fonts);
            return;
        }
        let font = fonts.regular;
        let l = r(FIND_WHAT);
        font.draw_label(fb, (l.x, l.y - 2), "Fi&nd what:", i32::MAX, col.text, self.keys);
        Self::edit_box(fb, theme, font, r(FIELD), &self.field, self.focus == Part::Field && self.active, self.caret_on);
        self.match_case_box(fb, theme, fonts, r(MATCH_CASE));
        crate::properties::group_box(fb, col, font, r(GROUP), "Direction", self.keys);
        self.radio(fb, theme, fonts, Part::Up, r(UP), "&Up", !self.down);
        self.radio(fb, theme, fonts, Part::Down, r(DOWN), "&Down", self.down);
        let can = !self.field.is_empty();
        let default = if self.focus == Part::Cancel { Part::Cancel } else { Part::FindNext };
        crate::dialog::push_button(fb, theme, font, r(FIND_NEXT), "&Find Next", default == Part::FindNext && can, self.pressed == Some(Part::FindNext), self.focus == Part::FindNext && self.active, can, self.keys);
        crate::dialog::push_button(fb, theme, font, r(CANCEL), "Cancel", default == Part::Cancel, self.pressed == Some(Part::Cancel), self.focus == Part::Cancel && self.active, true, self.keys);
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let w = self.size().0;
        match part {
            Part::Help => Some(window::title_button_rect(w, TitleButton::Help)),
            Part::Close => Some(window::title_button_rect(w, TitleButton::Close)),
            _ => self.place(part),
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Field, Part::With, Part::MatchCase, Part::Up, Part::Down, Part::FindNext, Part::Replace, Part::ReplaceAll, Part::Cancel, Part::Help, Part::Close]
            .into_iter()
            .find(|&p| self.rect(p).is_some_and(|q| q.contains(x, y)))
    }

    fn enabled(&self, part: Part) -> bool {
        !matches!(part, Part::FindNext | Part::Replace | Part::ReplaceAll) || !self.field.is_empty()
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        if matches!(part, Part::Help | Part::Close) || !self.enabled(part) {
            return;
        }
        if self.focus != part
            && let Some(e) = match part {
                Part::Field => Some(&mut self.field),
                Part::With => Some(&mut self.with),
                _ => None,
            }
        {
            e.select_all();
        }
        self.focus = part;
    }

    fn tab_stops(&self) -> Vec<Part> {
        let mut v = if self.replace { vec![Part::Field, Part::With, Part::MatchCase] } else { vec![Part::Field, Part::MatchCase, if self.down { Part::Down } else { Part::Up }] };
        let buttons: &[Part] = if self.replace { &[Part::FindNext, Part::Replace, Part::ReplaceAll] } else { &[Part::FindNext] };
        v.extend(buttons.iter().copied().filter(|&p| self.enabled(p)));
        v.push(Part::Cancel);
        v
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
        match self.focus {
            Part::Cancel | Part::Replace | Part::ReplaceAll => self.focus,
            _ => Part::FindNext,
        }
    }

    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        match self.focus {
            Part::Field | Part::With => {
                let mut copy = self.copy.take();
                let e = self.edit_mut()?;
                let done = kit::field_key::<Part>(e, key, mods, &mut copy);
                self.copy = copy;
                Some(done?.effects)
            }
            Part::Up | Part::Down if matches!(key, Key::Up | Key::Down | Key::Left | Key::Right) => {
                self.down = !self.down;
                self.focus = if self.down { Part::Down } else { Part::Up };
                Some(Vec::new())
            }
            _ => None,
        }
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if let Some(e) = self.edit_mut() {
            if !ch.is_control() {
                e.type_char(ch);
            }
            return Vec::new();
        }
        self.access(ch)
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match ch.to_ascii_lowercase() {
            'n' => self.set_focus(Part::Field),
            'c' => {
                self.match_case = !self.match_case;
                self.focus = Part::MatchCase;
            }
            'u' if !self.replace => {
                self.down = false;
                self.focus = Part::Up;
            }
            'd' if !self.replace => {
                self.down = true;
                self.focus = Part::Down;
            }
            'p' if self.replace => self.set_focus(Part::With),
            'r' if self.replace => return kit::activate(self, Part::Replace),
            'a' if self.replace => return kit::activate(self, Part::ReplaceAll),
            'f' => return kit::activate(self, Part::FindNext),
            _ => {}
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::MatchCase => {
                self.match_case = !self.match_case;
                Vec::new()
            }
            Part::FindNext | Part::Replace | Part::ReplaceAll | Part::Cancel => kit::activate(self, self.focus),
            _ => Vec::new(),
        }
    }

    fn press(&mut self, part: Option<Part>, x: i32, _: i32) -> Press<Part> {
        let Some(part) = part else { return Press::Nothing };
        match part {
            Part::Field | Part::With => {
                let font = crate::text::ms_sans_serif();
                let f = self.place(part).unwrap_or_default();
                self.focus = part;
                if let Some(e) = self.edit_mut() {
                    let at = e.index_at_in(font, x - f.x - 3);
                    e.press(at, false);
                }
                Press::Done
            }
            Part::MatchCase => {
                self.match_case = !self.match_case;
                self.focus = Part::MatchCase;
                Press::Done
            }
            Part::Up | Part::Down => {
                self.down = part == Part::Down;
                self.focus = part;
                Press::Done
            }
            Part::FindNext | Part::Replace | Part::ReplaceAll if !self.enabled(part) => Press::Done,
            _ => {
                self.set_focus(part);
                Press::Hold(part)
            }
        }
    }

    fn paste(&mut self, text: &str) {
        if let Some(e) = self.edit_mut() {
            e.paste(text);
        }
    }

    fn take_copy(&mut self) -> Option<String> {
        self.copy.take()
    }

    fn has_caret(&self) -> bool {
        matches!(self.focus, Part::Field | Part::With) && self.active
    }

    fn blink(&mut self, on: bool) {
        self.caret_on = on;
    }

    fn field_menu(&self, clipboard_has_text: bool) -> Option<crate::paint::Menu> {
        match self.focus {
            Part::Field => Some(self.field.menu(clipboard_has_text)),
            Part::With => Some(self.with.menu(clipboard_has_text)),
            _ => None,
        }
    }

    fn field_menu_chosen(&mut self, index: usize) -> Vec<Effect<Part>> {
        let mut copy = self.copy.take();
        let effects = match self.edit_mut() {
            Some(e) => kit::field_menu_chosen::<Part>(e, index, &mut copy).effects,
            None => Vec::new(),
        };
        self.copy = copy;
        effects
    }

    fn pointer(&self, x: i32, y: i32) -> kit::Pointer {
        let over = |p: Part| self.place(p).is_some_and(|f| f.contains(x, y));
        if over(Part::Field) || over(Part::With) { kit::Pointer::Text } else { kit::Pointer::Arrow }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_next_is_grey_until_something_is_typed() {
        let mut d = FindDialog::new(Era::Win98, &Search::default());
        assert!(!d.enabled(Part::FindNext) && d.down);
        d.typed('z');
        assert!(d.enabled(Part::FindNext));
        d.access('c');
        d.access('u');
        assert_eq!(d.search(), Search { what: "z".into(), match_case: true, down: false });
        assert_eq!(d.size(), (360, 126));
    }
}
