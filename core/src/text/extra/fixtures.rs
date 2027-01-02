//! Test-only measurements and golden letters from one Windows font set. The layout tests
//! need only the advance and ink bounds. Only the golden pictures keep actual pixels.
//! Regeneration order is documented in core/tests/translated/mod.rs.

use super::{Fetched, Font, Glyph, Language, Smoothing, Source, Want, with_source};
use crate::{language, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/translated")
}

fn requests(lang: Language) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../private").join(format!("letters-{}.txt", lang.code()))
}

fn tag(w: &Want) -> String {
    format!("{}|{}|{}|{}|{}|{}|{:?}", w.language.code(), w.face, w.em, w.height, w.ascent, w.bold, w.smoothing)
}

fn faces() -> Vec<Font> {
    let mut all: Vec<_> = text::stored_list()
        .filter(|(f, _, _)| matches!(*f, "MS Sans Serif" | "Tahoma" | "System" | "Verdana"))
        .map(|(f, px, bold)| text::stored(f, px, bold).unwrap())
        .collect();
    // Caption and regular 12 have identical requests. Visit the shorter sheet first so we
    // measure the Russian and Polish letters only it needs.
    all.push(text::segoe_caption().clone());
    // The translated Shut Down window is also drawn at 200%. Its linked
    // characters use the final Tahoma metrics, including CJK fallbacks.
    for bold in [false, true] {
        all.push(text::dialog_sheet(crate::scale::Scale::whole(2), bold, false).clone());
    }
    for px in [12, 15, 18, 21, 24] {
        all.extend([text::segoe(px, false), text::segoe(px, true), text::segoe_bold(px)].into_iter().cloned());
    }
    all.extend(
        [text::tahoma_cleartype(false), text::tahoma_cleartype(true), text::xp_caption(), text::xp_user_name()]
            .into_iter()
            .cloned(),
    );
    all
}

// Five bytes per letter: advance, left bearing (signed), ink width, first and last ink row.
type Bounds = [u8; 5];
type Table = HashMap<String, HashMap<char, Bounds>>;

fn bounds(g: &Glyph) -> Bounds {
    let w = g.ink_w.max(1) as usize;
    let first = g.ink.iter().position(|&b| b).unwrap_or(0) / w;
    let last = g.ink.iter().rposition(|&b| b).unwrap_or(0) / w;
    [g.advance as u8, g.ink_x as u8, g.ink_w as u8, first as u8, last as u8]
}

fn characters(lang: Language) -> BTreeSet<char> {
    // Include both alphabets, the date units and sample account names used by the pictures.
    let extra = match lang {
        Language::Ru => "Ёё",
        Language::Pl => "ĄĆĘŁŃÓŚŹŻąćęłńóśźż",
        Language::Ja => "田中年月日月火水木金土曜日",
        Language::ZhCn => "王伟年月日星期一二三四五六",
        Language::ZhTw => "陳怡君年月日星期一二三四五六",
        Language::Es | Language::PtBr | Language::PtPt => "áéíóúñü¿¡ãõâêôçàÁÉÍÓÚÑÜÃÕÂÊÔÇÀ",
        Language::Sv => "ÅÄÖåäö",
        Language::Fr => "éèêëàâçîïôùûüœÉÈÊËÀÂÇÎÏÔÙÛÜŒ’«»",
        Language::De => "ÄÖÜäöüß",
        _ => "",
    };
    language::phrases(lang)
        .chain(Language::ALL.map(Language::name))
        .flat_map(str::chars)
        .chain(extra.chars())
        .chain(('А'..='я').filter(|_| lang == Language::Ru))
        .filter(|&ch| super::fetchable(ch))
        .collect()
}

/// Called from the Windows-only ignored test. The table groups characters that share their
/// metrics. It contains no glyph pixels and is used only in headless tests.
pub fn write_metrics(source: &dyn Source) {
    let mut out = Vec::new();
    let fonts = faces();
    for lang in [Language::En].into_iter().chain(Language::TRANSLATED) {
        language::with_language(lang, || {
            let chars = characters(lang);
            let mut seen = BTreeSet::new();
            // The French search category Vidéos needs é at 150%.
            for font in fonts.iter().chain((lang == Language::Fr).then(|| text::segoe_search_heading(23))) {
                let want = font.want();
                let key = tag(&want);
                if !seen.insert(key.clone()) {
                    continue;
                }
                let mut groups: BTreeMap<Bounds, String> = BTreeMap::new();
                for &ch in &chars {
                    if font.glyphs.binary_search_by_key(&ch, |g| g.ch).is_ok() {
                        continue;
                    }
                    let found = source.fetch(&want, ch).unwrap_or_else(|| panic!("missing {ch} in {key}"));
                    assert!(ch.is_whitespace() || found.glyph.ink.iter().any(|&b| b), "blank {ch} in {key}");
                    groups.entry(bounds(&found.glyph)).or_default().push(ch);
                }
                if !groups.is_empty() {
                    out.extend(format!("[{key}]\n").bytes());
                    for ([a, x, w, y, z], letters) in groups {
                        out.extend(format!("{a} {x} {w} {y} {z} {letters}\n").bytes());
                    }
                }
            }
        });
    }
    std::fs::create_dir_all(samples()).unwrap();
    std::fs::write(samples().join("metrics.txt"), out).unwrap();
}

static METRICS: LazyLock<Table> = LazyLock::new(|| {
    let mut table = Table::new();
    let file = std::fs::read_to_string(samples().join("metrics.txt")).unwrap();
    let mut key = "";
    for row in file.lines() {
        if let Some(k) = row.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            key = k;
        } else {
            let mut parts = row.splitn(6, ' ');
            let bounds = std::array::from_fn(|_| parts.next().unwrap().parse().unwrap());
            let face = table.entry(key.to_string()).or_default();
            for ch in parts.next().unwrap().chars() {
                face.insert(ch, bounds);
            }
        }
    }
    table
});

// Hebrew itself has stored ink. Only the shared language picker needs the CJK
// measurements when testing Hebrew. Reuse the identical English sample rows
// for those names, never for an unmeasured character in a translated label.
fn measurement(key: &str, ch: char) -> Option<Bounds> {
    if let Some(bounds) = METRICS.get(key).and_then(|m| m.get(&ch)) {
        return Some(*bounds);
    }
    let face = key.strip_prefix("he|")?;
    if !Language::ALL.iter().any(|language| language.name().contains(ch)) {
        return None;
    }
    METRICS.get(&format!("en|{face}"))?.get(&ch).copied()
}

#[derive(Default)]
struct Measured {
    requests: Option<Mutex<BTreeSet<String>>>,
}

impl Source for Measured {
    fn fetch(&self, want: &Want, ch: char) -> Option<Fetched> {
        let key = tag(want);
        if let Some(requests) = &self.requests {
            requests.lock().unwrap().insert(format!("{key}|{ch}\n"));
        }
        let [a, x, w, y, z] = measurement(&key, ch)?;
        let ink = (0..want.height as u8)
            .flat_map(|row| std::iter::repeat_n((y..=z).contains(&row), usize::from(w)))
            .collect();
        let glyph = Glyph { ch, advance: i32::from(a), ink_x: i32::from(x as i8), ink_w: i32::from(w), ink };
        Some(Fetched { glyph, levels: Vec::new() })
    }
}

/// Full measured bounds for layout tests. Ink is a rectangle. For comparing pixels use
/// `language_fixture` instead.
pub fn with_metrics<R>(lang: Language, paint: impl FnOnce() -> R) -> R {
    language::with_language(lang, || with_source(Arc::new(Measured::default()), paint))
}

pub fn record<R>(lang: Language, paint: impl FnOnce() -> R) -> R {
    let src = Arc::new(Measured { requests: Some(Mutex::default()) });
    let result = language::with_language(lang, || with_source(src.clone(), paint));
    let list = src.requests.as_ref().unwrap().lock().unwrap();
    let file = requests(lang);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, list.iter().cloned().collect::<String>()).unwrap();
    result
}

/// Store each requested face in the same format as the regular sheets. Each record starts
/// with its UTF-8 key length (one byte), key and sheet length (little-endian u32).
pub fn write_glyphs(source: &dyn Source) {
    let fonts = faces();
    let mut data = Vec::new();
    for lang in Language::TRANSLATED {
        language::with_language(lang, || {
            let list = std::fs::read_to_string(requests(lang)).unwrap();
            let mut needed: BTreeMap<&str, Vec<char>> = BTreeMap::new();
            for line in list.lines() {
                let (key, ch) = line.rsplit_once('|').unwrap();
                needed.entry(key).or_default().push(ch.parse().unwrap());
            }
            for font in &fonts {
                let want = font.want();
                let key = tag(&want);
                let Some(chars) = needed.remove(key.as_str()) else { continue };
                // Font's sheet reader requires a question mark, even on a partial sheet.
                let mut letters =
                    vec![(Glyph { ch: '?', advance: 0, ink_x: 0, ink_w: 0, ink: Vec::new() }, Vec::new())];
                for ch in chars {
                    let f = source.fetch(&want, ch).unwrap_or_else(|| panic!("missing {ch} for {key}"));
                    assert_eq!(
                        Some(&bounds(&f.glyph)),
                        METRICS.get(&key).and_then(|t| t.get(&ch)),
                        "{ch} in {key}: regenerate metrics"
                    );
                    letters.push((f.glyph, f.levels));
                }
                let sheet = if want.smoothing == Smoothing::ClearType {
                    Font::new_smooth(key.clone(), want.height, want.ascent, letters)
                        .unwrap()
                        .to_stored_smooth()
                        .unwrap()
                } else {
                    let glyphs = letters.into_iter().map(|(g, _)| g).collect();
                    Font::new(key.clone(), want.bold, want.height, want.ascent, glyphs).unwrap().to_stored().unwrap()
                };
                data.push(u8::try_from(key.len()).unwrap());
                data.extend(key.as_bytes());
                data.extend((sheet.len() as u32).to_le_bytes());
                data.extend(sheet);
            }
            assert!(needed.is_empty(), "missing faces {needed:?}");
        });
    }
    std::fs::write(samples().join("golden.glyphs"), data).unwrap();
}

struct Sheets(HashMap<String, Font>);

impl Source for Sheets {
    fn fetch(&self, want: &Want, ch: char) -> Option<Fetched> {
        let key = tag(want);
        let font = self.0.get(&key).unwrap_or_else(|| panic!("missing golden face {key}"));
        let i =
            font.glyphs.binary_search_by_key(&ch, |g| g.ch).unwrap_or_else(|_| panic!("missing golden {ch} in {key}"));
        Some(Fetched { glyph: font.glyphs[i].clone(), levels: font.levels.get(i).cloned().unwrap_or_default() })
    }
}

pub fn language_fixture<R>(lang: Language, paint: impl FnOnce() -> R) -> R {
    static SOURCE: LazyLock<Arc<Sheets>> = LazyLock::new(|| {
        let bytes = std::fs::read(samples().join("golden.glyphs")).unwrap();
        let mut sheets = HashMap::new();
        let mut rest = &bytes[..];
        while let Some((&len, body)) = rest.split_first() {
            let (name, body) = body.split_at(usize::from(len));
            let key = std::str::from_utf8(name).unwrap();
            let (len, body) = body.split_at(4);
            let (sheet, tail) = body.split_at(u32::from_le_bytes(len.try_into().unwrap()) as usize);
            let font = if sheet[0] == b'C' {
                Font::from_stored_smooth(sheet, key)
            } else {
                Font::from_stored(sheet, key, false)
            }
            .unwrap();
            sheets.insert(key.to_string(), font);
            rest = tail;
        }
        Arc::new(Sheets(sheets))
    });
    language::with_language(lang, || with_source(SOURCE.clone(), paint))
}

// Shaped words (`text::shaped`) for the golden pictures of names in Arabic and Thai: a plain text file
// of the clusters one Windows gave for the classic looks' letters, so the pictures are the same on
// every PC. A face's heading, then per word "= word" and per cluster "characters advance left width"
// and its rows.

/// The words of the made-up names in the golden pictures.
const SHAPED: [&str; 4] = ["ملف", "الصور", "نص", "รูปภาพ"];

fn shaped_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shaped/words.txt")
}

fn shaped_faces() -> Vec<Font> {
    let mut all: Vec<Font> = Vec::new();
    for face in ["MS Sans Serif", "Tahoma"] {
        all.extend([false, true].map(|bold| text::stored(face, 11, bold).unwrap()));
    }
    all.push(text::xp_caption().clone());
    all
}

/// Called from the Windows-only ignored test (`regenerate_shaped_words`).
pub fn write_shaped(source: &dyn Source) {
    use std::fmt::Write;
    let mut out = String::new();
    language::with_language(Language::En, || {
        for font in shaped_faces() {
            let want = font.want();
            writeln!(out, "[{}]", tag(&want)).unwrap();
            for word in SHAPED {
                writeln!(out, "= {word}").unwrap();
                for c in source.shape(&want, word).expect("a font for each word") {
                    let g = c.fetched.glyph;
                    writeln!(out, "{} {} {} {}", c.chars, g.advance, g.ink_x, g.ink_w).unwrap();
                    for row in g.ink.chunks(g.ink_w.max(1) as usize) {
                        writeln!(out, "{}", row.iter().map(|&on| if on { '#' } else { '.' }).collect::<String>()).unwrap();
                    }
                }
            }
        }
    });
    std::fs::create_dir_all(shaped_file().parent().unwrap()).unwrap();
    std::fs::write(shaped_file(), out).unwrap();
}

struct ShapedWords(HashMap<(String, String), Vec<super::Cluster>>);

impl Source for ShapedWords {
    fn fetch(&self, want: &Want, ch: char) -> Option<Fetched> {
        panic!("{ch} fetched for {}: not in the fixture", tag(want))
    }
    fn shape(&self, want: &Want, word: &str) -> Option<Vec<super::Cluster>> {
        let kept = self.0.get(&(tag(want), word.to_string()));
        // (a word cut short by "..." is shaped anew: not in the fixture, so a picture must fit its names)
        Some(kept.unwrap_or_else(|| panic!("{word} for {} is not in the fixture", tag(want))).clone())
    }
}

/// Runs `paint` with the fixture's words, under English.
pub fn shaped_fixture<R>(paint: impl FnOnce() -> R) -> R {
    static SOURCE: LazyLock<Arc<ShapedWords>> = LazyLock::new(|| {
        let file = std::fs::read_to_string(shaped_file()).unwrap();
        let heights: HashMap<String, i32> = language::with_language(Language::En, || shaped_faces().iter().map(|f| (tag(&f.want()), f.height)).collect());
        let (mut words, mut face, mut word) = (HashMap::new(), String::new(), String::new());
        let mut lines = file.lines();
        while let Some(line) = lines.next() {
            if let Some(f) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                face = f.to_string();
            } else if let Some(w) = line.strip_prefix("= ") {
                word = w.to_string();
            } else {
                let n: Vec<i32> = line.split(' ').map(|n| n.parse().unwrap()).collect();
                let rows = if n[3] > 0 { heights[&face] as usize } else { 0 };
                let ink = lines.by_ref().take(rows).flat_map(str::chars).map(|c| c == '#').collect();
                let glyph = Glyph { ch: ' ', advance: n[1], ink_x: n[2], ink_w: n[3], ink };
                let cluster = super::Cluster { chars: n[0] as usize, fetched: Fetched { glyph, levels: Vec::new() } };
                words.entry((face.clone(), word.clone())).or_insert_with(Vec::new).push(cluster);
            }
        }
        Arc::new(ShapedWords(words))
    });
    language::with_language(Language::En, || with_source(SOURCE.clone(), paint))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new translation may need an extra letter. Do not let an old table measure a "?"
    /// for it and make a too-narrow button appear to fit. No fonts on the test PC are used.
    #[test]
    fn all_missing_letters_of_the_translations_have_measurements() {
        let fonts = faces();
        for lang in [Language::En].into_iter().chain(Language::TRANSLATED) {
            language::with_language(lang, || {
                let chars = characters(lang);
                for font in &fonts {
                    let key = tag(&font.want());
                    for &ch in &chars {
                        if font.glyphs.binary_search_by_key(&ch, |g| g.ch).is_err() {
                            let Some([advance, _, width, top, bottom]) = measurement(&key, ch) else {
                                panic!("missing {ch} in {key}, run regenerate_translation_metrics");
                            };
                            assert!(top <= bottom && i32::from(bottom) < font.height, "{ch} in {key}");
                            assert!(ch.is_whitespace() || (advance > 0 && width > 0), "{ch} in {key}");
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn russian_and_polish_letters_have_ink_in_each_ui_face() {
        let fonts = faces();
        for lang in [Language::Ru, Language::Pl] {
            with_metrics(lang, || {
                for font in &fonts {
                    for ch in "ĄĆĘŁŃÓŚŹŻąćęłńóśźż"
                        .chars()
                        .filter(|_| lang == Language::Pl)
                        .chain("Ёё".chars().chain('А'..='я').filter(|_| lang == Language::Ru))
                    {
                        let g = font.glyph(ch);
                        assert_eq!(g.ch, ch, "{} at {} px", font.name, font.em_pixels());
                        assert!(g.advance > 0 && g.ink.iter().any(|&b| b));
                        assert_eq!(g.ink.len(), (g.ink_w * font.height) as usize);
                        if matches!(ch, 'А' | 'Р' | 'Е' | 'Ё') {
                            assert_eq!(i32::from(bounds(&g)[4]) + 1, font.ascent, "{ch} in {}", font.name);
                        }
                    }
                }
            });
        }
    }
}
