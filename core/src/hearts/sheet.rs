//! The score sheet: the running totals per hand, one row of four columns,
//! shown by the Score command and by the game's end. Laid out from captures
//! of the original: a 357x182 window, bold names centred on 71-pixel
//! columns starting at 36, one 13-pixel row per played hand, the leader's
//! name in blue while the game runs, the winner's whole column dark red
//! with the heart icon once someone reaches 100.

use crate::fb::{Framebuffer, Rect};
use crate::hearts::game::NUM_PLAYERS;
pub const HUMAN_PLACE: usize = 0;
use crate::theme::Era;
use crate::window::{self, Frame, TitleButton};

use crate::dialog::push_button;
use crate::text::Fonts;

/// The sheet's client is the measured 357x182; the window carries the
/// frame and caption around it, as every kit window paints its own.
pub const SIZE: (i32, i32) = (357 + 2 * window::FRAME, 182 + window::CLIENT_Y + window::FRAME);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ok,
}

pub struct ScoreSheet {
    pub era: Era,
    /// The names in deal order: the person, then west, north, east.
    pub names: [String; 4],
    /// The running totals after each played hand, oldest first (last twelve).
    pub rows: Vec<[i32; 4]>,
    /// True at the game's end: the winner's column draws dark red with the
    /// heart icon, and the title carries the result.
    pub game_over: bool,
    pub won: bool,
    pressed: Option<Part>,
}

impl ScoreSheet {
    pub fn new(
        era: Era,
        names: [String; 4],
        rows: Vec<[i32; 4]>,
        game_over: bool,
    ) -> Self {
        let won = game_over
            && then_won(&rows)
            .unwrap_or(false);
        ScoreSheet { era, names, rows, game_over, won, pressed: None }
    }

    /// The person's own standing, as the sheet's title carries it.
    pub fn standing(&self) -> &'static str {
        let Some(last) = self.rows.last() else { return "Score Sheet" };
        let rank = place_of(last[0], last);
        match rank {
            0 => "First Place",
            1 => "Second Place",
            2 => "Third Place",
            _ => "Last Place",
        }
    }

    /// The leader while the game runs: the lowest total, seat order
    /// breaking ties (the wine capture shows one blue column).
    fn leader_column(&self) -> Option<usize> {
        let last = self.rows.last()?;
        let mut best = 0usize;
        for i in 1..NUM_PLAYERS {
            if last[i] < last[best] {
                best = i;
            }
        }
        Some(best)
    }

    fn winner_column(&self) -> Option<usize> {
        if !self.game_over {
            return None;
        }
        let last = self.rows.last()?;
        let mut order: Vec<usize> = (0..NUM_PLAYERS).collect();
        order.sort_by_key(|&i| last[i]);
        Some(order[0])
    }

    fn title(&self) -> String {
        if self.game_over {
            return if self.won { "Game Over -- You Win".into() } else { "Game Over".into() };
        }
        match self.rows.last() {
            Some(_) => format!("Score Sheet -- {}", self.standing()),
            None => "Score Sheet".into(),
        }
    }
}


fn place_of(score: i32, scores: &[i32]) -> usize {
    let mut sorted: Vec<i32> = scores.to_vec();
    sorted.sort();
    sorted.dedup();
    sorted.iter().position(|&s| s == score).unwrap_or(usize::MAX - 1)
}

fn then_won(rows: &[[i32; 4]]) -> Option<bool> {
    let last = rows.last()?;
    let min = last.iter().copied().min()?;
    Some(last[0] == min)
}

impl crate::kit::Form for ScoreSheet {
    type Part = Part;

    fn title(&self) -> &str {
        "Score Sheet"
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
                pressed: self.pressed == Some(Part::Ok),
                enabled: true,
            },
        ];
        let frame = Frame {
            era: self.era,
            title: &self.title(),
            icon: None,
            active: true,
            buttons: &buttons,
        };
        window::paint_frame(fb, theme, fonts, &frame);
        // the client: the light sheet the original shows
        let oy = window::CLIENT_Y;
        let _ = oy;
        fb.fill(
            Rect { x: window::FRAME, y: oy, w: SIZE.0 - 2 * window::FRAME, h: SIZE.1 - oy - window::FRAME },
            0xFFF5F5F5,
        );
        let regular = &fonts.regular;
        let bold = &fonts.bold;
        // the bold names centred on 71-pixel columns starting at 36, one
        // running-total row per played hand at the 13-pixel pitch. The
        // leader's whole column is blue (name, struck rows and all), the
        // winner's dark red at the game's end; every row but the current
        // one is crossed out, as on a paper score pad.
        let winner = self.winner_column();
        let leader = self.leader_column();
        for (i, name) in self.names.iter().enumerate() {
            let cx = 36 + i as i32 * 71;
            let color = if winner == Some(i) {
                0xFF7F0000 // the winner's column in dark red
            } else if !self.game_over && leader == Some(i) {
                0xFF0000FF // the leader's column in blue
            } else {
                0xFF000000
            };
            bold.draw(fb, cx - bold.measure(name) / 2, oy + 8, name, color);
            let last = self.rows.len().saturating_sub(1);
            for (h, row) in self.rows.iter().enumerate() {
                let text = row[i].to_string();
                let tx = cx - regular.measure(&text) / 2;
                let ty = oy + 21 + h as i32 * 13;
                regular.draw(fb, tx, ty, &text, color);
                if h != last {
                    // the previous total crossed out at the digits' middle
                    // (the wine capture: ink rows 21..28, strike on 25;
                    // ours: ink at ty+2..ty+10, middle at ty+6)
                    let w = regular.measure(&text);
                    for x in tx..tx + w {
                        fb.set(x, ty + 6, color);
                    }
                }
            }
        }
        // the heart at the game's end, drawn as always
        if self.game_over {
            draw_heart(fb, 298, oy + 74);
        }
        // OK at (285, 23) in the client
        let ok = Rect { x: 285, y: oy + 23, w: 60, h: 22 };
        push_button(fb, theme, fonts.regular, ok, "OK", true, self.pressed == Some(Part::Ok), false, true, true);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Self::Part> {
        let oy = window::CLIENT_Y;
        let ok = Rect { x: 285, y: oy + 23, w: 60, h: 22 };
        ok.contains(x, y).then_some(Part::Ok)
    }

    fn rect(&self, part: Self::Part) -> Option<Rect> {
        let oy = window::CLIENT_Y;
        (part == Part::Ok).then_some(Rect { x: 285, y: oy + 23, w: 60, h: 22 })
    }

    fn enabled(&self, _part: Self::Part) -> bool {
        true
    }

    fn focus(&self) -> Self::Part {
        Part::Ok
    }

    fn set_focus(&mut self, _part: Self::Part) {}

    fn tab_stops(&self) -> Vec<Self::Part> {
        vec![Part::Ok]
    }

    fn set_pressed(&mut self, part: Option<Self::Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {}

    fn enter(&self) -> Self::Part {
        Part::Ok
    }

    fn escape(&self) -> Self::Part {
        Part::Ok
    }

    fn key(&mut self, key: crate::kit::Key, _mods: crate::kit::Mods) -> Option<Vec<crate::kit::Effect<Self::Part>>> {
        use crate::kit::Key;
        match key {
            Key::Enter | Key::Escape => Some(vec![crate::kit::Effect::Close]),
            _ => None,
        }
    }

    fn space(&mut self) -> Vec<crate::kit::Effect<Self::Part>> {
        vec![crate::kit::Effect::Close]
    }

    fn press(&mut self, part: Option<Self::Part>, _x: i32, _y: i32) -> crate::kit::Press<Self::Part> {
        match part {
            Some(Part::Ok) => crate::kit::Press::Hold(Part::Ok),
            _ => crate::kit::Press::Nothing,
        }
    }

    fn release(&mut self, part: Self::Part) -> Vec<crate::kit::Effect<Self::Part>> {
        if part == Part::Ok {
            return vec![crate::kit::Effect::Close];
        }
        Vec::new()
    }

    fn access(&mut self, _ch: char) -> Vec<crate::kit::Effect<Self::Part>> {
        Vec::new()
    }
}

/// The drawn heart, at the game's end.
fn draw_heart(fb: &mut Framebuffer, x: i32, y: i32) {
    let heart = const { crate::art::rows("hearts/heart", crate::art::ANY).rows };
    for (dy, row) in heart.iter().enumerate() {
        for (dx, cell) in row.bytes().enumerate() {
            if cell == b'#' {
                fb.set(x + dx as i32, y + dy as i32, 0xFFFF0000);
            }
        }
    }
}
