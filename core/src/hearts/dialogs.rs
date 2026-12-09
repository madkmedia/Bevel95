//! Hearts' dialogs from MSHEARTS.EXE's own templates (the same in Windows 95 and 98), in dialog
//! units turned into pixels as Windows does for MS Sans Serif 8: the start dialog "The Microsoft
//! Hearts Network" (503), Hearts Options (505), the Quote (501) and the shell's About box. The
//! start dialog's two ways to play are grayed, as the Reference PC showed them (it had no network;
//! Bevel95's Hearts plays against the computer only and has no network code at all).

use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::shell_about;
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, ButtonLook, Frame, TitleButton};

use super::state::Speed;

/// Longest name a box takes (PROVISIONAL: the original's limit was not measured).
pub const NAME_LIMIT: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ok,
    Cancel,
    Close,
    Field(usize),
    Radio(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Welcome,
    Options,
    Quote,
    About {
        memory: String,
    },
    /// At the game's end: the game's own question (its words; the box's look PROVISIONAL).
    PlayAgain,
}

/// A radio button of a template: its place in dialog units and its label.
type Radio = ((i32, i32, i32, i32), &'static str);

/// A place in dialog units to window pixels.
fn px(x: i32, y: i32, w: i32, h: i32) -> Rect {
    let (x0, y0) = ((x * 3 + 1) / 2, (y * 13 + 4) / 8);
    let (x1, y1) = (((x + w) * 3 + 1) / 2, ((y + h) * 13 + 4) / 8);
    Rect::new(window::FRAME + x0, window::CLIENT_Y + y0, x1 - x0, y1 - y0)
}

/// Where each dialog opens, from the owner window's top left (the templates' places in its
/// client; the shell's About box where the Reference PC opened it).
pub fn origin(kind: &Kind) -> (i32, i32) {
    let client = |x: i32, y: i32| (window::FRAME + (x * 3 + 1) / 2, window::CLIENT_Y_WITH_MENU + (y * 13 + 4) / 8);
    match kind {
        Kind::Welcome => client(10, 26),
        Kind::Options => client(20, 25),
        Kind::Quote => client(25, 50),
        Kind::About { .. } => (33, 73),
        Kind::PlayAgain => (177, 180),
    }
}

pub struct HeartsDialog {
    pub kind: Kind,
    era: Era,
    /// The edit boxes: the person's name (Welcome) or the three computer players' (Options).
    pub fields: Vec<String>,
    pub speed: Speed,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    /// "Do you want to play again?"'s box width (`layout`): at least 185 (Bevel95's PROVISIONAL box,
    /// never measured on a Reference PC), wider as its words need in the look's letters, as a message
    /// box grows with its text (2026-12-09: the words were cut in every look, "play agai" under XP).
    play_again_w: i32,
}

/// The play-again question's words, and its box: the picture at (14, 33), the words at (62, 42) (XP's
/// message box 3 further right and 1 lower, as `paint_app::question`), Yes and No 75 x 23 at y 82.
const PLAY_AGAIN: &str = "Do you want to play again?";
const PLAY_AGAIN_W: i32 = 185;
/// The margin right of the words when the box must grow, as the shared question box sizes itself
/// (`paint_app::question`'s RIGHT, the same in every look).
const PLAY_AGAIN_RIGHT: i32 = 12;

impl HeartsDialog {
    pub fn welcome(era: Era, name: &str) -> HeartsDialog {
        Self::new(Kind::Welcome, era, vec![name.to_string()], Speed::Normal, Part::Field(0))
    }

    pub fn options(era: Era, speed: Speed, names: &[String; 3]) -> HeartsDialog {
        Self::new(Kind::Options, era, names.to_vec(), speed, Part::Ok)
    }

    pub fn quote(era: Era) -> HeartsDialog {
        Self::new(Kind::Quote, era, Vec::new(), Speed::Normal, Part::Ok)
    }

    pub fn play_again(era: Era) -> HeartsDialog {
        Self::new(Kind::PlayAgain, era, Vec::new(), Speed::Normal, Part::Ok)
    }

    pub fn about(era: Era, kib: Option<u64>) -> HeartsDialog {
        Self::new(Kind::About { memory: shell_about::memory_text(kib) }, era, Vec::new(), Speed::Normal, Part::Ok)
    }

    fn new(kind: Kind, era: Era, fields: Vec<String>, speed: Speed, focus: Part) -> HeartsDialog {
        HeartsDialog { kind, era, fields, speed, focus, pressed: None, active: true, keys: era.always_shows_keys(), play_again_w: PLAY_AGAIN_W }
    }

    fn field_rect(&self, i: usize) -> Option<Rect> {
        match self.kind {
            Kind::Welcome if i == 0 => Some(px(95, 25, 65, 12)),
            Kind::Options if i < 3 => Some(px(10, 84 + 17 * i as i32, 50, 14)),
            _ => None,
        }
    }

    fn radios(&self) -> &'static [Radio] {
        match self.kind {
            Kind::Welcome => &[
                ((20, 60, 131, 12), "I want to &connect to another game."),
                ((20, 75, 131, 12), "I want to be &dealer."),
            ],
            Kind::Options => &[((10, 18, 85, 10), "&Slow"), ((10, 32, 85, 10), "&Normal"), ((10, 46, 85, 10), "&Fast")],
            _ => &[],
        }
    }

    fn radio_on(&self, i: usize) -> bool {
        self.kind == Kind::Options
            && i == [Speed::Slow, Speed::Normal, Speed::Fast].iter().position(|&s| s == self.speed).unwrap_or(1)
    }

    fn radio_enabled(&self) -> bool {
        self.kind == Kind::Options
    }

    fn buttons(&self) -> Vec<(Part, Rect, &'static str)> {
        match self.kind {
            Kind::Welcome => vec![(Part::Ok, px(176, 7, 50, 14), "OK"), (Part::Cancel, px(176, 24, 50, 14), "Quit")],
            Kind::Options => vec![(Part::Ok, px(124, 9, 50, 14), "OK"), (Part::Cancel, px(124, 26, 50, 14), "Cancel")],
            Kind::Quote => vec![(Part::Ok, px(76, 52, 50, 14), "OK")],
            Kind::About { .. } => vec![(Part::Ok, shell_about::button(self.era), "OK")],
            Kind::PlayAgain => {
                // In the middle of the box, as a message box places them (14 from the left in 185).
                let x = (self.play_again_w - (2 * 75 + 6)) / 2;
                vec![(Part::Ok, Rect::new(x, 82, 75, 23), "&Yes"), (Part::Cancel, Rect::new(x + 81, 82, 75, 23), "&No")]
            }
        }
    }

    fn default_button(&self) -> Part {
        if self.focus == Part::Cancel { Part::Cancel } else { Part::Ok }
    }
}

impl Form for HeartsDialog {
    type Part = Part;

    fn title(&self) -> &str {
        match self.kind {
            Kind::Welcome => "The Microsoft Hearts Network",
            Kind::Options => "Hearts Options",
            Kind::Quote => "Quote for The Microsoft Hearts Network",
            Kind::About { .. } => "About Hearts Network",
            Kind::PlayAgain => "Hearts Network",
        }
    }

    fn size(&self) -> (i32, i32) {
        let (w, h) = match self.kind {
            Kind::Welcome => (235, 105),
            Kind::Options => (180, 148),
            Kind::Quote => (165, 73),
            Kind::About { .. } => return shell_about::size(self.era),
            Kind::PlayAgain => return (self.play_again_w, 119),
        };
        let r = px(0, 0, w, h);
        (r.w + 2 * window::FRAME, r.h + window::CLIENT_Y + window::FRAME)
    }

    fn layout(&mut self, fonts: &Fonts) {
        // The box grows with its words, as a message box does (`paint_app::question`'s rule), never
        // narrower than 185.
        let need = 62 + fonts.regular.measure(PLAY_AGAIN) + PLAY_AGAIN_RIGHT;
        self.play_again_w = if need > PLAY_AGAIN_W { need } else { PLAY_AGAIN_W };
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let close = ButtonLook {
            button: TitleButton::Close,
            rect: window::title_button_rect(self.size().0, TitleButton::Close),
            pressed: self.pressed == Some(Part::Close),
            enabled: true,
        };
        window::paint_frame(
            fb,
            theme,
            fonts,
            &Frame { era: self.era, title: self.title(), active: self.active, icon: None, buttons: &[close] },
        );
        let font = fonts.regular;
        let text = |fb: &mut Framebuffer, r: Rect, s: &str| font.draw(fb, r.x, r.y, s, c.text);
        match &self.kind {
            Kind::Welcome => {
                text(fb, px(15, 12, 165, 8), "Welcome to the Microsoft Hearts Network.");
                text(fb, px(15, 27, 70, 8), "What is your name?");
                crate::properties::group_box(fb, c, font, px(15, 45, 145, 50), "How do you want to play?", self.keys);
            }
            Kind::Options => {
                crate::properties::group_box(fb, c, font, px(5, 5, 100, 57), "Animation speed", self.keys);
                crate::properties::group_box(fb, c, font, px(5, 69, 100, 71), "&Computer player names", self.keys);
            }
            Kind::Quote => {
                fb.draw_icon(&super::art::icon(self.era, 32), px(15, 10, 0, 0).x, px(15, 10, 0, 0).y);
                for (y, line) in [
                    (5, "I come not, friends, to steal away"),
                    (13, "your hearts..."),
                    (30, "- Julius Caesar, Act III, scene ii"),
                ] {
                    let r = px(50, y, 104, 8);
                    let w = font.measure(line);
                    font.draw(fb, r.x + (r.w - w) / 2, r.y, line, c.text);
                }
            }
            Kind::PlayAgain => {
                // XP's own under the XP style, as Solitaire's (XP's Hearts asks with the same box).
                if theme.colors.luna {
                    fb.draw_icon(&crate::luna_controls::message_icon(crate::luna_controls::MessageIcon::Warning), 14, 33);
                } else {
                    fb.draw_icon(&crate::icons::WARNING.icon(), 14, 33);
                }
                // XP's message box puts its words 3 further right and 1 lower (`paint_app::question`).
                let (dx, dy) = if theme.colors.luna { (3, 1) } else { (0, 0) };
                font.draw(fb, 62 + dx, 42 + dy, PLAY_AGAIN, c.text);
            }
            Kind::About { memory } => shell_about::paint(
                fb,
                self.era,
                theme,
                font,
                shell_about::App { name: "Hearts Network", credit: "", icon: &super::art::icon(self.era, 32), memory },
            ),
        }
        for (i, &((x, y, w, h), label)) in self.radios().iter().enumerate() {
            let r = px(x, y, w, h);
            let (rx, ry) = (r.x, r.y + (r.h - 12) / 2);
            let enabled = self.radio_enabled();
            let on = self.radio_on(i);
            let rows: &[&str] = if crate::dialog::luna_option(fb, c, rx, ry, on, false, enabled) {
                &[]
            } else if on {
                crate::dialog::OPTION_ON
            } else {
                crate::dialog::OPTION_OFF
            };
            crate::dialog::art(fb, rows, rx, ry, |b| match b {
                b'g' => Some(c.shadow),
                b'#' => Some(c.dark_shadow),
                b'W' => Some(if enabled && self.pressed != Some(Part::Radio(i)) { c.highlight } else { c.face }),
                b'l' => Some(c.light),
                _ => None,
            });
            if on {
                let dot = if enabled { c.text } else { c.shadow };
                fb.fill(Rect::new(rx + 4, ry + 5, 4, 2), dot);
                fb.fill(Rect::new(rx + 5, ry + 4, 2, 4), dot);
            }
            let tx = crate::dialog::luna_label_x(c, r.x, true, r.x + 17);
            let ty = r.y + (r.h - font.height) / 2;
            if enabled {
                font.draw_label(fb, (tx, ty), label, i32::MAX, c.text, self.keys);
            } else {
                crate::dialog::grayed_label(fb, font, c, (tx, ty), label, self.keys);
            }
            if self.focus == Part::Radio(i) && self.active {
                let w = font.measure_label(label);
                crate::dialog::focus_dots(
                    fb,
                    Rect::new(tx - 2, ty - 1, w + 4, font.height + 2),
                    (tx - 2, ty - 1),
                    c.text,
                );
            }
        }
        for i in 0..self.fields.len() {
            let Some(f) = self.field_rect(i) else { continue };
            let inside = crate::dialog::well(fb, f, c);
            let tx = inside.x + 2;
            let ty = inside.y + (inside.h - font.height) / 2;
            font.draw(fb, tx, ty, &self.fields[i], c.text);
            if self.focus == Part::Field(i) && self.active {
                fb.vline(tx + font.measure(&self.fields[i]), ty, font.height, c.text);
            }
        }
        let default = self.default_button();
        for (part, r, label) in self.buttons() {
            crate::dialog::push_button(
                fb,
                theme,
                font,
                r,
                label,
                part == default,
                self.pressed == Some(part),
                self.focus == part && self.active,
                true,
                self.keys,
            );
        }
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        match part {
            Part::Close => Some(window::title_button_rect(self.size().0, TitleButton::Close)),
            Part::Field(i) => self.field_rect(i),
            Part::Radio(i) => self.radios().get(i).map(|&((x, y, w, h), _)| px(x, y, w, h)),
            _ => self.buttons().into_iter().find(|b| b.0 == part).map(|b| b.1),
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        let mut parts: Vec<Part> = self.buttons().into_iter().map(|b| b.0).collect();
        parts.push(Part::Close);
        parts.extend((0..self.radios().len()).map(Part::Radio));
        parts.extend((0..self.fields.len()).map(Part::Field));
        parts.into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn enabled(&self, part: Part) -> bool {
        !matches!(part, Part::Radio(_)) || self.radio_enabled()
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        if self.enabled(part) && part != Part::Close {
            self.focus = part;
        }
    }

    fn tab_stops(&self) -> Vec<Part> {
        let mut v = Vec::new();
        if self.kind == Kind::Options {
            v.push(Part::Radio(self.radios().iter().enumerate().position(|(i, _)| self.radio_on(i)).unwrap_or(1)));
        }
        v.extend((0..self.fields.len()).map(Part::Field));
        v.extend(self.buttons().into_iter().map(|b| b.0));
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
        self.default_button()
    }

    fn escape(&self) -> Part {
        if matches!(self.kind, Kind::Welcome | Kind::Options | Kind::PlayAgain) { Part::Cancel } else { Part::Ok }
    }

    fn key(&mut self, key: Key, _: Mods) -> Option<Vec<Effect<Part>>> {
        if let Part::Field(i) = self.focus {
            if key == Key::Other(0x08) {
                self.fields[i].pop();
                return Some(Vec::new());
            }
            return None;
        }
        let Part::Radio(i) = self.focus else { return None };
        let n = self.radios().len();
        let next = match key {
            Key::Down | Key::Right => (i + 1) % n,
            Key::Up | Key::Left => (i + n - 1) % n,
            _ => return None,
        };
        self.speed = [Speed::Slow, Speed::Normal, Speed::Fast][next];
        self.focus = Part::Radio(next);
        Some(Vec::new())
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let up = ch.to_ascii_uppercase();
        let matches = |label: &str| {
            let (text, key) = crate::text::split_access_key(label);
            key.and_then(|k| text.chars().nth(k)).is_some_and(|c| c.to_ascii_uppercase() == up)
        };
        if self.radio_enabled()
            && let Some(i) = self.radios().iter().position(|r| matches(r.1))
        {
            self.speed = [Speed::Slow, Speed::Normal, Speed::Fast][i];
            self.focus = Part::Radio(i);
            return Vec::new();
        }
        if self.kind == Kind::Options && up == 'C' {
            self.focus = Part::Field(0);
            return Vec::new();
        }
        if let Some((part, _, _)) = self.buttons().into_iter().find(|b| matches(b.2)) {
            return vec![Effect::Activate(part)];
        }
        Vec::new()
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if let Part::Field(i) = self.focus {
            if !ch.is_control() && self.fields[i].chars().count() < NAME_LIMIT {
                self.fields[i].push(ch);
            }
            return Vec::new();
        }
        self.access(ch)
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::Radio(_) | Part::Field(_) => Vec::new(),
            p => vec![Effect::Activate(p)],
        }
    }

    fn press(&mut self, part: Option<Part>, _: i32, _: i32) -> Press<Part> {
        let Some(part) = part else { return Press::Nothing };
        match part {
            Part::Radio(i) => {
                if self.radio_enabled() {
                    self.speed = [Speed::Slow, Speed::Normal, Speed::Fast][i];
                    self.focus = Part::Radio(i);
                }
                Press::Done
            }
            Part::Field(i) => {
                self.focus = Part::Field(i);
                Press::Done
            }
            _ => {
                self.set_focus(part);
                Press::Hold(part)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialogs_are_as_big_as_their_templates() {
        // 98's captures: the start dialog 358 wide, Options at (33, 84).
        assert_eq!(HeartsDialog::welcome(Era::Win98, "").size().0, 359);
        assert_eq!(origin(&Kind::Options), (33, 82));
        let mut d = HeartsDialog::welcome(Era::Win98, "");
        for ch in "Player".chars() {
            d.typed(ch);
        }
        assert_eq!(d.fields[0], "Player");
        assert!(!d.enabled(Part::Radio(0)), "the network choices are grayed");
        let mut o =
            HeartsDialog::options(Era::Win95, Speed::Normal, &["Pauline".into(), "Michele".into(), "Ben".into()]);
        o.access('f');
        assert_eq!(o.speed, Speed::Fast);
    }

    /// 2026-12-09: the question's last word was cut: "play agai" under the XP style, and in 95's and
    /// 98's MS Sans Serif too (its words are 129 wide, from 62 in a box of 185). The box grows with
    /// its words as the shared question box does, its buttons in the middle; the words (XP's 3
    /// further right) always end inside it.
    #[test]
    fn the_play_again_question_fits_its_words() {
        use crate::text::Font;
        let ms = Font::parse(include_str!("../../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let tahoma = Font::parse(include_str!("../../tests/fixtures/tahoma-11px.font")).unwrap();
        for (era, font) in [(Era::Win95, &ms), (Era::Win98, &ms), (Era::Win2000, &tahoma)] {
            let mut d = HeartsDialog::play_again(era);
            assert_eq!(d.size().0, 185, "before its layout");
            d.layout(&Fonts { regular: font, bold: font });
            let (w, h) = d.size();
            let words_end = 62 + 3 + font.measure(PLAY_AGAIN);
            assert!(words_end < w - window::FRAME, "{era:?}: the words end at {words_end}, the box is {w}");
            assert_eq!(h, 119);
            let b = d.buttons();
            let (left, right) = (b[0].1.x, w - (b[1].1.x + b[1].1.w));
            assert!((left - right).abs() <= 1, "{era:?}: the buttons in the middle ({left}, {right})");
            println!("{era:?}: box {w}, words {}", font.measure(PLAY_AGAIN));
        }
    }
}
