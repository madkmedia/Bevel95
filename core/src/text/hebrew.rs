//! Hebrew complements for the interface faces. The English 3.1 and 9x
//! bitmap fonts and the original Vista and 7 Segoe UI lack these letters.
//! The reference sheets keep the advances and use the same baseline as
//! the neighbouring letters. Only empty rows above or below ink differ.
use super::{Font, extra::Extra};
use crate::art::{ANY, Pic, pic};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

// The classic pair also has to work in Setup before bevel95.dat is available.
const CLASSIC: Pic = pic("hebrew/classic", ANY);
const SMOOTH: Pic = pic("letters/hebrew", ANY);

const VISTA: Pic = pic("letters/hebrew-vista", ANY);

thread_local! {
    static VISTA_LINKS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Vista and 7 both link Hebrew into Segoe UI. Even the measured widths
/// differ. Keep Vista selection local to this layout or paint, including
/// shared routines such as the Start menu letters at their final size.
pub(crate) fn vista_links() -> impl Drop {
    struct Previous(bool);
    impl Drop for Previous {
        fn drop(&mut self) {
            VISTA_LINKS.set(self.0);
        }
    }
    Previous(VISTA_LINKS.replace(true))
}

type Bank = BTreeMap<(u8, u8, u8), Sheet>;

struct Sheet {
    bytes: &'static [u8],
    glyphs: OnceLock<Vec<Arc<Extra>>>,
}

/// Per sheet, the family, em in pixels, style and byte count precede the
/// ordinary stored form. Decode only a sheet that is actually used.
fn sheets(mut data: &'static [u8]) -> Bank {
    let mut bank = Bank::new();
    while !data.is_empty() {
        let (&[face, px, style, a, b, c, d], rest) = data.split_first_chunk().expect("Hebrew sheet header");
        let (bytes, next) = rest.split_at(u32::from_le_bytes([a, b, c, d]) as usize);
        let old = bank.insert((face, px, style), Sheet { bytes, glyphs: OnceLock::new() });
        assert!(old.is_none(), "duplicate Hebrew sheet");
        data = next;
    }
    bank
}

impl Sheet {
    fn decode(&self) -> Vec<Arc<Extra>> {
        let mut font = match self.bytes[0] {
            b'C' => Font::from_stored_smooth(self.bytes, "Hebrew"),
            b'G' => Font::from_stored_gray(self.bytes, "Hebrew", false),
            _ => Font::from_stored(self.bytes, "Hebrew", false),
        }
        .expect("Hebrew letters");
        font.levels.resize_with(font.glyphs.len(), Vec::new);
        font.gray.resize_with(font.glyphs.len(), Vec::new);
        font.glyphs
            .into_iter()
            .zip(font.levels)
            .zip(font.gray)
            .map(|((glyph, levels), gray)| Arc::new(Extra { glyph, levels, gray }))
            .collect()
    }
}

static PLAIN: OnceLock<Bank> = OnceLock::new();

impl Font {
    /// The only difference between the two 11 px Tahoma alphabets is
    /// the leftmost pixel of dalet. Its advance is unchanged.
    pub fn with_xp_letters(mut self) -> Self {
        if self.name == "Tahoma"
            && !self.is_smooth()
            && !self.is_gray()
            && self.em_pixels() == 11
            && let Err(i) = self.glyphs.binary_search_by_key(&'ד', |g| g.ch)
        {
            let bank = PLAIN.get_or_init(|| sheets(CLASSIC.bytes()));
            let sheet = &bank[&(b'x', 11, u8::from(self.bold))];
            let glyphs = sheet.glyphs.get_or_init(|| sheet.decode());
            let dalet = glyphs.iter().find(|g| g.glyph.ch == 'ד').expect("XP dalet");
            self.glyphs.insert(i, dalet.glyph.clone());
        }
        self
    }
}

pub(super) fn glyph(font: &Font, ch: char) -> Option<Arc<Extra>> {
    static ANTIALIASED: OnceLock<Bank> = OnceLock::new();
    static VISTA_SEGOE: OnceLock<Bank> = OnceLock::new();
    let style = if font.name.ends_with(" Italic") { 2 } else { u8::from(font.bold || font.name == "System") };
    let px = u8::try_from(font.em_pixels()).ok()?;
    let (bank, family, px) = if font.is_smooth() || font.is_gray() {
        let family = if font.is_gray() {
            b'g'
        } else if font.name.starts_with("Segoe UI") {
            b's'
        } else {
            b'd'
        };
        let bank = if family == b's' && (VISTA_LINKS.get() || crate::aero_controls::vista()) {
            VISTA_SEGOE.get_or_init(|| sheets(VISTA.bytes()))
        } else {
            ANTIALIASED.get_or_init(|| sheets(SMOOTH.bytes()))
        };
        (bank, family, px)
    } else {
        let (family, px) = match font.name.as_str() {
            "MS Sans Serif" => (b'm', px),
            // System's 16 is a cell height with its baseline 13 rows down.
            "System" => (b'm', 13),
            "Tahoma" => (b't', px),
            "Verdana" => (b'v', px),
            _ => return None,
        };
        (PLAIN.get_or_init(|| sheets(CLASSIC.bytes())), family, px)
    };
    let sheet = bank.get(&(family, px, style))?;
    let glyphs = sheet.glyphs.get_or_init(|| sheet.decode());
    let g = &glyphs[glyphs.binary_search_by_key(&ch, |g| g.glyph.ch).ok()?];
    (g.glyph.ink.len() == (font.height * g.glyph.ink_w) as usize).then(|| g.clone())
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn check(font: &Font) {
        for ch in ('א'..='ת').chain(['־', '׳', '״', '₪']) {
            let glyph = font.glyph(ch);
            assert_eq!(glyph.ch, ch, "{} {}", font.name, font.em_pixels());
            assert!(glyph.advance > 0 && glyph.ink.contains(&true));
            assert_eq!(glyph.ink.len(), (font.height * glyph.ink_w) as usize);
        }
    }

    #[test]
    fn the_same_segoe_menu_uses_different_hebrew_links_on_vista_and_seven() {
        let font = segoe(12, false);
        let widths = || font.advances("אבגדהוזחטיכלמנסעפצקרשת");
        let seven = widths();
        {
            let _vista = super::vista_links();
            assert_ne!(widths(), seven);
            for q in 4..=16 {
                check(segoe(q * 3, false));
                check(segoe(q * 3, true));
                check(segoe_bold(q * 3));
                check(segoe_search_heading((q * 15 + 2) / 4));
            }
        }
        assert_eq!(widths(), seven);
    }

    #[test]
    fn dalet_has_the_measured_difference_and_the_same_advance_on_xp() {
        for bold in [false, true] {
            let base = stored("Tahoma", 11, bold).unwrap();
            let xp = base.clone().with_xp_letters();
            assert_ne!(base.glyph('ד'), xp.glyph('ד'));
            assert_eq!(base.measure("ד"), xp.measure("ד"));
        }
    }

    #[test]
    fn the_interface_can_draw_hebrew_without_asking_the_computer() {
        for (face, em, bold) in stored_list() {
            if !matches!(face, "Fixedsys" | "Lucida Console") {
                check(&stored(face, em, bold).unwrap());
            }
        }
        check(xp_caption());
        check(xp_user_name());
        check(segoe_caption());
        for q in 4..=16 {
            let scale = crate::scale::Scale::from_quarters(q);
            check(segoe(q * 3, false));
            check(segoe(q * 3, true));
            check(segoe_bold(q * 3));
            check(segoe_search_heading((q * 15 + 2) / 4));
            for bold in [true, false] {
                for vista in [true, false] {
                    check(dialog_sheet(scale, bold, vista));
                }
            }
        }
    }
}
