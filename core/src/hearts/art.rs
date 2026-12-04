//! Hearts' card pictures. The faces are the classic deck the Solitaire
//! module recovered from CARDS.DLL (`art/assets/solitaire` — the same
//! bitmaps the 2001 `MSHearts` drew, byte for byte); the back is this
//! project's own red weave, drawn in code after the weave the original
//! shows (its bitmap lives outside the Solitaire twelve, and is not
//! Microsoft's to copy). All drawing lands in the 1x framebuffer.

use crate::art;
use crate::fb::Framebuffer;
use crate::solitaire::game::Suit;
use crate::theme::rgb;

use super::game::Card;

pub const WIDTH: i32 = 71;
pub const HEIGHT: i32 = 96;

// Spot faces: monochrome, each row nine bytes, high bit first. Court cards
// use four bits per pixel, top down, high nibble first, without row padding.
const CARD_BYTES: usize = WIDTH as usize * HEIGHT as usize / 2;
const SPOT_BYTES: usize = 9 * HEIGHT as usize;
const SPOTS: &[u8; 40 * SPOT_BYTES] = art::exactly("solitaire/spots", art::Look::Win95);
const COURT: &[u8; 12 * CARD_BYTES] = art::exactly("solitaire/court", art::Look::Win95);

#[rustfmt::skip]
const COLORS: [u32; 16] = [
    rgb(0x000000), rgb(0x800000), rgb(0x008000), rgb(0x808000),
    rgb(0x000080), rgb(0x800080), rgb(0x008080), rgb(0xC0C0C0),
    rgb(0x808080), rgb(0xFF0000), rgb(0x00FF00), rgb(0xFFFF00),
    rgb(0x0000FF), rgb(0xFF00FF), rgb(0x00FFFF), rgb(0xFFFFFF),
];

fn indexed(data: &[u8], pixel: usize) -> u32 {
    let pair = data[pixel / 2];
    COLORS[usize::from(if pixel.is_multiple_of(2) { pair >> 4 } else { pair & 15 })]
}

/// At native size cdtDraw saves and restores three destination pixels in
/// each corner, so a drawn card's corners are rounded by clipping.
fn draw_card(fb: &mut Framebuffer, x: i32, y: i32, pixel: impl Fn(usize, usize) -> u32) {
    for dy in 0..HEIGHT {
        let inset = (2 - dy.min(HEIGHT - 1 - dy)).max(0);
        for dx in inset..WIDTH - inset {
            fb.set(x + dx, y + dy, pixel(dx as usize, dy as usize));
        }
    }
}

/// Paint a face at its original size. Highlighting uses CARDS.DLL's
/// inverted-face mode.
pub fn face(fb: &mut Framebuffer, x: i32, y: i32, card: Card, selected: bool) {
    let suit = suit_code(card.suit);
    // Hearts' ace is rank 14; the deck's spot bitmaps index it as 1.
    let rank = usize::from(if card.rank == 14 { 1 } else { card.rank });
    if (11..=13).contains(&rank) {
        let start = (suit * 3 + rank - 11) * CARD_BYTES;
        let invert = if selected { 0x00FF_FFFF } else { 0 };
        draw_card(fb, x, y, |dx, dy| indexed(&COURT[start..], dy * WIDTH as usize + dx) ^ invert);
    } else if (1..=10).contains(&rank) {
        let start = (suit * 10 + rank - 1) * SPOT_BYTES;
        let red = card.suit.red();
        // The black pip cards are monochrome GDI bitmaps. During an inverted
        // blit their white bits pick up the DC background (table green)
        // before being inverted.
        let (ink, paper) = match (red, selected) {
            (false, false) => (COLORS[0], COLORS[15]),
            (true, false) => (COLORS[9], COLORS[15]),
            (false, true) => (COLORS[15], rgb(0xFF7FFF)),
            (true, true) => (COLORS[14], COLORS[0]),
        };
        draw_card(fb, x, y, |dx, dy| {
            if SPOTS[start + dy * 9 + dx / 8] & (0x80 >> (dx % 8)) == 0 {
                return paper;
            }
            // Red spot-card resources contain a red outline. A normal cdtDraw
            // repaints it black.
            let edge_x = dx.min(WIDTH as usize - 1 - dx);
            let edge_y = dy.min(HEIGHT as usize - 1 - dy);
            if red && !selected && (edge_x == 0 || edge_y == 0 || (edge_x == 1 && edge_y == 1)) {
                COLORS[0]
            } else {
                ink
            }
        });
    }
}

fn suit_code(suit: Suit) -> usize {
    match suit {
        Suit::Clubs => 0,
        Suit::Diamonds => 1,
        Suit::Hearts => 2,
        Suit::Spades => 3,
    }
}

/// The heart, spade, club and diamond of this project's own drawing, from
/// art's registry ('#' ink): the heart is the app icon and the score
/// sheet's game-over heart, the suits make the four-suits icon of the
/// About and Quote dialogs.
pub(crate) fn heart() -> &'static crate::art::Rows {
    const { crate::art::rows("hearts/heart", crate::art::ANY) }
}

fn suit(suit: Suit) -> &'static crate::art::Rows {
    match suit {
        Suit::Clubs => const { crate::art::rows("hearts/club", crate::art::ANY) },
        Suit::Diamonds => const { crate::art::rows("hearts/diamond", crate::art::ANY) },
        Suit::Hearts => const { crate::art::rows("hearts/heart", crate::art::ANY) },
        Suit::Spades => const { crate::art::rows("hearts/spade", crate::art::ANY) },
    }
}

/// The program icon: the drawn heart, doubled for 32, on a transparent field.
pub fn icon(_era: crate::theme::Era, size: i32) -> crate::fb::Icon {
    let bm = heart().rows;
    // the 32-pixel icon doubles the heart; the 16-pixel one draws it as is
    let double = usize::try_from(size).map(|s| s >= 28).unwrap_or(true);
    let factor = if double { 2 } else { 1 };
    let bw = bm[0].len() * factor;
    let bh = bm.len() * factor;
    let mut pixels = vec![0u32; size as usize * size as usize];
    let x0 = (size as usize - bw) / 2;
    let y0 = (size as usize - bh) / 2;
    for dy in 0..bh {
        for dx in 0..bw {
            if bm[dy / factor].as_bytes()[dx / factor] == b'#' {
                pixels[(y0 + dy) * size as usize + (x0 + dx)] = rgb(0xFF0000);
            }
        }
    }
    crate::fb::Icon { width: size, height: size, pixels }
}

fn draw_suit(pixels: &mut [u32], size: usize, bm: &[&str], color: u32, gx: usize, gy: usize, step: usize) {
    let h = bm.len().div_ceil(step);
    let w = bm[0].len().div_ceil(step);
    for dy in 0..h {
        for dx in 0..w {
            if bm[dy * step].as_bytes()[dx * step] == b'#' {
                pixels[(gy + dy) * size + (gx + dx)] = color;
            }
        }
    }
}

/// The four-suits icon of the About and Quote dialogs: spade and heart
/// above, club and diamond below, on a transparent field. The four suits
/// at full size need 28 rows; a 16-pixel title-bar icon draws them
/// half-scale, as the resource's own small icon is.
pub fn suits_icon(size: i32) -> crate::fb::Icon {
    let size = size as usize;
    let mut pixels = vec![0u32; size * size];
    let black = rgb(0x000000);
    let red = rgb(0xFF0000);
    let small = size < 28;
    let step = if small { 2 } else { 1 };
    let cell = if small { 7 } else { 14 };
    let gap = if small { 1 } else { 2 };
    let g = (size - cell * 2 - gap) / 2;
    draw_suit(&mut pixels, size, suit(Suit::Spades).rows, black, g, g, step);
    draw_suit(&mut pixels, size, suit(Suit::Hearts).rows, red, g + cell + gap, g, step);
    draw_suit(&mut pixels, size, suit(Suit::Clubs).rows, black, g, g + cell + gap, step);
    draw_suit(&mut pixels, size, suit(Suit::Diamonds).rows, red, g + cell + gap, g + cell + gap, step);
    crate::fb::Icon { width: size as i32, height: size as i32, pixels }
}

/// The back: the classic red weave, drawn from a measurement of the
/// original's own — a black outline ring, a three-pixel white border, a
/// two-pixel red margin, a one-pixel white frame line, and inside it the
/// dash weave: white two-pixel dashes stepping two pixels across every
/// second row (45-degree zigzags) on bright red.
pub fn back(fb: &mut Framebuffer, x: i32, y: i32) {
    for dy in 0..HEIGHT {
        let inset = (2 - dy.min(HEIGHT - 1 - dy)).max(0);
        for dx in inset..WIDTH - inset {
            let color = if dy == 0 || dy == HEIGHT - 1 || dx == inset || dx == WIDTH - 1 - inset {
                rgb(0x000000) // outline ring
            } else if !(4..HEIGHT - 4).contains(&dy) || dx < inset + 4 || dx >= WIDTH - inset - 4 {
                rgb(0xFFFFFF) // three-pixel border
            } else if !(6..HEIGHT - 6).contains(&dy) || dx < inset + 6 || dx >= WIDTH - inset - 6 {
                rgb(0xFF0000) // two-pixel red margin
            } else if dy == 6 || dy == HEIGHT - 7 || dx == inset + 6 || dx == WIDTH - inset - 7 {
                rgb(0xFFFFFF) // the field's own frame line
            } else {
                let px = dx;
                let py = dy;
                if py % 2 == 0 && ((px - py).rem_euclid(4) == 3 || (px - py).rem_euclid(4) == 0) {
                    rgb(0xFFFFFF) // the weave dashes
                } else {
                    rgb(0xFF0000)
                }
            };
            fb.set(x + dx, y + dy, color);
        }
    }
}
