//! Visual order at the point of painting. The Hebrew interface uses unpointed
//! letters with Latin names, Western digits and punctuation. This is that
//! subset of UAX #9, one right-to-left paragraph per line, no embeddings or
//! isolates. Keep the input, line breaks, access key and saved names logical.

use std::borrow::Cow;

use Direction::*;

thread_local! {
    static INPUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The editors still use logical advances for clicks, selection and deletion.
/// Keep their ink in that same order until they have bidirectional caret stops.
pub(crate) fn input() -> impl Drop {
    struct Previous(bool);
    impl Drop for Previous {
        fn drop(&mut self) {
            INPUT.set(self.0);
        }
    }
    Previous(INPUT.replace(true))
}

pub(crate) fn in_input() -> bool {
    INPUT.get()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Left,
    Right,
    Digit,
    Neutral,
}

#[derive(Clone, Copy)]
struct Letter {
    ch: char,
    logical: usize,
    dir: Direction,
}

pub(super) fn hebrew(text: &str) -> bool {
    // All Hebrew letters start with D7 in UTF-8. No allocations for other lines.
    text.as_bytes().contains(&0xd7) && text.chars().any(|c| matches!(c, 'א'..='ת'))
}

pub(crate) fn visual(text: &str) -> Cow<'_, str> {
    arrange(text, None).0
}

/// Move the underline with the particular occurrence marked by '&'.
pub(crate) fn arrange(text: &str, key: Option<usize>) -> (Cow<'_, str>, Option<usize>) {
    if !hebrew(text) || in_input() {
        return (Cow::Borrowed(text), key);
    }
    let mut line: Vec<_> = text
        .chars()
        .enumerate()
        .map(|(logical, ch)| {
            let dir = match ch {
                'א'..='ת' | '\u{200f}' | '\u{05f3}' | '\u{05f4}' => Right,
                '0'..='9' => Digit,
                '\u{200e}' => Left,
                c if c.is_alphabetic() => Left,
                _ => Neutral,
            };
            Letter { ch, logical, dir }
        })
        .collect();
    numbers(&mut line);
    brackets(&mut line);

    // N1/N2. Only neutrals between two Ls become L. Remaining numbers
    // behave as R here even though their digits read from left to right.
    let mut after_left = false;
    let mut start = 0;
    for i in 0..line.len() {
        let dir = line[i].dir;
        if dir != Neutral {
            if after_left && dir == Left {
                for c in &mut line[start..i] {
                    c.dir = Left;
                }
            }
            start = i + 1;
            after_left = dir == Left;
        }
    }

    // I2, L2 and L4. Level 2 for Latin letters and numbers, 1 for the
    // rest. Reverse the level 2 runs, then the entire line.
    for run in line.split_mut(|c| !matches!(c.dir, Left | Digit)) {
        run.reverse();
    }
    let mut out = String::with_capacity(text.len());
    let mut visual_key = None;
    for (i, c) in line.into_iter().rev().enumerate() {
        if key == Some(c.logical) {
            visual_key = Some(i);
        }
        out.push(if matches!(c.dir, Left | Digit) { c.ch } else { mirror(c.ch) });
    }
    (Cow::Owned(out), visual_key)
}

// W4–W7. A time, grouped count or percentage reads as one number.
// Numbers after a Latin word are part of its run, as in Windows 7.
fn numbers(line: &mut [Letter]) {
    for i in 1..line.len() - 1 {
        if matches!(line[i].ch, '+' | '-' | ',' | '.' | '/' | ':' | '\u{a0}')
            && line[i - 1].ch.is_ascii_digit()
            && line[i + 1].ch.is_ascii_digit()
        {
            line[i].dir = Digit;
        }
    }
    let mut left = false;
    let mut i = 0;
    while i < line.len() {
        if matches!(line[i].ch, '%' | '#' | '$') {
            let start = i;
            while i < line.len() && matches!(line[i].ch, '%' | '#' | '$') {
                i += 1;
            }
            if (start > 0 && line[start - 1].ch.is_ascii_digit()) || (i < line.len() && line[i].ch.is_ascii_digit()) {
                for c in &mut line[start..i] {
                    c.dir = if left { Left } else { Digit };
                }
            }
        } else {
            match line[i].dir {
                Left => left = true,
                Right => left = false,
                Digit if left => line[i].dir = Left,
                _ => {}
            }
            i += 1;
        }
    }
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        _ => c,
    }
}

// N0. A paired bracket around Hebrew or a number takes R. Around only
// Latin text it follows the preceding strong character. Work outside in.
fn brackets(line: &mut [Letter]) {
    let mut stack = Vec::new();
    let mut pairs = Vec::new();
    for (i, c) in line.iter().enumerate() {
        match c.ch {
            '(' | '[' | '{' => {
                if stack.len() == 63 {
                    return;
                }
                stack.push((i, c.ch));
            }
            ')' | ']' | '}' => {
                if let Some(k) = stack.iter().rposition(|&(_, open)| open == mirror(c.ch)) {
                    pairs.push((stack[k].0, i));
                    stack.truncate(k);
                }
            }
            _ => {}
        }
    }
    pairs.sort_unstable();
    for (a, b) in pairs {
        let content = &line[a + 1..b];
        let dir = if content.iter().any(|c| matches!(c.dir, Right | Digit)) {
            Right
        } else if content.iter().any(|c| c.dir == Left) {
            let before = line[..a].iter().rev().find(|c| c.dir != Neutral);
            if before.is_some_and(|c| c.dir == Left) { Left } else { Right }
        } else {
            continue;
        };
        line[a].dir = dir;
        line[b].dir = dir;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hebrew_visual_order_matches_the_windows_icu_runs() {
        for (text, shown) in [
            ("התחל", "לחתה"),
            ("כיבוי...", "...יוביכ"),
            ("יציאה מ-Windows...", "...Windows-מ האיצי"),
            ("בקשה [1:2] עם (99%)", "(99%) םע [1:2] השקב"),
            ("תמיכה ב-Bevel95...", "...Bevel95-ב הכימת"),
            ("מחובר אל Wi-Fi (HomeNet)", "Wi-Fi (HomeNet) לא רבוחמ"),
            ("(ריק)", "(קיר)"),
            ("גרסה Ctrl+Alt+Del", "Ctrl+Alt+Del הסרג"),
            ("הפעל את Microsoft Windows 7?", "?Microsoft Windows 7 תא לעפה"),
            ("3:14 דקות (16%)", "(16%) תוקד 3:14"),
            ("מהירות: \u{200e}1.2 Gbps", "\u{200e}1.2 Gbps :תוריהמ"),
            ("מצב MS-DOS", "MS-DOS בצמ"),
        ] {
            assert_eq!(visual(text), shown, "{text}");
        }
        assert!(matches!(visual("Windows Update..."), Cow::Borrowed(_)));
    }

    #[test]
    fn the_underline_follows_the_marked_occurrence() {
        let (plain, key) = crate::text::split_access_key("אב&א A&&B...");
        let (shown, k) = arrange(&plain, key);
        assert_eq!(shown, "...A&B אבא");
        assert_eq!(k, Some(7));
        assert!(crate::text::matches_access_key("אב&א A&&B...", 'א'));
        for label in crate::language::phrases(crate::language::Language::He) {
            let (plain, key) = crate::text::split_access_key(label);
            let (shown, k) = arrange(&plain, key);
            assert_eq!(plain.chars().count(), shown.chars().count());
            assert_eq!(key.and_then(|i| plain.chars().nth(i)), k.and_then(|i| shown.chars().nth(i)), "{label}");
        }
    }
}
