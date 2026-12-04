//! The welcome dialog, the program's front door (dialog 503): "Welcome to
//! the Microsoft Hearts Network.", the person's name in an edit field, OK
//! and Quit. The client is the real window's 353x81 (wine capture): the
//! heading's ink at (23,23), the prompt's at (23,47), the name edit at
//! (150,41) 120x20, and OK (265,12) and Quit (265,40) at 73x21 like every
//! other dialog button. The 2001 game pre-fills the person's name from its
//! registry value "name"; Bevel95's person is "You" until they type.

use crate::fb::{Framebuffer, Rect};
use crate::theme::Era;
use crate::window::{self, Frame, TitleButton};

use crate::dialog::push_button;
use crate::text::Fonts;

/// The welcome's client, as the real window measures.
pub const CLIENT: (i32, i32) = (353, 81);
/// The window's full paint surface: the client plus its frame and caption.
pub const SIZE: (i32, i32) = (353 + 2 * window::FRAME, 81 + window::CLIENT_Y + window::FRAME);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ok,
    Quit,
    Name,
    /// The caption's X: the front door's close is the program's quit.
    TitleClose,
}

pub struct Welcome {
    pub era: Era,
    /// The name as the dialog hands it over on OK (empty means the
    /// caller's default stands).
    pub name: String,
    /// True when the dialog closes through OK, false through Quit.
    pub accepted: bool,
    focus: Option<Part>,
    pressed: Option<Part>,
    caret: bool,
    /// The name comes up selected (the EDIT control's select-all on
    /// gaining focus by Tab, as the wine capture's highlighted "Matt"
    /// shows); the first typing replaces it.
    selected: bool,
}

impl Welcome {
    pub fn new(era: Era, name: String) -> Self {
        Welcome { era, name, accepted: false, focus: Some(Part::Name), pressed: None, caret: true, selected: true }
    }
}

const EDIT: Rect = Rect { x: 143, y: 41, w: 97, h: 20 };

fn ok_rect() -> Rect {
    Rect { x: 265, y: 12, w: 73, h: 21 }
}

fn quit_rect() -> Rect {
    Rect { x: 265, y: 40, w: 73, h: 21 }
}

impl crate::kit::Form for Welcome {
    type Part = Part;

    fn title(&self) -> &str {
        "The Microsoft Hearts Network"
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &crate::theme::Theme, fonts: &Fonts) {
        // the welcome carries the app's heart in its title bar, as the 98
        // and wine captures show (unlike most dialogs, which have none)
        let icon = crate::hearts::art::icon(self.era, 16);
        let buttons = [crate::window::ButtonLook {
            button: TitleButton::Close,
            rect: window::title_button_rect(SIZE.0, TitleButton::Close),
            pressed: self.pressed == Some(Part::TitleClose),
            enabled: true,
        }];
        let frame = Frame {
            era: self.era,
            title: "The Microsoft Hearts Network",
            icon: Some(&icon),
            active: true,
            buttons: &buttons,
        };
        window::paint_frame(fb, theme, fonts, &frame);
        let oy = window::CLIENT_Y;
        let face = theme.colors.face;
        fb.fill(Rect { x: window::FRAME, y: oy, w: SIZE.0 - 2 * window::FRAME, h: SIZE.1 - oy - window::FRAME }, face);
        let c = &theme.colors;
        // the greeting and the prompt, at the measured ink positions
        fonts.regular.draw(fb, 24, oy + 23, "Welcome to the Microsoft Hearts Network.", c.text);
        fonts.regular.draw(fb, 24, oy + 47, "What is your name?", c.text);
        // the name edit: a sunken well; the name comes up selected (the
        // EDIT control's select-all on focus, as the capture shows)
        let wr = Rect { x: EDIT.x, y: EDIT.y + oy, w: EDIT.w, h: EDIT.h };
        if self.selected {
            fb.fill(wr, c.flash_face);
            fonts.regular.draw(fb, wr.x + 5, wr.y + (wr.h - 13) / 2, &self.name, c.flash_text);
        } else {
            fb.fill(wr, 0xFFFFFFFF);
            fb.frame(wr, c.shadow, 0xFFFFFFFF);
            let caret = if self.focus == Some(Part::Name) && self.caret { "|" } else { "" };
            fonts.regular.draw(fb, wr.x + 5, wr.y + (wr.h - 13) / 2, &format!("{}{}", self.name, caret), c.text);
        }
        // OK (the default, carrying the focus) and Quit
        push_button(
            fb,
            theme,
            fonts.regular,
            shift(ok_rect(), oy),
            "OK",
            true,
            self.pressed == Some(Part::Ok),
            true,
            true,
            true,
        );
        push_button(
            fb,
            theme,
            fonts.regular,
            shift(quit_rect(), oy),
            "Quit",
            true,
            self.pressed == Some(Part::Quit),
            false,
            true,
            false,
        );
    }

    fn hit(&self, x: i32, y: i32) -> Option<Self::Part> {
        if window::title_button_rect(SIZE.0, TitleButton::Close).contains(x, y) {
            return Some(Part::TitleClose);
        }
        let oy = window::CLIENT_Y;
        if shift(EDIT, oy).contains(x, y) {
            return Some(Part::Name);
        }
        if shift(ok_rect(), oy).contains(x, y) {
            return Some(Part::Ok);
        }
        if shift(quit_rect(), oy).contains(x, y) {
            return Some(Part::Quit);
        }
        None
    }

    fn rect(&self, part: Self::Part) -> Option<Rect> {
        let oy = window::CLIENT_Y;
        Some(match part {
            Part::Ok => shift(ok_rect(), oy),
            Part::Quit => shift(quit_rect(), oy),
            Part::Name => shift(EDIT, oy),
            Part::TitleClose => window::title_button_rect(SIZE.0, TitleButton::Close),
        })
    }

    fn enabled(&self, _part: Self::Part) -> bool {
        true
    }

    fn focus(&self) -> Self::Part {
        self.focus.unwrap_or(Part::Ok)
    }

    fn set_focus(&mut self, part: Self::Part) {
        self.focus = Some(part);
        // Tabbing into the name selects it whole (the EDIT control's way)
        self.selected = part == Part::Name;
    }

    fn tab_stops(&self) -> Vec<Self::Part> {
        vec![Part::Ok, Part::Quit, Part::Name]
    }

    fn set_pressed(&mut self, part: Option<Self::Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {
        // no access keys: the greeting, the prompt and the two buttons
        // carry none (the resource's labels are plain)
    }

    fn access(&mut self, _ch: char) -> Vec<crate::kit::Effect<Self::Part>> {
        Vec::new()
    }

    fn has_caret(&self) -> bool {
        self.focus == Some(Part::Name)
    }

    fn blink(&mut self, on: bool) {
        self.caret = on;
    }

    fn enter(&self) -> Self::Part {
        Part::Ok
    }

    fn escape(&self) -> Self::Part {
        Part::Quit
    }

    fn key(&mut self, key: crate::kit::Key, _mods: crate::kit::Mods) -> Option<Vec<crate::kit::Effect<Self::Part>>> {
        use crate::kit::{Effect, Key};
        match key {
            // Enter accepts, Escape quits, as the two buttons do
            Key::Enter => {
                self.accepted = true;
                Some(vec![Effect::Close])
            }
            Key::Escape => {
                self.accepted = false;
                Some(vec![Effect::Close])
            }
            Key::Other(8) if self.focus == Some(Part::Name) => {
                // VK_BACK: a selected name goes whole, otherwise the last letter
                if self.selected {
                    self.name.clear();
                    self.selected = false;
                } else {
                    self.name.pop();
                }
                Some(vec![])
            }
            _ => None,
        }
    }

    fn typed(&mut self, ch: char) -> Vec<crate::kit::Effect<Self::Part>> {
        if self.focus == Some(Part::Name) && ch.is_ascii_graphic() {
            if self.selected {
                self.name.clear();
                self.selected = false;
            }
            if self.name.chars().count() < 26 {
                self.name.push(ch);
            }
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<crate::kit::Effect<Self::Part>> {
        if self.focus == Some(Part::Name) {
            if self.selected {
                self.name.clear();
                self.selected = false;
            }
            if self.name.chars().count() < 26 {
                self.name.push(' ');
            }
        }
        Vec::new()
    }

    fn press(&mut self, part: Option<Self::Part>, _x: i32, _y: i32) -> crate::kit::Press<Self::Part> {
        match part {
            Some(p @ (Part::Ok | Part::Quit)) => crate::kit::Press::Hold(p),
            // the caption's X acts at once, as the dialogs' own does
            Some(p @ Part::TitleClose) => crate::kit::Press::Act(p),
            Some(p @ Part::Name) => {
                // a click sets the caret: a selection clears (Windows' way)
                if self.focus == Some(Part::Name) {
                    self.selected = false;
                }
                self.focus = Some(p);
                crate::kit::Press::Grab(p, 0)
            }
            None => crate::kit::Press::Nothing,
        }
    }

    fn release(&mut self, part: Self::Part) -> Vec<crate::kit::Effect<Self::Part>> {
        use crate::kit::Effect;
        match part {
            Part::Ok => {
                self.accepted = true;
                vec![Effect::Close]
            }
            Part::Quit => {
                self.accepted = false;
                vec![Effect::Close]
            }
            Part::Name | Part::TitleClose => Vec::new(),
        }
    }
}

fn shift(r: Rect, oy: i32) -> Rect {
    Rect { x: r.x, y: r.y + oy, w: r.w, h: r.h }
}
