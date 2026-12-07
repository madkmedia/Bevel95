//! The words of the Properties window of a file or folder, per look, as the Reference PCs showed
//! them (`private/reference/refs/vm/properties-*`, docs/theme-spec.md "File and folder Properties"):
//! the size line, the dates, the Location line, the contents line and the title.

use crate::text::Font;
use crate::theme::Era;

/// `n` with thousands commas ("1,048,576"), as Windows' AddCommas with the US separator.
pub fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The short form of a size: Windows 95's and 98's ShortSizeFormat and 2000's StrFormatByteSize.
/// Below 1000 bytes (2000: below 1024) "N bytes" ("1 bytes" too, no singular; no commas in 2000's).
/// Otherwise the count is shifted down by 1024 while it is at least 1000 x 1024, each step cutting
/// off what is left (so 1,500,000 is 1464 KB and shows "1.42MB", not 1.43); then the whole part
/// and the first digits of the rest, three significant digits in all, cut off, not rounded. 95 and
/// 98 put no space before the unit ("0.99KB"), 2000 one ("1.00 KB").
pub fn short_size(era: Era, bytes: u64) -> String {
    let below = if era == Era::Win2000 { 1024 } else { 1000 };
    if bytes < below {
        return format!("{bytes} bytes");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut n = bytes;
    let mut unit = 0;
    while unit < UNITS.len() - 1 && n >= 1000 * 1024 {
        n >>= 10;
        unit += 1;
    }
    let whole = n >> 10;
    let shown = commas(whole);
    let digits = shown.len();
    let number = if digits < 3 {
        let rest = (n - (whole << 10)) * 1000 / 1024;
        let (dec, width) = if digits == 1 { (rest / 10, 2) } else { (rest / 100, 1) };
        format!("{shown}.{dec:0width$}")
    } else {
        shown
    };
    let space = if era == Era::Win2000 { " " } else { "" };
    format!("{number}{space}{}", UNITS[unit])
}

/// The Size line: 95 "15 bytes (15 bytes)"; 98 adds ", 16,384 bytes used" (the room taken on the
/// disk); 2000 as 95 but a lone "0 bytes" for nothing (its Size on disk is a line of its own:
/// `on_disk_line`).
pub fn size_line(era: Era, bytes: u64, on_disk: u64) -> String {
    let both = format!("{} ({} bytes)", short_size(era, bytes), commas(bytes));
    match era {
        Era::Win95 => both,
        Era::Win98 => format!("{both}, {} bytes used", commas(on_disk)),
        Era::Win2000 if bytes == 0 => short_size(era, 0),
        Era::Win2000 => both,
    }
}

/// 2000's "Size on disk:" line (the same wording as its Size line).
pub fn on_disk_line(on_disk: u64) -> String {
    size_line(Era::Win2000, on_disk, 0)
}

/// A folder's (or several items') "Contains:" / count line: "4 Files, 1 Folders" (no singular).
pub fn contains(files: u64, folders: u64) -> String {
    format!("{} Files, {} Folders", commas(files), commas(folders))
}

/// One time stamp as the platform read it in the person's regional formats: the long date
/// (`date`, with its weekday), the long date with "Today" where the weekday was (`today`, only when
/// the stamp is of today), and the time with seconds (`time`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub date: String,
    pub today: Option<String>,
    pub time: String,
}

/// A date line: 95 and 98 "Sunday, December 06, 2026 12:01:17 AM" (Accessed: the date alone);
/// 2000 "Today, December 06, 2026, 10:14:22 PM" for today (the weekday's place taken by "Today",
/// a comma before the time), otherwise "Monday, July 14, 2003, 4:00:00 AM"; Accessed with its time.
/// Yesterday is not said (no capture showed it: PROVISIONAL).
pub fn date_line(era: Era, stamp: &Stamp, accessed: bool) -> String {
    match era {
        Era::Win95 | Era::Win98 if accessed => stamp.date.clone(),
        Era::Win95 | Era::Win98 => format!("{} {}", stamp.date, stamp.time),
        Era::Win2000 => format!("{}, {}", stamp.today.as_ref().unwrap_or(&stamp.date), stamp.time),
    }
}

/// The person's long-date picture ("dddd, MMMM d, yyyy") with its weekday replaced by the quoted
/// word `word` ("'Today', MMMM d, yyyy"), for 2000's line of a stamp of today; None when the
/// picture has no weekday (then the date stays as it is). Text already quoted is kept.
pub fn picture_with_word(picture: &str, word: &str) -> Option<String> {
    let chars: Vec<char> = picture.chars().collect();
    let mut out = String::new();
    let (mut i, mut done) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            // A quoted part: copied whole.
            out.push(c);
            i += 1;
            while i < chars.len() {
                out.push(chars[i]);
                i += 1;
                if chars[i - 1] == '\'' {
                    break;
                }
            }
            continue;
        }
        if c == 'd' {
            let run = chars[i..].iter().take_while(|&&x| x == 'd').count();
            if run >= 3 && !done {
                out.push('\'');
                out.push_str(&word.replace('\'', "''"));
                out.push('\'');
                done = true;
                i += run;
                continue;
            }
            out.extend(std::iter::repeat_n('d', run));
            i += run;
            continue;
        }
        out.push(c);
        i += 1;
    }
    done.then_some(out)
}

/// The Location line: 95 the parent folder's name alone ("TEST"; a drive's root "C:\"); 98 the
/// whole path, shortened in the middle with "..." when it is wider than `width` (`path_ellipsis`);
/// 2000 the whole path (its box clips it at the edge: `paint` does).
pub fn location(era: Era, parent: &str, font: &Font, width: i32) -> String {
    match era {
        Era::Win95 => folder_name(parent),
        Era::Win98 => path_ellipsis(font, parent, width),
        Era::Win2000 => parent.to_string(),
    }
}

/// The name of the folder `path` ("C:\TEST" -> "TEST"); a drive's root as "C:\".
pub fn folder_name(path: &str) -> String {
    let trimmed = path.trim_end_matches('\\');
    match trimmed.rfind('\\') {
        Some(i) if i + 1 < trimmed.len() => trimmed[i + 1..].to_string(),
        _ if trimmed.len() == 2 && trimmed.ends_with(':') => format!("{trimmed}\\"),
        _ => path.to_string(),
    }
}

/// Windows' path ellipsis (DrawText's DT_PATH_ELLIPSIS, as 98's Location box had it): a path wider
/// than `width` keeps its last part whole and as much of its beginning as fits before "...":
/// "C:\TES...\Another long folder name inside the first one". When even "..." and the last part do
/// not fit, the last part is cut at its end instead.
pub fn path_ellipsis(font: &Font, path: &str, width: i32) -> String {
    if font.measure(path) <= width {
        return path.to_string();
    }
    let Some(cut) = path.rfind('\\').filter(|&i| i > 0) else {
        return font.elide(path, width);
    };
    let last = &path[cut..];
    let tail = format!("...{last}");
    if font.measure(&tail) > width {
        return font.elide(path, width);
    }
    let mut head = String::new();
    for ch in path[..cut].chars() {
        let mut next = head.clone();
        next.push(ch);
        if font.measure(&next) + font.measure(&tail) > width {
            break;
        }
        head = next;
    }
    format!("{head}{tail}")
}

/// The window's title: "<name> Properties"; several items "<first>, ... Properties".
pub fn title(first: &str, several: bool) -> String {
    if several { format!("{first}, ... Properties") } else { format!("{first} Properties") }
}

/// Several items' Type line: "All of type Text Document" when they share one, else "Multiple Types".
pub fn several_type(shared: Option<&str>) -> String {
    match shared {
        Some(t) => format!("All of type {t}"),
        None => "Multiple Types".to_string(),
    }
}

/// Several items' Location line: "All in C:\TEST\Multi" (95: "All in Multi") when they share a
/// folder, else "Various Folders".
pub fn several_location(era: Era, shared: Option<&str>) -> String {
    match shared {
        Some(p) if era == Era::Win95 => format!("All in {}", folder_name(p)),
        Some(p) => format!("All in {p}"),
        None => "Various Folders".to_string(),
    }
}

/// A button drawn as the original but not built yet: what its message says (as the programs'
/// unbuilt menu entries say it).
pub fn not_yet(button: &str) -> String {
    format!("{} is not available in Bevel95's Properties window yet.", button.replace("...", "").replace('&', ""))
}

/// OK or Apply found the item gone or another one in its place (Bevel95's words, PROVISIONAL: the
/// originals were not seen refusing).
pub fn gone_message(name: &str) -> String {
    format!("'{name}' cannot be found. It may have been moved, renamed or deleted elsewhere.\n\nNothing was changed.")
}

/// Windows refused an attribute change (Bevel95's words, PROVISIONAL).
pub fn failed_message(name: &str, why: &str) -> String {
    format!("Cannot change the attributes of '{name}': {why}")
}

/// Added to a refused attribute change when a new name was asked too (it is not tried then).
pub const NAME_NOT_CHANGED: &str = "\n\nIts name was not changed.";

/// The attributes were written, and the item was gone when it was to be renamed (Bevel95's words,
/// PROVISIONAL).
pub fn renamed_gone_message(name: &str) -> String {
    format!("The attributes of '{name}' were changed, but its name was not: it cannot be found. It may have been moved, renamed or deleted elsewhere.")
}

/// How many of the names that could not be changed a message lists before "and N more".
const LISTED: usize = 10;

/// Several items, some of which could not be changed: how many were (`done` of `tried`), then
/// each one that could not be, by name, with Windows' words (None: it cannot be found). Bevel95's
/// words, PROVISIONAL.
pub fn several_failed_message(done: usize, tried: usize, failed: &[(String, Option<String>)]) -> String {
    let head = match done {
        0 => "Nothing was changed.".to_string(),
        1 => format!("The attributes of 1 of {tried} items were changed."),
        n => format!("The attributes of {n} of {tried} items were changed."),
    };
    let mut lines: Vec<String> = failed
        .iter()
        .take(LISTED)
        .map(|(name, why)| match why {
            Some(why) => format!("'{name}': {why}"),
            None => format!("'{name}' cannot be found. It may have been moved, renamed or deleted elsewhere."),
        })
        .collect();
    if failed.len() > LISTED {
        lines.push(format!("and {} more.", failed.len() - LISTED));
    }
    let these = if failed.len() == 1 { "This item could not be changed:" } else { "These items could not be changed:" };
    format!("{head}\n\n{these}\n{}", lines.join("\n"))
}

/// OK or Apply left a folder's Read-only bit as it is (`plan::folder_read_only_kept`). PROVISIONAL.
pub const FOLDER_READ_ONLY: &str = "Bevel95 does not change the Read-only attribute of a folder. Windows uses it to mark folders that have their own icon or name.";

/// The item could not be read for its window (Windows' own Properties window opens instead).
pub fn cannot_read_message(why: &str) -> String {
    format!("Bevel95 cannot read this item's properties.\n\n{why}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every size the notes list, in each look (`properties-98/NOTES.md`, `properties-2000/NOTES.md`).
    #[test]
    fn every_measured_size_is_worded_as_each_look_did() {
        let used_98 = |n: u64| n.div_ceil(16_384) * 16_384;
        #[rustfmt::skip]
        let cases: &[(u64, &str, &str)] = &[
            (0, "0 bytes", "0 bytes"),
            (1, "1 bytes", "1 bytes"),
            (15, "15 bytes", "15 bytes"),
            (999, "999 bytes", "999 bytes"),
            (1_000, "0.97KB", "1000 bytes"),
            (1_023, "0.99KB", "1023 bytes"),
            (1_024, "1.00KB", "1.00 KB"),
            (1_536, "1.50KB", "1.50 KB"),
            (10_000, "9.76KB", "9.76 KB"),
            (123_456, "120KB", "120 KB"),
            (1_024_000, "0.97MB", "0.97 MB"),
            (1_047_552, "0.99MB", "0.99 MB"),
            (1_048_576, "1.00MB", "1.00 MB"),
            (1_263_616, "1.20MB", "1.20 MB"),
            (1_500_000, "1.42MB", "1.42 MB"),
            (53_248, "52.0KB", "52.0 KB"),
            (34_304, "33.5KB", "33.5 KB"),
        ];
        for &(n, old, new) in cases {
            assert_eq!(short_size(Era::Win95, n), old, "{n} in 95");
            assert_eq!(short_size(Era::Win98, n), old, "{n} in 98");
            assert_eq!(short_size(Era::Win2000, n), new, "{n} in 2000");
        }
        assert_eq!(size_line(Era::Win95, 1_023, 0), "0.99KB (1,023 bytes)");
        assert_eq!(size_line(Era::Win95, 0, 0), "0 bytes (0 bytes)");
        assert_eq!(size_line(Era::Win95, 1_500_000, 0), "1.42MB (1,500,000 bytes)");
        assert_eq!(size_line(Era::Win98, 0, 0), "0 bytes (0 bytes), 0 bytes used");
        assert_eq!(size_line(Era::Win98, 15, used_98(15)), "15 bytes (15 bytes), 16,384 bytes used");
        assert_eq!(size_line(Era::Win98, 123_456, used_98(123_456)), "120KB (123,456 bytes), 131,072 bytes used");
        assert_eq!(size_line(Era::Win98, 1_024_000, used_98(1_024_000)), "0.97MB (1,024,000 bytes), 1,032,192 bytes used");
        assert_eq!(size_line(Era::Win98, 1_263_616, used_98(1_263_616)), "1.20MB (1,263,616 bytes), 1,277,952 bytes used");
        assert_eq!(size_line(Era::Win98, 53_248, 65_536), "52.0KB (53,248 bytes), 65,536 bytes used");
        assert_eq!(size_line(Era::Win2000, 0, 0), "0 bytes");
        assert_eq!(size_line(Era::Win2000, 1_000, 4_096), "1000 bytes (1,000 bytes)");
        // 2000's Size on disk (4,096-byte clusters).
        #[rustfmt::skip]
        let disk: &[(u64, &str)] = &[
            (0, "0 bytes"), (4_096, "4.00 KB (4,096 bytes)"), (12_288, "12.0 KB (12,288 bytes)"),
            (126_976, "124 KB (126,976 bytes)"), (1_024_000, "0.97 MB (1,024,000 bytes)"),
            (1_048_576, "1.00 MB (1,048,576 bytes)"), (1_265_664, "1.20 MB (1,265,664 bytes)"),
            (1_503_232, "1.43 MB (1,503,232 bytes)"),
        ];
        for &(n, want) in disk {
            assert_eq!(on_disk_line(n), want);
        }
        // The folders the captures counted.
        assert_eq!(short_size(Era::Win2000, 3_216_277_504), "2.99 GB");
        assert_eq!(commas(1_073_168_384), "1,073,168,384");
        assert_eq!(contains(1_170, 52), "1,170 Files, 52 Folders");
        assert_eq!(contains(4, 1), "4 Files, 1 Folders");
    }

    #[test]
    fn dates_are_laid_out_in_each_looks_order() {
        let stamp = Stamp { date: "Sunday, December 06, 2026".into(), today: Some("Today, December 06, 2026".into()), time: "10:14:22 PM".into() };
        assert_eq!(date_line(Era::Win95, &stamp, false), "Sunday, December 06, 2026 10:14:22 PM");
        assert_eq!(date_line(Era::Win98, &stamp, true), "Sunday, December 06, 2026");
        assert_eq!(date_line(Era::Win2000, &stamp, false), "Today, December 06, 2026, 10:14:22 PM");
        assert_eq!(date_line(Era::Win2000, &stamp, true), "Today, December 06, 2026, 10:14:22 PM");
        let old = Stamp { date: "Monday, July 14, 2003".into(), today: None, time: "4:00:00 AM".into() };
        assert_eq!(date_line(Era::Win2000, &old, false), "Monday, July 14, 2003, 4:00:00 AM");
        assert_eq!(picture_with_word("dddd, MMMM dd, yyyy", "Today").as_deref(), Some("'Today', MMMM dd, yyyy"));
        assert_eq!(picture_with_word("dddd d MMMM yyyy", "Today").as_deref(), Some("'Today' d MMMM yyyy"));
        assert_eq!(picture_with_word("d MMMM yyyy", "Today"), None);
        assert_eq!(picture_with_word("'de' dddd", "Today").as_deref(), Some("'de' 'Today'"));
    }

    #[test]
    fn the_location_line_is_each_looks_own() {
        let font = crate::text::stored("MS Sans Serif", 11, false).unwrap();
        assert_eq!(folder_name("C:\\TEST"), "TEST");
        assert_eq!(folder_name("C:\\"), "C:\\");
        assert_eq!(folder_name("C:"), "C:\\");
        assert_eq!(location(Era::Win95, "C:\\TEST", &font, 258), "TEST");
        let long = "C:\\TEST\\A long folder name for the Properties test\\Another long folder name inside the first one";
        assert_eq!(location(Era::Win95, long, &font, 258), "Another long folder name inside the first one");
        // 98's middle dots, as `win98-file-long-name-long-path-general` shows them.
        assert_eq!(location(Era::Win98, "C:\\TEST", &font, 256), "C:\\TEST");
        assert_eq!(location(Era::Win98, long, &font, 256), "C:\\TES...\\Another long folder name inside the first one");
        // 2000's box clips the whole path itself.
        assert_eq!(location(Era::Win2000, long, &font, 246), long);
        assert_eq!(several_location(Era::Win95, Some("C:\\TEST\\Multi")), "All in Multi");
        assert_eq!(several_location(Era::Win98, Some("C:\\TEST\\Multi")), "All in C:\\TEST\\Multi");
        assert_eq!(several_location(Era::Win2000, None), "Various Folders");
        assert_eq!(several_type(Some("Text Document")), "All of type Text Document");
        assert_eq!(several_type(None), "Multiple Types");
        assert_eq!(title("Readme", false), "Readme Properties");
        assert_eq!(title("One", true), "One, ... Properties");
    }
}
