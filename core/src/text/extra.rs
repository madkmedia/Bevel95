//! Characters the stored letters do not have (Chinese, Japanese, Korean, Thai and the rest), fetched
//! from today's Windows when first needed (2026-12-09; decisions.md, "Characters the old fonts do not
//! have").
//!
//! The core knows no Windows: a program's Windows side installs a `Source` once at its start
//! (`install`), and `Font::glyph`, the one place every width and every drawing goes through, asks it
//! for a character the font lacks. What comes back is kept in one store per process (`find`), so each
//! character of each face is fetched once, on whatever thread first needs it, and every later
//! measuring and drawing, on every thread, gets the same glyph. Without a source (the headless tests,
//! a source that fails) everything is as before: Windows 95's best fit, else "?".
//!
//! A fetched glyph is cut to the font's own cell (its height and baseline), so a line of mixed text
//! keeps the look's line height; it is a plain 1-bit glyph for the classic looks, ClearType levels
//! for the 7 and Vista styles' Segoe UI (`Smoothing::ClearType`), and full ink for XP's smoothed
//! caption letters (East Asian screen fonts at that size are bitmap strikes, never smoothed).

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use super::{Font, Glyph};

/// How the look draws its letters, and so how a fetched glyph must come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Smoothing {
    /// Plain 1-bit letters (95, 98, 2000, XP's bar and windows; also XP's smoothed captions: see the
    /// module's note).
    None,
    /// ClearType, as the 7 and Vista styles' stored Segoe UI: per pixel a level 0..=6 of red, green
    /// and blue (`Fetched::levels`).
    ClearType,
}

/// What a fetched glyph must fit: the look's font it stands beside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want<'a> {
    /// The look's face ("MS Sans Serif", "Tahoma", "Segoe UI", "Trebuchet MS", "Verdana", ...): the
    /// Windows side picks its list of fonts by it.
    pub face: &'a str,
    /// Pixels per em to draw the character at (`Font::fallback_em`).
    pub em: i32,
    /// The font's cell: the glyph's ink is `height` rows, from the cell's top.
    pub height: i32,
    /// The cell's top to the baseline: the fetched character stands on the same baseline.
    pub ascent: i32,
    /// Whether the look's letters here are bold (title bars, the default menu entry).
    pub bold: bool,
    pub smoothing: Smoothing,
}

/// One fetched character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// Its advance, ink box and ink (`ink_w` × `Want::height`), as the stored letters' glyphs.
    pub glyph: Glyph,
    /// For `Smoothing::ClearType`: the coverage level (0..=6) of red, green and blue of each pixel
    /// of the ink box (`ink_w` × height × 3); empty otherwise (taken from the ink if missing).
    pub levels: Vec<u8>,
}

/// Where fetched characters come from: the Windows side's drawing (bevel-winkit's `font::extra`),
/// or a test's stand-in. Called from any thread that measures or draws; it should answer in well
/// under a millisecond (it is asked once per character and face, while a line is measured).
pub trait Source: Send + Sync {
    /// `ch` drawn to fit `want`, or `None` when no font of the PC has it (it stays "?").
    fn fetch(&self, want: &Want, ch: char) -> Option<Fetched>;
}

/// What the store keeps for one character of one face (never freed: the store only grows, up to
/// `LIMIT`).
#[derive(Debug)]
pub(super) struct Extra {
    pub glyph: Glyph,
    /// ClearType levels (ClearType fonts only).
    pub levels: Vec<u8>,
    /// Shares of ink, 0..=255 (smoothed fonts only: full where the glyph has ink).
    pub gray: Vec<u8>,
}

/// The most characters one program keeps (every face counted apart). A folder of names in one
/// script needs a few hundred; this is room for every common Han character of two faces, about 6
/// MB at most. Past it a new character shows as before ("?"), the kept ones still show.
pub const LIMIT: usize = 16_384;

static NEXT_SOURCE: AtomicU64 = AtomicU64::new(1);
static INSTALLED: OnceLock<(u64, Arc<dyn Source>)> = OnceLock::new();

thread_local! {
    /// A test's own source on its own thread (`with_source`), before the installed one.
    static OVERRIDE: RefCell<Option<(u64, Arc<dyn Source>)>> = const { RefCell::new(None) };
}

type Key = (u64, u64, char);
static STORE: LazyLock<Mutex<HashMap<Key, Option<&'static Extra>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Installs the program's source, once, at its start (a second call changes nothing: false).
pub fn install(source: Arc<dyn Source>) -> bool {
    INSTALLED.set((NEXT_SOURCE.fetch_add(1, Ordering::Relaxed), source)).is_ok()
}

/// Whether a source is installed (or a test's is in force on this thread).
pub fn installed() -> bool {
    current().is_some()
}

/// Runs `work` with `source` in force on this thread only (the tests: each test's source apart,
/// the installed one and the other threads untouched). Its glyphs are kept apart from every other
/// source's.
pub fn with_source<R>(source: Arc<dyn Source>, work: impl FnOnce() -> R) -> R {
    with_entry((NEXT_SOURCE.fetch_add(1, Ordering::Relaxed), source), work)
}

fn with_entry<R>(entry: (u64, Arc<dyn Source>), work: impl FnOnce() -> R) -> R {
    let before = OVERRIDE.with(|o| o.borrow_mut().replace(entry));
    struct Restore(Option<(u64, Arc<dyn Source>)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            OVERRIDE.with(|o| *o.borrow_mut() = before);
        }
    }
    let _restore = Restore(before);
    work()
}

fn current() -> Option<(u64, Arc<dyn Source>)> {
    OVERRIDE.with(|o| o.borrow().clone()).or_else(|| INSTALLED.get().cloned())
}

/// How many characters the store keeps now (every source and face counted), and how many of them
/// were found (the rest: no font had them).
pub fn kept() -> (usize, usize) {
    STORE.lock().map(|s| (s.len(), s.values().filter(|e| e.is_some()).count())).unwrap_or((0, 0))
}

/// Characters of East Asian writing (Han, kana, Hangul, Bopomofo, Yi, the CJK symbols and the
/// fullwidth forms): fetched before Windows 95's best fit is tried (a fullwidth "Ａ" in a Japanese
/// name stays fullwidth), and a line may break between any two of them (`break_before`).
pub fn east_asian(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x11FF
            | 0x2E80..=0x2FDF
            | 0x2FF0..=0x303F
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7AF
            | 0xD7B0..=0xD7FF
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
    )
}

/// Whether a character the font lacks is asked of the source at all. Not: ASCII and controls; the
/// right-to-left scripts (Hebrew, Arabic, Syriac, Thaana, N'Ko and their presentation forms) and the
/// scripts whose letters must be shaped or reordered (the Indic scripts, Tibetan, Myanmar, Khmer,
/// Mongolian and the like): drawn letter by letter, left to right and unshaped, they would read
/// wrong, which is worse than the honest "?" (decisions.md); private-use characters; and everything
/// beyond the Basic Multilingual Plane (emoji, the rare Han of the extensions).
pub fn fetchable(ch: char) -> bool {
    let c = ch as u32;
    let complex = matches!(
        c,
        0x0590..=0x08FF
            | 0x0900..=0x0DFF
            | 0x0F00..=0x0FFF
            | 0x1000..=0x109F
            | 0x1700..=0x18AF
            | 0x1900..=0x1AFF
            | 0x1B00..=0x1CFF
            | 0xA800..=0xA95F
            | 0xA980..=0xAAFF
            | 0xABC0..=0xABFF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF
    );
    (0x80..=0xFFFF).contains(&c) && !complex && !(0xE000..=0xF8FF).contains(&c) && !(0xFFF0..=0xFFFF).contains(&c)
}

/// Characters that must not begin a line (closing marks, the small kana, the long-vowel mark,
/// punctuation): kept with the character before (`break_before`). A short form of the Japanese
/// rule (kinsoku), enough for names.
fn no_line_start(ch: char) -> bool {
    matches!(
        ch,
        '、' | '。' | '，' | '．' | '・' | '：' | '；' | '？' | '！' | 'ー' | '）' | '」' | '』' | '】' | '〕' | '〉' | '》' | '｝' | '］'
            | '〟' | '’' | '”' | '々' | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ' | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ'
            | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ' | ')' | ']' | '}' | '.' | ',' | ':' | ';'
            | '!' | '?' | '\u{3099}' | '\u{309A}'
    )
}

/// Characters that must not end a line (opening marks): kept with the character after.
fn no_line_end(ch: char) -> bool {
    matches!(ch, '（' | '「' | '『' | '【' | '〔' | '〈' | '《' | '｛' | '［' | '〝' | '‘' | '“' | '(' | '[' | '{')
}

/// Whether a line may break between `before` and `ch` with no space between them: where either is
/// East Asian (`east_asian`), as East Asian Windows broke names, but never before a closing mark or
/// after an opening one (`no_line_start`, `no_line_end`). Latin words stay whole.
pub fn break_before(before: char, ch: char) -> bool {
    (east_asian(before) || east_asian(ch)) && !no_line_start(ch) && !no_line_end(before)
}

impl Font {
    /// Whether characters this font lacks are fetched. Not for Notepad's letters (Fixedsys, Lucida
    /// Console): its editor counts every character as one cell 8 wide, so a wider glyph would spill
    /// over its neighbour; there they stay "?" (decisions.md).
    fn fetches(&self) -> bool {
        !(self.name.eq_ignore_ascii_case("Fixedsys") || self.name.eq_ignore_ascii_case("Lucida Console"))
    }

    /// The pixels per em a fetched character is drawn at. Beside the classic looks' 8 pt letters (11
    /// px) and anything up to 13 px, 12 px: 9 pt, the size the East Asian editions of Windows 95, 98,
    /// 2000 and XP drew their screens in (MS UI Gothic, SimSun, PMingLiU, Gulim 9 pt), and the
    /// smallest size at which those fonts carry bitmap strikes for every script (SimSun has none at
    /// 11). Larger letters scaled alike (12/11). Beside ClearType letters (7, Vista: Segoe UI 9 pt at
    /// the DPI), the same em: their East Asian editions drew Meiryo UI, Microsoft YaHei, JhengHei and
    /// Malgun Gothic at 9 pt too.
    pub fn fallback_em(&self) -> i32 {
        let em = self.em_px();
        if self.is_smooth() {
            em
        } else if em <= 13 {
            12
        } else {
            (em * 12 + 5) / 11
        }
    }

    fn want(&self) -> Want<'_> {
        Want {
            face: &self.name,
            em: self.fallback_em(),
            height: self.height,
            ascent: self.ascent,
            bold: self.bold,
            smoothing: if self.is_smooth() { Smoothing::ClearType } else { Smoothing::None },
        }
    }

    /// The fetched glyph for `ch` (`None`: no source, not fetched for this font, no font of the PC
    /// has it, or the store is full).
    pub(super) fn extra(&self, ch: char) -> Option<&'static Extra> {
        if !self.fetches() || !fetchable(ch) {
            return None;
        }
        let (sid, source) = current()?;
        let want = self.want();
        let face = {
            let mut h = std::hash::DefaultHasher::new();
            (want.face, want.em, want.height, want.ascent, want.bold, want.smoothing, !self.gray.is_empty()).hash(&mut h);
            h.finish()
        };
        let key = (sid, face, ch);
        if let Some(kept) = STORE.lock().ok()?.get(&key) {
            return *kept;
        }
        // Fetched without holding the store: another thread may measure meanwhile.
        let made = source.fetch(&want, ch).and_then(|f| self.accept(f, ch));
        let mut store = STORE.lock().ok()?;
        if let Some(kept) = store.get(&key) {
            return *kept;
        }
        if store.len() >= LIMIT {
            return None;
        }
        let kept: Option<&'static Extra> = made.map(|e| &*Box::leak(Box::new(e)));
        store.insert(key, kept);
        kept
    }

    /// A fetched glyph checked against this font's cell (an ink of the wrong size is refused, never
    /// drawn out of place), with its levels or shares made where this font needs them.
    fn accept(&self, f: Fetched, ch: char) -> Option<Extra> {
        let Fetched { mut glyph, levels } = f;
        glyph.ch = ch;
        let pixels = (glyph.ink_w.max(0) * self.height) as usize;
        if glyph.ink_w < 0 || glyph.ink.len() != pixels || glyph.advance < 0 {
            return None;
        }
        let levels = if !self.is_smooth() {
            Vec::new()
        } else if levels.len() == pixels * 3 && levels.iter().all(|&v| v <= 6) {
            levels
        } else {
            glyph.ink.iter().flat_map(|&on| [if on { 6 } else { 0 }; 3]).collect()
        };
        let gray = if self.gray.is_empty() { Vec::new() } else { glyph.ink.iter().map(|&on| if on { 255 } else { 0 }).collect() };
        Some(Extra { glyph, levels, gray })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::Framebuffer;
    use std::sync::atomic::AtomicUsize;

    /// A stand-in for the Windows side: an East Asian character is a hollow box `em` wide on the
    /// baseline, the Thai and Korean ones too, anything else "not found"; counts its fetches.
    struct Boxes {
        asked: AtomicUsize,
    }

    impl Source for Boxes {
        fn fetch(&self, want: &Want, ch: char) -> Option<Fetched> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if !(east_asian(ch) || ('\u{0E00}'..='\u{0E7F}').contains(&ch)) {
                return None;
            }
            let w = want.em - 1 + i32::from(want.bold);
            let top = (want.ascent - want.em + 2).max(0);
            let ink = (0..want.height)
                .flat_map(|y| (0..w).map(move |x| (y == top || y == want.ascent || x == 0 || x == w - 1) && y >= top && y <= want.ascent))
                .collect();
            Some(Fetched { glyph: Glyph { ch, advance: want.em, ink_x: 0, ink_w: w, ink }, levels: Vec::new() })
        }
    }

    fn boxes() -> Arc<Boxes> {
        Arc::new(Boxes { asked: AtomicUsize::new(0) })
    }

    fn sans() -> &'static Font {
        super::super::ms_sans_serif()
    }

    #[test]
    fn without_a_source_everything_is_as_before() {
        let f = sans();
        assert_eq!(f.glyph('中').ch, '?');
        assert_eq!(f.measure("中文"), 2 * f.glyph('?').advance);
        assert_eq!(f.glyph('\u{FF21}'), f.glyph('A'), "Windows 95's best fit");
    }

    #[test]
    fn a_fetched_character_is_measured_and_drawn_as_fetched() {
        let src = boxes();
        with_source(src.clone(), || {
            let f = sans();
            assert_eq!(f.fallback_em(), 12);
            assert_eq!(f.glyph('中').ch, '中');
            assert_eq!(f.glyph('中').advance, 12);
            assert_eq!(f.measure("C中文 (C:)"), f.measure("C") + 24 + f.measure(" (C:)"));
            let mut fb = Framebuffer::new(40, f.height, 0);
            assert_eq!(f.draw(&mut fb, 0, 0, "中", 9), 12);
            assert_eq!(fb.get(0, f.ascent), 9, "on the baseline");
            assert_eq!(fb.get(12, f.ascent), 0, "within its advance");
            // Each character fetched once, however often it is measured.
            let before = src.asked.load(Ordering::SeqCst);
            for _ in 0..10 {
                f.measure("中文中文");
            }
            assert_eq!(src.asked.load(Ordering::SeqCst), before);
        });
    }

    #[test]
    fn fullwidth_forms_are_fetched_before_the_best_fit_but_latin_ones_keep_it() {
        with_source(boxes(), || {
            let f = sans();
            assert_eq!(f.glyph('\u{FF21}').ch, '\u{FF21}', "a fullwidth A stays fullwidth");
            // U+2011 (a non-breaking hyphen) is not stored and not East Asian: Windows 95's best
            // fit, as before.
            assert_eq!(f.glyph('\u{2011}'), f.glyph('-'));
            // What the source does not have: the best fit, else "?".
            assert_eq!(f.glyph('\u{2192}').ch, '?');
        });
    }

    #[test]
    fn right_to_left_and_shaped_scripts_stay_as_before() {
        let src = boxes();
        with_source(src.clone(), || {
            let f = sans();
            for ch in ['\u{05D0}', '\u{0627}', '\u{0915}', '\u{1F600}', '\u{E000}'] {
                assert_eq!(f.glyph(ch).ch, '?', "U+{:04X}", ch as u32);
            }
            assert_eq!(src.asked.load(Ordering::SeqCst), 0, "never asked");
            assert_eq!(f.glyph('\u{0E01}').ch, '\u{0E01}', "Thai is fetched");
            assert_eq!(f.glyph('\u{D55C}').ch, '\u{D55C}', "Korean is fetched");
        });
    }

    #[test]
    fn notepads_cells_are_not_fetched_into() {
        with_source(boxes(), || {
            let fixedsys = crate::notepad::fixedsys();
            assert_eq!(fixedsys.glyph('中').ch, '?');
            assert_eq!(fixedsys.glyph('中').advance, 8);
        });
    }

    #[test]
    fn a_source_that_has_nothing_leaves_question_marks() {
        struct Nothing;
        impl Source for Nothing {
            fn fetch(&self, _: &Want, _: char) -> Option<Fetched> {
                None
            }
        }
        with_source(Arc::new(Nothing), || assert_eq!(sans().glyph('中').ch, '?'));
    }

    #[test]
    fn a_glyph_of_the_wrong_size_is_refused() {
        struct Wrong;
        impl Source for Wrong {
            fn fetch(&self, _: &Want, ch: char) -> Option<Fetched> {
                Some(Fetched { glyph: Glyph { ch, advance: 12, ink_x: 0, ink_w: 3, ink: vec![true; 5] }, levels: Vec::new() })
            }
        }
        with_source(Arc::new(Wrong), || assert_eq!(sans().glyph('中').ch, '?'));
    }

    #[test]
    fn bold_and_regular_are_fetched_apart() {
        with_source(boxes(), || {
            let (r, b) = (sans(), super::super::ms_sans_serif_bold());
            assert_eq!(r.glyph('中').ink_w, 11);
            assert_eq!(b.glyph('中').ink_w, 12);
        });
    }

    #[test]
    fn clear_type_and_smoothed_letters_get_their_own_kind() {
        with_source(boxes(), || {
            let segoe = super::super::segoe(12, false);
            assert_eq!(segoe.fallback_em(), 12);
            let mut fb = Framebuffer::new(40, segoe.height, 0xFFFF_FFFF);
            segoe.draw(&mut fb, 0, 0, "中", 0xFF00_0000);
            assert_eq!(fb.get(0, segoe.ascent) & 0xFF_FFFF, 0, "full ink: black");
            let xp = super::super::xp_caption();
            let mut fb = Framebuffer::new(40, xp.height, 0xFF00_00FF);
            assert_eq!(xp.draw(&mut fb, 0, 0, "中", 0xFFFF_FFFF), xp.glyph('中').advance);
            assert_eq!(fb.get(0, xp.ascent), 0xFFFF_FFFF);
        });
    }

    /// One source on eight threads at once (the bar, the desktop's thread, a folder's reader): every
    /// thread measures the same and draws the very same kept glyph.
    #[test]
    fn every_thread_gets_the_same_glyph() {
        let src: Arc<dyn Source> = boxes();
        let id = NEXT_SOURCE.fetch_add(1, Ordering::Relaxed);
        let seen: Vec<(i32, usize)> = std::thread::scope(|s| {
            let hands: Vec<_> = (0..8)
                .map(|_| {
                    let src = src.clone();
                    s.spawn(move || {
                        with_entry((id, src), || (sans().measure("日本語のフォルダ"), std::ptr::from_ref(sans().glyph('語')) as usize))
                    })
                })
                .collect();
            hands.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
    }

    #[test]
    fn breaks_between_east_asian_characters_only() {
        assert!(break_before('日', '本'));
        assert!(break_before('a', '日'));
        assert!(break_before('日', 'a'));
        assert!(!break_before('a', 'b'));
        assert!(!break_before('日', '。'), "never before a closing mark");
        assert!(!break_before('「', '日'), "never after an opening one");
        assert!(!break_before('フ', 'ォ'), "a small kana stays with the one before");
    }
}
