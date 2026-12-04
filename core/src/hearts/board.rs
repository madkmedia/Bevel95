//! The card table: painting the deal, the trick and the point piles into
//! the play area, at the geometry measured from the original (client
//! 534x411, felt rows 0..380; the 98 SE capture, which wins over the
//! earlier wine numbers). Every origin below cites its capture.
//!
//! The chrome around the felt (title bar, menu bar, status line) is drawn
//! by the form with the window primitives, the way the other programs do.

use crate::fb::{Framebuffer, Rect};
use crate::hearts::art;
use crate::hearts::game::{Card, PassDir, HUMAN};
use crate::text::Fonts;

/// The felt colour, measured from the original's table.
pub const FELT: u32 = 0xFF00_7F00;

/// Where each seat's hand begins (slot 0, the fully visible card), bitmap
/// top-left corners, measured from captures of the original.
// Felt-relative (the felt is the client's rows 0..380, the 98 SE
// capture): the south hand's bottom sits one row above the felt's last
// row (the 98 capture: the hand's outline at the felt's end), the west
// and east stacks are centred on the felt's height, the north row a
// card's height down.
pub const HAND_ORIGIN: [(i32, i32); 4] =
    [(141, 283), (11, 50), (141, 3), (452, 50)];

/// Which seats lay their hand out along a row (north) and which down a
/// column (west and east).
pub fn hand_is_row(seat: usize) -> bool {
    seat == 2
}

/// The trick slot of each seat, measured bitmap top-left corners.
pub const TRICK_ORIGIN: [(i32, i32); 4] =
    [(227, 181), (202, 146), (237, 121), (262, 156)];

/// The player-name labels beside the stacks, measured ink positions
/// (top-left of the text; the 98 SE capture's own spots).
pub const LABEL_ORIGIN: [(i32, i32); 4] = [(113, 365), (14, 39), (401, 9), (396, 331)];

/// The pass button, measured: 105x28 at (215, 216) — x centred on the
/// felt, the bottom 137 above the status panel (the 98 SE capture).
pub const PASS_BUTTON: Rect = Rect { x: 215, y: 216, w: 105, h: 28 };

/// A snapshot of what the table shows. The form builds it each frame from
/// its own state, so the painter stays free of input concerns.
pub struct Table<'a> {
    /// the four hands in their fixed slots: south (the person), west,
    /// north, east.
    pub hands: &'a [[Option<Card>; 13]; 4],
    /// the trick in play.
    pub trick: &'a crate::hearts::game::Trick,
    /// the point piles, shown face-up between hands.
    pub piles: &'a [Vec<Card>; 4],
    /// the pass phase: selection raise, the button and the pass-out dots.
    pub phase: TablePhase<'a>,
    /// the pass direction, for the button's label.
    pub pass_dir: PassDir,
    /// the three cards the person is receiving, raised until the OK.
    pub incoming: &'a [Card],
    /// the player names beside the stacks.
    pub names: &'a [String; 4],
    /// the dot marks beside each opponent's stack (one per card their
    /// player will pass away), as board coordinates.
    pub dots: &'a [(usize, (i32, i32))],
}

pub enum TablePhase<'a> {
    /// dealing: the hands show, nothing else.
    Dealing,
    /// picking three cards to pass; `selection` marks the picked slots.
    PassSelect { selection: &'a [bool] },
    /// the passed cards landed; the incoming three are raised until the OK.
    PassAccept,
    /// tricks are being played.
    Play,
    /// the hand is over: the point piles lie face-up at the seats.
    HandEnd,
    /// the welcome dialog stands: bare felt, no seat names, no cards.
    Welcome,
}

impl<'a> Table<'a> {
    /// Paint the felt and everything on it into `fb`, which covers the
    /// whole client; the play area starts under the menu bar.
    pub fn paint(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        self.paint_offset(fb, fonts, 0, 0);
    }

    /// The same table, with every coordinate shifted by (ox, oy) — the
    /// window's menu bar sits above the measured client.
    pub fn paint_offset(&self, fb: &mut Framebuffer, fonts: &Fonts, ox: i32, oy: i32) {
        if ox != 0 || oy != 0 {
            // paint into a local client-sized picture, then blit it in place
            let mut client = Framebuffer::new(534, 411, FELT);
            self.paint(&mut client, fonts);
            fb.blit(&client, ox, oy);
            return;
        }
        // the felt fills the play area (rows 0..380); the form's chrome
        // has drawn the menu bar above and the status line below.
        for y in 0..381 {
            for x in 0..fb.width.min(534) {
                fb.set(x, y, FELT);
            }
        }
        // opponent hands: fixed slots, a 15-pixel stride, a played card
        // leaves a permanent gap, and slot 0 is drawn last so it lands on
        // top, fully visible at the origin end (measured).
        for (seat, &(ox, oy)) in HAND_ORIGIN.iter().enumerate().skip(1) {
            for slot in (0..13).rev() {
                if self.hands[seat][slot].is_none() {
                    continue;
                }
                let (x, y) = if hand_is_row(seat) {
                    (ox + slot as i32 * 15, oy)
                } else {
                    (ox, oy + slot as i32 * 15)
                };
                art::back(fb, x, y);
            }
        }
        // the person's hand: sorted into suits, cards raised when picked
        // for the pass or received, played cards leaving their slots.
        let (hx, hy) = HAND_ORIGIN[HUMAN];
        let mut column = 0i32;
        for slot in 0..13usize {
            let Some(c) = self.hands[HUMAN][slot] else { continue };
            let x = hx + column * 15;
            column += 1;
            let mut y = hy;
            let picked = match &self.phase {
                TablePhase::PassSelect { selection } => {
                    selection.get(slot.min(selection.len().saturating_sub(1))).copied().unwrap_or(false)
                }
                _ => false,
            };
            let incoming = matches!(self.phase, TablePhase::PassAccept) && self.incoming.contains(&c);
            if picked || incoming {
                y -= 20;
            }
            // Picked cards only rise; the original's hand shows no inverted
            // blit on them (the 98 capture: no highlight, no shadow).
            art::face(fb, x, y, c, false);
        }
        // the trick: cards pop onto their fixed slots in play order, later
        // plays on top (the original shows no slide, measured). At hand end
        // the table clears and only the piles show.
        for (c, seat) in self.trick.plays.iter().filter(|_| !matches!(self.phase, TablePhase::HandEnd)) {
            let (tx, ty) = TRICK_ORIGIN[*seat];
            art::face(fb, tx, ty, *c, false);
        }
        // the pass button, shown while picking and accepting.
        if matches!(self.phase, TablePhase::PassSelect { .. } | TablePhase::PassAccept) {
            let label = match self.phase {
                TablePhase::PassSelect { .. } => pass_label(self.pass_dir),
                _ => "OK",
            };
            let (bx, by, bw) = (PASS_BUTTON.x, PASS_BUTTON.y, PASS_BUTTON.w);
            fb.fill(PASS_BUTTON, 0xFFFFFFFF);
            fb.frame(PASS_BUTTON, 0xFFAEAEAE, 0xFFAEAEAE);
            // the label sits centred; grey while the button cannot be used
            let usable = match self.phase {
                TablePhase::PassSelect { selection } => selection.iter().filter(|s| **s).count() >= 3,
                TablePhase::PassAccept => true,
                _ => false,
            };
            let color = if usable { 0xFF000000 } else { 0xFFA6A6A6 };
            let w = fonts.regular.measure(label);
            fonts.regular.draw(fb, bx + (bw - w) / 2, by + 6, label, color);
        }
        // the pass-out dots: three 2x2 white markers beside each opponent's
        // stack, one on each card their player will pass away.
        if matches!(self.phase, TablePhase::PassSelect { .. }) {
            for (_, (x, y)) in self.dots {
                fb.fill(Rect { x: *x, y: *y, w: 2, h: 2 }, 0xFFFFFFFF);
            }
        }
        // the names beside the stacks: bold, at the measured ink positions
        // minus the three rows the cap sits below the font cell's top. The
        // welcome's bare felt shows none of them (the wine capture).
        if !matches!(self.phase, TablePhase::Welcome) {
            for (seat, &(x, y)) in LABEL_ORIGIN.iter().enumerate() {
                fonts.bold.draw(fb, x, y - 3, &self.names[seat], 0xFF000000);
            }
        }
        // the piles, shown face-up between hands: the pile's own card count
        // at a 15-pixel stride, drawn forward so the newest card is fully
        // visible at the far end, the whole row or column centred on the
        // seat's hand span.
        if matches!(self.phase, TablePhase::HandEnd) {
            for (seat, pile) in self.piles.iter().enumerate() {
                if pile.is_empty() {
                    continue;
                }
                let n = pile.len() as i32;
                let stride = 15i32;
                if hand_is_row(seat) {
                    let width = (n - 1) * stride + art::WIDTH;
                    let x0 = (534 - width + 1) / 2;
                    let y = HAND_ORIGIN[seat].1;
                    for (i, c) in pile.iter().enumerate() {
                        art::face(fb, x0 + i as i32 * stride, y, *c, false);
                    }
                } else {
                    let height = (n - 1) * stride + art::HEIGHT;
                    let y0 = 83 + (12 * stride + art::HEIGHT - height + 1) / 2;
                    let x = HAND_ORIGIN[seat].0;
                    for (i, c) in pile.iter().enumerate() {
                        art::face(fb, x, y0 + i as i32 * stride, *c, false);
                    }
                }
            }
        }
    }
}

/// Strings 405-408; a hold hand shows no pass at all.
fn pass_label(dir: PassDir) -> &'static str {
    match dir {
        PassDir::Left => "Pass Left",
        PassDir::Right => "Pass Right",
        PassDir::Across => "Pass Across",
        PassDir::Hold => "",
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::hearts::game::{from_value, Trick};
    use crate::theme::theme;
    use crate::text::stored;

    #[test]
    fn the_felt_and_a_card_land_at_the_measured_spots() {
        let hands: [[Option<Card>; 13]; 4] = {
            let mut hands = std::array::from_fn(|_| std::array::from_fn(|_| None));
            // the person's own ace of hearts sorts into the hearts run
            hands[HUMAN][0] = Some(from_value(2)); // two of hearts
            hands[2][0] = Some(from_value(53)); // any back at north's slot 0
            hands
        };
        let trick = Trick::new(0, true);
        let piles: [Vec<Card>; 4] = [vec![], vec![], vec![], vec![]];
        let incoming = vec![];
        let names = ["Matt".into(), "Pauline".into(), "Michele".into(), "Ben".into()];
        let dots = vec![];
        let table = Table {
            hands: &hands,
            trick: &trick,
            piles: &piles,
            phase: TablePhase::Play,
            incoming: &incoming,
            names: &names,
            dots: &dots,
            pass_dir: PassDir::Left,
        };
        let mut fb = Framebuffer::new(534, 448, 0xFF00FF00);
        let era = crate::theme::Era::Win98;
        let regular = stored("MS Sans Serif", 11, false).unwrap();
        let bold = stored("MS Sans Serif", 11, true).unwrap();
        let fonts = Fonts { regular: &regular, bold: &bold };
        let _ = theme(era);
        table.paint(&mut fb, &fonts);
        // felt at the play area's first row
        assert_eq!(fb.get(267, 0), FELT);
        // the dealt hand packs from the left: with one card it sits in
        // slot 0; the paper left of the ace's pip is white, the pip red
        assert_eq!(fb.get(141 + 3, 283 + 47), 0xFFFFFFFF);
        assert_eq!(fb.get(141 + 34, 283 + 47), 0xFFFF0000);
        // north's back: the weave's white border frame at the stack origin
        assert_ne!(fb.get(141 + 1, 3 + 1), FELT);
    }
}

#[cfg(test)]
mod preview {
    use super::*;
    use crate::hearts::game::{deal_hands, PassDir, Trick};
    use crate::text::stored;

    #[test]
    #[ignore]
    fn paint_a_dealt_table_to_a_file() {
        let hands = deal_hands(9, 0);
        let trick = Trick::new(0, true);
        let piles: [Vec<Card>; 4] = [vec![], vec![], vec![], vec![]];
        let incoming = vec![];
        let names = ["Matt".into(), "Pauline".into(), "Michele".into(), "Ben".into()];
        let dots = vec![];
        let selection = vec![false; 13];
        let table = Table {
            hands: &hands,
            trick: &trick,
            piles: &piles,
            phase: TablePhase::PassSelect { selection: &selection },
            incoming: &incoming,
            names: &names,
            dots: &dots,
            pass_dir: PassDir::Left,
        };
        let mut fb = Framebuffer::new(534, 411, FELT);
        let regular = stored("MS Sans Serif", 11, false).unwrap();
        let bold = stored("MS Sans Serif", 11, true).unwrap();
        table.paint(&mut fb, &crate::text::Fonts { regular: &regular, bold: &bold });
        // write a PPM (no image crate here), then convert outside
        let mut ppm = "P6\n534 411\n255\n".to_string().into_bytes();
        for y in 0..411i32 {
            for x in 0..534i32 {
                let p = fb.get(x, y);
                ppm.push((p >> 16) as u8);
                ppm.push((p >> 8) as u8);
                ppm.push(p as u8);
            }
        }
        std::fs::write("/tmp/opencode/hearts-core-table.ppm", ppm).unwrap();
    }
}
