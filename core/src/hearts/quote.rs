//! The Quote dialog (dialog 501): "Quote for The Microsoft Hearts
//! Network", the four-suits icon at the left, the Shakespeare quotation
//! and its attribution, OK. The client is the real window's 250x124
//! (the Windows 98 SE capture): the three lines share one centre — the
//! resource's own static's — at x=153, the quote's two lines at y 14 and
//! 29, the attribution at y 58, the icon 32x32 at (25,28), OK 73x21 at
//! (115,89).

use crate::fb::{Framebuffer, Rect};
use crate::theme::Era;
use crate::window::{self, Frame, TitleButton};

use crate::dialog::push_button;
use crate::text::Fonts;

pub const CLIENT: (i32, i32) = (250, 124);
pub const SIZE: (i32, i32) = (250 + 2 * window::FRAME, 124 + window::CLIENT_Y + window::FRAME);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ok,
    /// The caption's X.
    Close,
}

pub struct Quote {
    pub era: Era,
    pressed: Option<Part>,
    active: bool,
}

impl Quote {
    pub fn new(era: Era) -> Self {
        Quote { era, pressed: None, active: true }
    }
}

const LINES: [(&str, i32); 2] = [("I come not, friends, to steal away", 14), ("your hearts...", 29)];
const ATTRIBUTION: &str = "- Julius Caesar, Act III, scene ii";

const ICON: (i32, i32) = (25, 28);
const OK: Rect = Rect { x: 115, y: 89, w: 73, h: 21 };
/// The centre the resource's own static gives the three lines.
const CENTRE: i32 = 153;

impl crate::kit::Form for Quote {
    type Part = Part;

    fn title(&self) -> &str {
        "Quote for The Microsoft Hearts Network"
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &crate::theme::Theme, fonts: &Fonts) {
        let icon = crate::hearts::art::suits_icon(16);
        let buttons = [crate::window::ButtonLook {
            button: TitleButton::Close,
            rect: window::title_button_rect(SIZE.0, TitleButton::Close),
            pressed: self.pressed == Some(Part::Close),
            enabled: true,
        }];
        let frame = Frame {
            era: self.era,
            title: "Quote for The Microsoft Hearts Network",
            icon: Some(&icon),
            active: self.active,
            buttons: &buttons,
        };
        window::paint_frame(fb, theme, fonts, &frame);
        let oy = window::CLIENT_Y;
        let face = theme.colors.face;
        fb.fill(Rect { x: window::FRAME, y: oy, w: SIZE.0 - 2 * window::FRAME, h: SIZE.1 - oy - window::FRAME }, face);
        let c = &theme.colors;
        fb.draw_icon(&crate::hearts::art::suits_icon(32), ICON.0, ICON.1 + oy);
        for (text, y) in LINES {
            let x = CENTRE - fonts.regular.measure(text) / 2;
            fonts.regular.draw(fb, x, oy + y, text, c.text);
        }
        let x = CENTRE - fonts.regular.measure(ATTRIBUTION) / 2;
        fonts.regular.draw(fb, x, oy + 58, ATTRIBUTION, c.text);
        push_button(
            fb,
            theme,
            fonts.regular,
            shift(OK, oy),
            "OK",
            true,
            self.pressed == Some(Part::Ok),
            self.active,
            true,
            true,
        );
    }

    fn rect(&self, part: Self::Part) -> Option<Rect> {
        let oy = window::CLIENT_Y;
        Some(match part {
            Part::Ok => shift(OK, oy),
            Part::Close => window::title_button_rect(SIZE.0, TitleButton::Close),
        })
    }

    fn hit(&self, x: i32, y: i32) -> Option<Self::Part> {
        [Part::Ok, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn enabled(&self, _part: Self::Part) -> bool {
        true
    }

    fn focus(&self) -> Self::Part {
        Part::Ok
    }

    fn set_focus(&mut self, _: Self::Part) {}

    fn tab_stops(&self) -> Vec<Self::Part> {
        vec![Part::Ok]
    }

    fn set_pressed(&mut self, part: Option<Self::Part>) {
        self.pressed = part;
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn show_keys(&mut self) {
        // no access keys: the quotation and its attribution carry none
    }

    fn access(&mut self, _ch: char) -> Vec<crate::kit::Effect<Self::Part>> {
        Vec::new()
    }

    fn space(&mut self) -> Vec<crate::kit::Effect<Self::Part>> {
        Vec::new()
    }

    fn enter(&self) -> Self::Part {
        Part::Ok
    }

    fn escape(&self) -> Self::Part {
        Part::Close
    }

    fn press(&mut self, part: Option<Self::Part>, _x: i32, _y: i32) -> crate::kit::Press<Self::Part> {
        match part {
            Some(p @ Part::Ok) => crate::kit::Press::Hold(p),
            Some(p @ Part::Close) => crate::kit::Press::Act(p),
            None => crate::kit::Press::Nothing,
        }
    }

    fn release(&mut self, part: Self::Part) -> Vec<crate::kit::Effect<Self::Part>> {
        use crate::kit::Effect;
        match part {
            Part::Ok => vec![Effect::Close],
            Part::Close => Vec::new(),
        }
    }
}

fn shift(r: Rect, oy: i32) -> Rect {
    Rect { x: r.x, y: r.y + oy, w: r.w, h: r.h }
}
