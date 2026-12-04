//! The score sheet's crossed-out rows: the strike crosses the digits'
//! middle ink row, as the wine capture of the original shows (its digit
//! ink rows 21..28 with the strike on 25, the fifth of eight), and the
//! last row stands plain.

use bevel_core::fb::Framebuffer;
use bevel_core::hearts::sheet::ScoreSheet;
use bevel_core::kit::Form;
use bevel_core::text::{Fonts, stored};

const FACE: u32 = 0xFFF5F5F5;

fn rendered() -> Framebuffer {
    let regular = stored("MS Sans Serif", 11, false).unwrap();
    let bold = stored("MS Sans Serif", 11, true).unwrap();
    let fonts = Fonts { regular: &regular, bold: &bold };
    let mut sheet = ScoreSheet::new(
        bevel_core::theme::Era::Win98,
        ["Matt".into(), "Pauline".into(), "Michele".into(), "Ben".into()],
        // three hands of running totals, as the wine capture's sheet has
        vec![[0, 21, 1, 4], [6, 24, 5, 17], [9, 24, 25, 20]],
        false,
    );
    sheet.layout(&fonts);
    let (w, h) = sheet.size();
    let mut fb = Framebuffer::new(w, h, FACE);
    let theme = bevel_core::theme::theme(sheet.era);
    Form::paint(&sheet, &mut fb, &theme, &fonts);
    fb
}

/// Ink pixel count of Matt's column (x 10..70) on a row.
fn ink(fb: &Framebuffer, y: i32) -> usize {
    (10..70).filter(|&x| fb.get(x, y) != FACE).count()
}

#[test]
fn the_strike_crosses_the_digits_middle() {
    let fb = rendered();
    // Matt's first score ("0", struck): its draw y is CLIENT_Y + 21 = 43,
    // the digit's ink runs 45..=53, and the widest row — the strike — is
    // the digits' middle, 49.
    let strike = (45..=53).max_by_key(|&y| ink(&fb, y)).unwrap();
    assert_eq!(strike, 49, "the strike must cross the digits' middle ink row");
    assert!(ink(&fb, strike) >= 6, "the strike is a full-width line");
}

#[test]
fn the_current_row_stands_plain() {
    let fb = rendered();
    // Matt's last row ("9", the current total): no row of it carries a
    // full-width line.
    let widest = (71..=79).map(|y| ink(&fb, y)).max().unwrap();
    assert!(widest < 6, "the last row must not be struck");
}
