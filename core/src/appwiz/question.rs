//! Windows 2000's question before Add/Remove Programs removes a Windows Installer program: its own
//! message box (APPWIZ.CPL's string 12325, "Are you sure you want to remove %s from your computer?",
//! titled "Add/Remove Programs", the question picture, Yes and No), measured on the Reference PC's
//! capture `win2000-truecolor-appwiz-remove-question`: the picture at 14, 33, the line from 65 in the
//! picture's middle, Yes and No (75 x 23, 6 apart) centered 17 under the picture, Yes the default;
//! the box as wide as the line and its margins. A message box with Yes and No has no Cancel: its X is
//! grayed and Esc does nothing.

use crate::fb::{Framebuffer, Rect};
use crate::icons::ClassicIcon;
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme};
use crate::window::{self, ButtonLook, Frame, TitleButton};

pub const TITLE: &str = "Add/Remove Programs";
static QUESTION: ClassicIcon = ClassicIcon::art("appwiz2000/question", crate::art::Look::Win2000);
const LINE_H: i32 = 13;
const TEXT_X: i32 = 65;
const TEXT_RIGHT: i32 = 10;
const BUTTONS_Y: i32 = 82;

/// The question's words for program `name`.
pub fn text(name: &str) -> String {
    format!("Are you sure you want to remove {name} from your computer?")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Yes,
    No,
    Close,
}

#[derive(Clone, Debug)]
pub struct RemoveQuestion {
    /// The identity of the entry asked about (the platform's): Yes acts on it alone.
    pub id: String,
    lines: Vec<String>,
    width: i32,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
}

impl RemoveQuestion {
    /// The question about `name` (entry `id`), wrapped to at most 5/8 of a screen `screen_w` wide as
    /// Windows' message boxes are.
    pub fn new(id: &str, name: &str, screen_w: i32, font: &Font) -> RemoveQuestion {
        let most = screen_w * 5 / 8 - TEXT_X - TEXT_RIGHT;
        let lines: Vec<String> = crate::dialog::wrap(font, &text(name), most).into_iter().map(|l| l.trim().to_string()).collect();
        let widest = lines.iter().map(|l| font.measure(l)).max().unwrap_or(0);
        RemoveQuestion { id: id.to_string(), width: (TEXT_X + widest + TEXT_RIGHT).max(189), lines, focus: Part::Yes, pressed: None, active: true, keys: false }
    }

    fn buttons_y(&self) -> i32 {
        BUTTONS_Y.max(33 + LINE_H * self.lines.len() as i32 + 17)
    }
}

impl Form for RemoveQuestion {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }
    fn size(&self) -> (i32, i32) {
        (self.width, self.buttons_y() + 23 + 14)
    }
    fn layout(&mut self, _: &Fonts) {}
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let close = ButtonLook { button: TitleButton::Close, rect: window::title_button_rect(self.width, TitleButton::Close), pressed: false, enabled: false };
        window::paint_frame(fb, theme, fonts, &Frame { era: Era::Win2000, title: TITLE, active: self.active, icon: None, buttons: &[close] });
        // XP's own question picture under the XP style.
        if theme.colors.luna {
            fb.draw_icon(&crate::luna_controls::message_icon(crate::luna_controls::MessageIcon::Question), 14, 33);
        } else {
            crate::colors16::draw_picture(fb, theme, &QUESTION.icon(), 14, 33);
        }
        let top = 33 + ((32 - LINE_H * self.lines.len() as i32) / 2).max(0);
        for (n, line) in self.lines.iter().enumerate() {
            fonts.regular.draw(fb, TEXT_X, top + LINE_H * n as i32, line, theme.colors.text);
        }
        for (part, label) in [(Part::Yes, "&Yes"), (Part::No, "&No")] {
            let focused = self.focus == part;
            let r = self.rect(part).unwrap_or_default();
            crate::dialog::push_button(fb, theme, fonts.regular, r, label, focused, self.pressed == Some(part), self.active && self.keys && focused, true, self.keys);
        }
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        let x = (self.width - 156) / 2 + 1;
        match part {
            Part::Yes => Some(Rect::new(x, self.buttons_y(), 75, 23)),
            Part::No => Some(Rect::new(x + 81, self.buttons_y(), 75, 23)),
            Part::Close => Some(window::title_button_rect(self.width, TitleButton::Close)),
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Yes, Part::No, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }
    fn enabled(&self, part: Part) -> bool {
        part != Part::Close
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        if part != Part::Close {
            self.focus = part;
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Yes, Part::No]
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
        self.focus
    }
    /// Esc does nothing (no Cancel): the grayed X, which the kit leaves alone.
    fn escape(&self) -> Part {
        Part::Close
    }
    fn key(&mut self, key: Key, _: Mods) -> Option<Vec<Effect<Part>>> {
        if matches!(key, Key::Left | Key::Right | Key::Up | Key::Down) {
            self.focus = if self.focus == Part::Yes { Part::No } else { Part::Yes };
            return Some(Vec::new());
        }
        None
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        self.keys = true;
        match ch.to_ascii_lowercase() {
            'y' => vec![Effect::Activate(Part::Yes)],
            'n' => vec![Effect::Activate(Part::No)],
            _ => Vec::new(),
        }
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        self.access(ch)
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        vec![Effect::Activate(self.focus)]
    }
    fn press(&mut self, part: Option<Part>, _: i32, _: i32) -> Press<Part> {
        match part {
            Some(p @ (Part::Yes | Part::No)) => {
                self.focus = p;
                Press::Hold(p)
            }
            Some(Part::Close) => Press::Done,
            None => Press::Nothing,
        }
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        if part == Part::Close { Vec::new() } else { vec![Effect::Activate(part)] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yes_is_the_default_and_esc_answers_nothing() {
        let font = crate::text::stored("Tahoma", 11, false).unwrap();
        let mut q = RemoveQuestion::new("Machine\\{T}", "Windows 2000 Support Tools", 800, &font);
        assert_eq!(q.size(), (482, 119), "the Reference PC's box");
        assert_eq!(q.enter(), Part::Yes);
        assert!(!q.enabled(q.escape()), "Esc: the grayed X, nothing");
        q.key(Key::Right, Mods::default());
        assert_eq!(q.enter(), Part::No);
        assert_eq!(q.access('y'), vec![Effect::Activate(Part::Yes)]);
        assert_eq!(q.release(Part::Close), Vec::new());
    }
}
