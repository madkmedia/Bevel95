//! The Start menu's Rename window ("New name:", OK, Cancel), as Windows 2000 and XP opened it from an
//! item's right-click menu; measured on the Reference PCs (2000: 347 x 114 with its field at 87, 33;
//! XP the same under its taller caption). Vista and 7 renamed inside the list instead: Bevel95 shows
//! this window there too, in their own dress (a departure). It only takes the name: the platform
//! refuses one no file can have, and hands a good one to Windows' file machinery.

use crate::dialog;
use crate::edit::{self, Edit};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::language::tr;
use crate::text::Fonts;
use crate::theme::Theme;
use crate::window::{self, ButtonLook, Frame, TitleButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Name,
    Ok,
    Cancel,
    Close,
}

const SIZE: (i32, i32) = (347, 114);
const LABEL: (i32, i32) = (14, 37);
const FIELD: Rect = Rect::new(87, 33, 245, 23);
const OK: Rect = Rect::new(177, 76, 75, 23);
const CANCEL: Rect = Rect::new(258, 76, 75, 23);
/// Where the field's letters start in it, and how much of its width they do not get.
const TEXT_IN: (i32, i32) = (6, 3);
/// The room kept between the label and the field.
const GAP: i32 = 6;
/// The longest name one part of a path may have in Windows, less the ".lnk" that is not shown.
const MOST: usize = 250;

/// The window, opened with the item's name selected.
pub struct RenameItem {
    name: Edit,
    /// The name as it was: the same one typed (or none) renames nothing.
    was: String,
    field: Rect,
    /// The letters it was laid out with: a press finds its character by them.
    letters: Option<crate::text::Font>,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    caret: bool,
    copy: Option<String>,
    keys: bool,
}

impl RenameItem {
    /// `keys`: the access keys are underlined from the start (the menu was used by the keyboard).
    pub fn new(name: &str, keys: bool) -> RenameItem {
        let mut edit = Edit::new(name).with_rule(Some(MOST), edit::Allow::Any);
        edit.select_all();
        RenameItem { name: edit, was: name.to_string(), field: FIELD, letters: None, focus: Part::Name, pressed: None, active: true, caret: true, copy: None, keys }
    }

    /// The new name typed, without the spaces around it; `None`: empty, or the name it had.
    pub fn typed(&self) -> Option<String> {
        let name = self.name.text.trim();
        (!name.is_empty() && name != self.was.trim()).then(|| name.to_string())
    }
}

impl Form for RenameItem {
    type Part = Part;

    fn title(&self) -> &str {
        tr("Rename")
    }
    fn size(&self) -> (i32, i32) {
        SIZE
    }
    fn layout(&mut self, fonts: &Fonts) {
        // A longer word in another language moves the field's left edge: nothing is squeezed.
        let left = FIELD.x.max(LABEL.0 + fonts.regular.measure_label(tr("&New name:")) + GAP).min(FIELD.right() - 60);
        self.field = Rect::new(left, FIELD.y, FIELD.right() - left, FIELD.h);
        self.letters = Some(fonts.regular.clone());
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let close = ButtonLook {
            button: TitleButton::Close,
            rect: window::title_button_rect(SIZE.0, TitleButton::Close),
            pressed: self.pressed == Some(Part::Close),
            enabled: true,
        };
        window::paint_frame(fb, theme, fonts, &Frame { era: theme.era, title: self.title(), icon: None, active: self.active, buttons: &[close] });
        let font = fonts.regular;
        font.draw_label(fb, LABEL, tr("&New name:"), self.field.x - LABEL.0, c.text, self.keys);
        let room = dialog::well(fb, self.field, c);
        let (x, w) = (self.field.x + TEXT_IN.0, self.field.w - TEXT_IN.0 - TEXT_IN.1);
        edit::paint_line_in(fb, font, &self.name, x, self.field.y + 3, w, room, self.has_caret() && self.active, self.caret, c);
        for (part, r, text) in [(Part::Ok, OK, tr("OK")), (Part::Cancel, CANCEL, tr("Cancel"))] {
            let framed = self.active && self.enter() == part;
            dialog::push_button(fb, theme, font, r, text, framed, self.pressed == Some(part), self.active && self.focus == part, true, self.keys);
        }
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        Some(match part {
            Part::Name => self.field,
            Part::Ok => OK,
            Part::Cancel => CANCEL,
            Part::Close => window::title_button_rect(SIZE.0, TitleButton::Close),
        })
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Name, Part::Ok, Part::Cancel, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }
    fn enabled(&self, _: Part) -> bool {
        true
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        if part == Part::Name {
            self.name.select_all();
        }
        self.focus = part;
    }
    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Name, Part::Ok, Part::Cancel]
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
        if !self.has_caret() {
            return None;
        }
        Some(kit::field_key(&mut self.name, key, mods, &mut self.copy)?.effects)
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.has_caret() {
            self.name.type_char(ch);
        }
        Vec::new()
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        if crate::text::matches_access_key(tr("&New name:"), ch) {
            self.set_focus(Part::Name);
        }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        if self.has_caret() { Vec::new() } else { kit::activate(self, self.focus) }
    }
    fn press(&mut self, part: Option<Part>, x: i32, _: i32) -> Press<Part> {
        let Some(p) = part else { return Press::Nothing };
        if p == Part::Name {
            self.focus = p;
            let font = self.letters.as_ref().unwrap_or(crate::text::ms_sans_serif());
            self.name.press(self.name.index_at_in(font, x - self.field.x - TEXT_IN.0), false);
            return Press::Done;
        }
        if p != Part::Close {
            self.focus = p;
        }
        Press::Hold(p)
    }
    fn paste(&mut self, s: &str) {
        if self.has_caret() {
            self.name.paste(s);
        }
    }
    fn take_copy(&mut self) -> Option<String> {
        self.copy.take()
    }
    fn has_caret(&self) -> bool {
        self.focus == Part::Name
    }
    fn blink(&mut self, on: bool) {
        self.caret = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_name_is_taken() {
        let mut w = RenameItem::new("Made up", false);
        assert_eq!(w.typed(), None, "the same name");
        for ch in "  ".chars() {
            Form::typed(&mut w, ch);
        }
        assert_eq!(w.typed(), None, "typed over by spaces: none");
        for ch in "New name ".chars() {
            Form::typed(&mut w, ch);
        }
        assert_eq!(w.typed().as_deref(), Some("New name"));
        // A change of only the case of letters is a new name.
        let mut w = RenameItem::new("made up", false);
        w.paste("Made up");
        assert_eq!(w.typed().as_deref(), Some("Made up"));
        // Enter is OK wherever the focus is but on Cancel; Esc cancels.
        assert_eq!((w.enter(), w.escape()), (Part::Ok, Part::Cancel));
        w.set_focus(Part::Cancel);
        assert_eq!(w.enter(), Part::Cancel);
    }

    /// The label never reaches into the field, in any language and look.
    #[test]
    fn the_label_keeps_its_room() {
        use crate::language::{Language, with_language};
        for lang in Language::TRANSLATED {
            crate::text::extra::with_metrics(lang, || {
                for (face, px) in [("MS Sans Serif", 11), ("Tahoma", 11)] {
                    let Some(font) = crate::text::stored(face, px, false) else { continue };
                    let fonts = Fonts { regular: &font, bold: &font };
                    let mut w = RenameItem::new("Made up", true);
                    with_language(lang, || {
                        w.layout(&fonts);
                        assert!(LABEL.0 + font.measure_label(tr("&New name:")) <= w.field.x, "{lang:?} {face}");
                    });
                    assert!(w.field.right() == FIELD.right() && w.field.w >= 150);
                }
            });
        }
    }
}
