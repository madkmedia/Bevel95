//! Windows 3.1's Task List (TASKMAN.EXE; Ctrl+Esc, or a double-click on the desktop: capture 33 and
//! 36): a dialog 290 x 203, the list of open windows (MS Sans Serif 8 bold, as 3.1 drew a dialog
//! whose template names a font, rows 13 high, 7 of them), Switch To (the default), End Task and
//! Cancel, a double black line, Cascade, Tile and Arrange Icons. What each button does is the
//! platform's (`platform/win`'s `task_list.rs`): Switch To brings the chosen window forward (a
//! minimized one restored), End Task asks it to close (never forced), Cascade and Tile are Windows'
//! own arranging of the listed windows, Arrange Icons lines up the desktop's icons.

use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::{Font, Fonts};
use crate::theme::Theme;

use super::controls::{ButtonState, list_box, push_button};
use super::frame::{self, Frame, Kind};
use super::{BLACK, DEFAULT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    List,
    SwitchTo,
    EndTask,
    Cancel,
    Cascade,
    Tile,
    ArrangeIcons,
}

const BUTTONS: [(Part, &str); 6] = [
    (Part::SwitchTo, "&Switch To"),
    (Part::EndTask, "&End Task"),
    (Part::Cancel, "Cancel"),
    (Part::Cascade, "&Cascade"),
    (Part::Tile, "&Tile"),
    (Part::ArrangeIcons, "&Arrange Icons"),
];

/// The window's size (capture 33).
pub const SIZE: (i32, i32) = (290, 203);
const LIST: Rect = Rect::new(9, 28, 272, 93);
const ROW_H: i32 = 13;
const VISIBLE: usize = 7;

fn button_rect(part: Part) -> Rect {
    let i = BUTTONS.iter().position(|(p, _)| *p == part).unwrap_or(0);
    let (col, row) = (i % 3, i / 3);
    let x = [7, 96, 185][col];
    let w = if col == 2 { 96 } else { 79 };
    Rect::new(x, if row == 0 { 138 } else { 170 }, w, 23)
}

/// The Task List: the windows' titles (in the order the platform gives: the one in front first).
#[derive(Clone, Debug)]
pub struct TaskList {
    pub titles: Vec<String>,
    pub selected: usize,
    first: usize,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
}

/// The dialog's letters: MS Sans Serif 8 bold.
fn font<'a>(fonts: &Fonts<'a>) -> &'a Font {
    fonts.bold
}

impl TaskList {
    pub fn new(titles: Vec<String>) -> TaskList {
        TaskList { titles, selected: 0, first: 0, focus: Part::List, pressed: None, active: true }
    }

    /// Where the window goes: centred on the screen (`w` x `h`, 1x), or (a double-click on the desktop)
    /// round the pointer at `at`, kept on the screen.
    pub fn place(w: i32, h: i32, at: Option<(i32, i32)>) -> (i32, i32) {
        let (x, y) = match at {
            None => ((w - SIZE.0) / 2, (h - SIZE.1) / 2),
            Some((px, py)) => (px - SIZE.0 / 2, py - SIZE.1 / 2),
        };
        (x.clamp(0, (w - SIZE.0).max(0)), y.clamp(0, (h - SIZE.1).max(0)))
    }

    fn select(&mut self, i: usize) {
        if self.titles.is_empty() {
            return;
        }
        self.selected = i.min(self.titles.len() - 1);
        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + VISIBLE {
            self.first = self.selected + 1 - VISIBLE;
        }
    }

    fn row_at(&self, y: i32) -> Option<usize> {
        let k = (y - LIST.y - 1).div_euclid(ROW_H);
        let i = self.first + k.max(0) as usize;
        (k >= 0 && (k as usize) < VISIBLE && i < self.titles.len()).then_some(i)
    }
}

impl Form for TaskList {
    type Part = Part;

    fn title(&self) -> &str {
        "Task List"
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, _theme: &Theme, fonts: &Fonts) {
        let system = super::system();
        let r = Rect::new(0, 0, SIZE.0, SIZE.1);
        let l = frame::paint(fb, r, &Frame { kind: Kind::Dialog, title: "Task List", active: self.active, buttons: Default::default(), menu: false }, &DEFAULT, system);
        list_box(fb, LIST, &self.titles, self.first, Some(self.selected), self.focus == Part::List, ROW_H, &DEFAULT, font(fonts));
        // The double black line between the two rows of buttons.
        fb.fill(Rect::new(l.client.x, 165, l.client.w, 2), BLACK);
        for (part, label) in BUTTONS {
            let default = match self.focus {
                Part::List => part == Part::SwitchTo,
                f => f == part,
            };
            let st = ButtonState { default, pressed: self.pressed == Some(part), focused: self.focus == part, disabled: false };
            push_button(fb, button_rect(part), label, st, &DEFAULT, font(fonts));
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if LIST.contains(x, y) {
            return Some(Part::List);
        }
        BUTTONS.iter().map(|(p, _)| *p).find(|&p| button_rect(p).contains(x, y))
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        Some(if part == Part::List { LIST } else { button_rect(part) })
    }

    fn enabled(&self, part: Part) -> bool {
        !matches!(part, Part::SwitchTo | Part::EndTask) || !self.titles.is_empty()
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        self.focus = part;
    }

    fn tab_stops(&self) -> Vec<Part> {
        let mut v = vec![Part::List];
        v.extend(BUTTONS.iter().map(|(p, _)| *p));
        v
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {}

    fn enter(&self) -> Part {
        if self.focus == Part::List { Part::SwitchTo } else { self.focus }
    }

    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.focus != Part::List || self.titles.is_empty() {
            return None;
        }
        let last = self.titles.len() - 1;
        let to = match key {
            Key::Up => self.selected.saturating_sub(1),
            Key::Down => (self.selected + 1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::PageUp => self.selected.saturating_sub(VISIBLE - 1),
            Key::PageDown => (self.selected + VISIBLE - 1).min(last),
            _ => return None,
        };
        self.select(to);
        Some(Vec::new())
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let ch = ch.to_ascii_lowercase();
        BUTTONS
            .iter()
            .find(|(_, l)| {
                let (text, key) = crate::text::split_access_key(l);
                key.and_then(|k| text.chars().nth(k)).is_some_and(|c| c.to_ascii_lowercase() == ch)
            })
            .map(|(p, _)| vec![Effect::Activate(*p)])
            .unwrap_or_default()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        if self.focus == Part::List { Vec::new() } else { vec![Effect::Activate(self.focus)] }
    }

    fn press(&mut self, part: Option<Part>, _x: i32, y: i32) -> Press<Part> {
        match part {
            Some(Part::List) => {
                self.focus = Part::List;
                if let Some(i) = self.row_at(y) {
                    self.select(i);
                }
                Press::Done
            }
            Some(p) => {
                self.focus = p;
                Press::Hold(p)
            }
            None => Press::Nothing,
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        // A double-click on a row is Switch To.
        if LIST.contains(x, y) && self.row_at(y).is_some() {
            self.select(self.row_at(y)?);
            return Some(vec![Effect::Activate(Part::SwitchTo)]);
        }
        None
    }

    fn wheel(&mut self, notches: i32) {
        let to = (self.selected as i32 - notches).clamp(0, self.titles.len().saturating_sub(1) as i32);
        self.select(to as usize);
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_where_the_capture_has_them() {
        // Capture 33, the window at 175,138: Switch To 182..260, End Task 271..349, Cancel 360..455.
        assert_eq!(button_rect(Part::SwitchTo), Rect::new(7, 138, 79, 23));
        assert_eq!(button_rect(Part::EndTask).x + 175, 271);
        assert_eq!(button_rect(Part::Cancel).right() + 175, 456);
        assert_eq!(button_rect(Part::ArrangeIcons).y + 138, 308);
    }

    #[test]
    fn it_opens_in_the_middle_or_round_the_pointer() {
        assert_eq!(TaskList::place(640, 480, None), (175, 138));
        assert_eq!(TaskList::place(640, 480, Some((5, 5))), (0, 0), "kept on the screen");
    }

    #[test]
    fn the_keys_move_the_choice_and_enter_switches() {
        let mut t = TaskList::new((0..10).map(|i| format!("w{i}")).collect());
        for _ in 0..8 {
            t.key(Key::Down, Mods::default());
        }
        assert_eq!((t.selected, t.first), (8, 2));
        assert_eq!(t.enter(), Part::SwitchTo);
        assert_eq!(t.escape(), Part::Cancel);
    }
}
