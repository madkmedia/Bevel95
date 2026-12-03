//! Hearts' Options dialog, laid out from the original's own window
//! (270x241, captured from mshearts.exe under wine): two etched group
//! boxes — the animation speed as three radios, and the computer player
//! names in three edit fields — with OK and Cancel at the right. Speed
//! decodes as FUN_0100584e: Slow 5, Normal 15, Fast 60 pixels per step,
//! stored in the registry value "speed"; the names are defaults Pauline,
//! Michele, Ben.

use crate::fb::{Framebuffer, Rect};
use crate::theme::Era;
use crate::window::{self, Frame, TitleButton};

use crate::dialog::{push_button, OPTION_OFF, OPTION_ON};
use crate::text::Fonts;

/// The Options client is the measured 270x241 (wine capture of the real
/// dialog); the window carries the frame and caption around it.
pub const SIZE: (i32, i32) = (270 + 2 * window::FRAME, 241 + window::CLIENT_Y + window::FRAME);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ok,
    Cancel,
    Slow,
    Normal,
    Fast,
    Name(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Slow,
    Normal,
    Fast,
}

impl Speed {
    /// FUN_0100584e's decode: 5, 15 or 60 pixels per step.
    pub fn px(self) -> i32 {
        match self {
            Self::Slow => 5,
            Self::Normal => 15,
            Self::Fast => 60,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Slow => "&Slow",
            Self::Normal => "&Normal",
            Self::Fast => "&Fast",
        }
    }
}

/// The edited copies; the caller commits them when the dialog closes with OK.
pub struct Options {
    pub era: Era,
    pub speed: Speed,
    pub names: [String; 3],
    pub focus: Option<Part>,
    edited_speed: Speed,
    edited_names: [String; 3],
    pressed: Option<Part>,
    /// The host reads these when the dialog closes with OK.
    pub result_speed: Speed,
    pub result_names: [String; 3],
    /// True when the dialog closes through OK, false through Cancel.
    pub accepted: bool,
}

impl Options {
    pub fn new(era: Era, speed: Speed, names: [String; 3]) -> Self {
        Options {
            era,
            speed,
            names: names.clone(),
            focus: None,
            edited_speed: speed,
            edited_names: names.clone(),
            pressed: None,
            result_speed: speed,
            result_names: names,
            accepted: false,
        }
    }

    /// The speed and names as edited, for the caller to commit on OK.
    pub fn edited(&self) -> (Speed, [String; 3]) {
        (self.edited_speed, self.edited_names.clone())
    }
}

// Measured from the real Options window (270x241 client, wine capture):
// group borders at x=8 and x=157, group 1's bottom at y=100, group 2's at
// y=226; radio rings centred on x=21, rows y=35/59/83 (pitch 24); edit
// fields (16,138/165/193) 73x21; OK (187,16) and Cancel (187,43) 73x21.
const GROUP_1: Rect = Rect { x: 8, y: 18, w: 150, h: 83 };
const GROUP_2: Rect = Rect { x: 8, y: 112, w: 150, h: 115 };
const RADIOS: [Speed; 3] = [Speed::Slow, Speed::Normal, Speed::Fast];
const NAME_YS: [i32; 3] = [138, 165, 193];

fn radio_center(i: usize) -> (i32, i32) {
    (21, 35 + i as i32 * 24)
}

/// The radio's hit area: the ring plus its label, as a Windows radio takes
/// the whole row.
fn radio_rect(i: usize) -> Rect {
    let (_, cy) = radio_center(i);
    Rect { x: 12, y: cy - 10, w: 125, h: 20 }
}

fn name_rect(i: u8) -> Rect {
    Rect { x: 16, y: NAME_YS[i as usize], w: 73, h: 21 }
}

fn ok_rect() -> Rect {
    Rect { x: 187, y: 16, w: 73, h: 21 }
}

fn cancel_rect() -> Rect {
    Rect { x: 187, y: 43, w: 73, h: 21 }
}

impl crate::kit::Form for Options {
    type Part = Part;

    fn title(&self) -> &str {
        "Hearts Options"
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &crate::theme::Theme, fonts: &Fonts) {
        let buttons = [
            crate::window::ButtonLook {
                button: TitleButton::Close,
                rect: window::title_button_rect(SIZE.0, TitleButton::Close),
                pressed: self.pressed == Some(Part::Cancel),
                enabled: true,
            },
        ];
        let frame = Frame {
            era: self.era,
            title: "Hearts Options",
            icon: None,
            active: true,
            buttons: &buttons,
        };
        window::paint_frame(fb, theme, fonts, &frame);
        let oy = window::CLIENT_Y;
        // the dialog's face, from the theme (the real 9x grey)
        let face = theme.colors.face;
        fb.fill(
            Rect { x: window::FRAME, y: oy, w: SIZE.0 - 2 * window::FRAME, h: SIZE.1 - oy - window::FRAME },
            face,
        );
        let c = &theme.colors;
        // group 1: Animation speed, an etched border whose top line breaks
        // where the caption sits (the MFC group box's own look)
        fb.frame(
            Rect { x: GROUP_1.x, y: GROUP_1.y + oy, w: GROUP_1.w, h: GROUP_1.h },
            c.highlight,
            c.shadow,
        );
        group_title(fb, face, 5, GROUP_1.y + oy - 6, "Animation speed", fonts.regular, c.text);
        // the radios: the kit's own Win95 radio art, as notepad's and
        // paint's dialogs draw it (the real one: a 13px grey ring, white
        // inside, a black dot when chosen)
        for (i, speed) in RADIOS.iter().enumerate() {
            let (_, cy) = radio_center(i);
            let cy = cy + oy;
            let rows = if self.edited_speed == *speed { OPTION_ON } else { OPTION_OFF };
            crate::dialog::art(fb, rows, 15, cy - 6, |b| match b {
                b'g' => Some(c.shadow),
                b'#' => Some(c.dark_shadow),
                b'W' => Some(c.highlight),
                b'l' => Some(c.light),
                _ => None,
            });
            fonts.regular.draw_label(fb, (32, cy - 6), speed.label(), 90, c.text, true);
        }
        // group 2: Computer player names, three sunken edit fields
        fb.frame(
            Rect { x: GROUP_2.x, y: GROUP_2.y + oy, w: GROUP_2.w, h: GROUP_2.h },
            c.highlight,
            c.shadow,
        );
        group_title(fb, face, 5, GROUP_2.y + oy - 6, "Computer player names", fonts.regular, c.text);
        for i in 0..3u8 {
            let r = name_rect(i);
            let wr = Rect { x: r.x, y: r.y + oy, w: r.w, h: r.h };
            fb.fill(wr, 0xFFFFFFFF);
            fb.frame(wr, c.shadow, 0xFFFFFFFF);
            let focused = self.focus == Some(Part::Name(i));
            let caret = if focused && (true) { "|" } else { "" };
            fonts.regular.draw(
                fb,
                wr.x + 7,
                wr.y + (wr.h - 13) / 2,
                &format!("{}{}", self.edited_names[i as usize], caret),
                c.text,
            );
        }
        // OK (the default, carrying the focus ring as captured) and Cancel
        push_button(fb, theme, fonts.regular, shift(ok_rect(), oy), "OK", true, self.pressed == Some(Part::Ok), true, true, true);
        push_button(fb, theme, fonts.regular, shift(cancel_rect(), oy), "Cancel", true, self.pressed == Some(Part::Cancel), false, true, false);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Self::Part> {
        let oy = window::CLIENT_Y;
        for (i, _) in RADIOS.iter().enumerate() {
            let r = shift(radio_rect(i), oy);
            if r.contains(x, y) {
                return Some([Part::Slow, Part::Normal, Part::Fast][i]);
            }
        }
        for i in 0..3u8 {
            if shift(name_rect(i), oy).contains(x, y) {
                return Some(Part::Name(i));
            }
        }
        if shift(ok_rect(), oy).contains(x, y) {
            return Some(Part::Ok);
        }
        if shift(cancel_rect(), oy).contains(x, y) {
            return Some(Part::Cancel);
        }
        None
    }

    fn rect(&self, part: Self::Part) -> Option<Rect> {
        let oy = window::CLIENT_Y;
        Some(match part {
            Part::Ok => shift(ok_rect(), oy),
            Part::Cancel => shift(cancel_rect(), oy),
            Part::Slow => shift(radio_rect(0), oy),
            Part::Normal => shift(radio_rect(1), oy),
            Part::Fast => shift(radio_rect(2), oy),
            Part::Name(i) => shift(name_rect(i), oy),
        })
    }

    fn enabled(&self, _part: Self::Part) -> bool {
        true
    }

    fn focus(&self) -> Self::Part {
        self.focus.unwrap_or(Part::Ok)
    }

    fn set_focus(&mut self, part: Self::Part) {
        self.focus = match part {
            Part::Name(i) => Some(Part::Name(i)),
            _ => None,
        };
    }

    fn tab_stops(&self) -> Vec<Self::Part> {
        vec![
            Part::Slow,
            Part::Normal,
            Part::Fast,
            Part::Name(0),
            Part::Name(1),
            Part::Name(2),
            Part::Ok,
            Part::Cancel,
        ]
    }

    fn set_pressed(&mut self, part: Option<Self::Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {
        // the access keys always show, as the capture does
    }

    fn enter(&self) -> Self::Part {
        Part::Ok
    }

    fn escape(&self) -> Self::Part {
        Part::Cancel
    }

    fn key(&mut self, key: crate::kit::Key, _mods: crate::kit::Mods) -> Option<Vec<crate::kit::Effect<Self::Part>>> {
        use crate::kit::Key;
        if let (Some(Part::Name(i)), Key::Other(8)) = (self.focus, key) {
            // VK_BACK
            self.edited_names[i as usize].pop();
            return Some(vec![]);
        }
        None
    }

    fn typed(&mut self, ch: char) -> Vec<crate::kit::Effect<Self::Part>> {
        if let Some(Part::Name(i)) = self.focus
            && ch.is_ascii_graphic()
            && self.edited_names[i as usize].chars().count() < 15
        {
            self.edited_names[i as usize].push(ch);
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<crate::kit::Effect<Self::Part>> {
        Vec::new()
    }

    fn press(&mut self, part: Option<Self::Part>, _x: i32, _y: i32) -> crate::kit::Press<Self::Part> {
        match part {
            Some(p @ Part::Slow) | Some(p @ Part::Normal) | Some(p @ Part::Fast) => {
                self.edited_speed = match p {
                    Part::Slow => Speed::Slow,
                    Part::Normal => Speed::Normal,
                    _ => Speed::Fast,
                };
                crate::kit::Press::Act(p)
            }
            Some(p @ Part::Name(_)) => {
                self.focus = Some(p);
                crate::kit::Press::Grab(p, 0)
            }
            Some(p) => crate::kit::Press::Hold(p),
            None => crate::kit::Press::Nothing,
        }
    }

    fn release(&mut self, part: Self::Part) -> Vec<crate::kit::Effect<Self::Part>> {
        use crate::kit::Effect;
        match part {
            Part::Ok => {
                self.accepted = true;
                self.result_speed = self.edited_speed;
                self.result_names = self.edited_names.clone();
                vec![Effect::Close]
            }
            Part::Cancel => {
                // Cancel puts the edited copies back the way they were
                self.accepted = false;
                self.result_speed = self.speed;
                self.result_names = self.names.clone();
                vec![Effect::Close]
            }
            _ => Vec::new(),
        }
    }

    fn access(&mut self, ch: char) -> Vec<crate::kit::Effect<Self::Part>> {
        match ch.to_ascii_lowercase() {
            's' => self.edited_speed = Speed::Slow,
            'n' => self.edited_speed = Speed::Normal,
            'f' => self.edited_speed = Speed::Fast,
            _ => return Vec::new(),
        }
        vec![]
    }
}

fn shift(r: Rect, oy: i32) -> Rect {
    Rect { x: r.x, y: r.y + oy, w: r.w, h: r.h }
}

/// A group box's caption, sitting in a break of the border: the face
/// behind the text is filled in first, so the etched line stops at the
/// caption's edges as the original's group boxes show.
fn group_title(
    fb: &mut Framebuffer,
    face: u32,
    x: i32,
    y: i32,
    text: &str,
    font: &crate::text::Font,
    color: u32,
) {
    let w = font.measure(text);
    fb.fill(Rect { x: x - 2, y: y - 2, w: w + 4, h: font.height + 4 }, face);
    font.draw(fb, x, y, text, color);
}
