//! Mouse Properties and the running pointers share this selection. The settings
//! file keeps the name inside each Windows' list. Only an index travels in memory.
use super::{Picture, Px, Role, Set, grade, picture};
use crate::art::{Look, Pic, pic_exactly};
use crate::fb::{Framebuffer, Rect};

// In the order shown by Mouse Properties, including its (None) entry.
// Windows 2000 and XP have the same schemes, pictures, hot spots and timing.
const WIN95: &[&str] = &["(None)", "Animated Hourglasses", "Windows Standard"];
const WIN98: &[&str] = &[
    "(None)",
    "3D Pointers",
    "Animated Hourglasses",
    "Windows Black",
    "Windows Black (extra large)",
    "Windows Black (large)",
    "Windows Inverted",
    "Windows Inverted (extra large)",
    "Windows Inverted (large)",
    "Windows Standard",
    "Windows Standard (extra large)",
    "Windows Standard (large)",
];
const NT: &[&str] = &[
    "(None)",
    "3D-Bronze",
    "3D-White",
    "Conductor",
    "Dinosaur",
    "Hands 1",
    "Hands 2",
    "Magnified",
    "Old Fashioned",
    "Variations",
    "Windows Animated",
    "Windows Black",
    "Windows Black (extra large)",
    "Windows Black (large)",
    "Windows Default",
    "Windows Inverted (extra large)",
    "Windows Inverted (large)",
    "Windows Inverted",
    "Windows Standard (extra large)",
    "Windows Standard (large)",
];

pub fn schemes(set: Set) -> &'static [&'static str] {
    match set {
        Set::Win95 => WIN95,
        Set::Win98 => WIN98,
        Set::Win2000 | Set::WinXp => NT,
        Set::Win31 | Set::Win7 => &[],
    }
}

pub fn scheme_index(set: Set, name: &str) -> Option<usize> {
    schemes(set).iter().position(|label| label.eq_ignore_ascii_case(name.trim()))
}

/// XP opens on Windows Default, the other three on (None).
/// All four start with their own built-in pointers.
pub fn default_scheme(set: Set) -> usize {
    if set == Set::WinXp { scheme_index(set, "Windows Default").unwrap_or(0) } else { 0 }
}

/// Windows 2000 and XP append the suffix *before* sorting their lists.
/// The unqualified Windows Black has one extra space in its original name.
pub fn scheme_label(set: Set, scheme: usize) -> String {
    let Some(&name) = schemes(set).get(scheme) else { return String::new() };
    if scheme == 0 || !matches!(set, Set::Win2000 | Set::WinXp) {
        return name.to_owned();
    }
    let extra = if name == "Windows Black" { " " } else { "" };
    format!("{name}{extra} (system scheme)")
}

/// A new scheme must count as a new choice even at the same size. Other
/// looks keep their usual pointer grades, including 7's and Vista's masters.
pub fn selected(set: Set, quarters: i32, sharp: bool, scheme: usize, native: bool) -> (Set, i32, usize) {
    let n = schemes(set).len();
    let size = if native && n > 0 { 1 } else { grade(set, quarters, sharp) };
    (set, size, if scheme < n { scheme } else { default_scheme(set) })
}

// 256 little-endian ARGB entries, then a table of offsets into the same
// sheet. One row per scheme. The fourteen system roles in Role::ALL order,
// followed by Handwriting (the pen is only on the page, no system role).
const SHEET: Pic = pic_exactly::<440084>("pointer/schemes", Look::Win95);

fn word(bytes: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(bytes[i * 4..][..4].try_into().unwrap())
}

fn offset(set: Set, scheme: usize, role: Option<Role>) -> usize {
    let base = match set {
        Set::Win95 => 0,
        Set::Win98 => WIN95.len(),
        Set::Win2000 | Set::WinXp => WIN95.len() + WIN98.len(),
        Set::Win31 | Set::Win7 => unreachable!("no Mouse Properties scheme here"),
    };
    let column = role.map_or(Role::ALL.len(), |r| r as usize);
    word(SHEET.bytes(), 256 + (base + scheme) * (Role::ALL.len() + 1) + column) as usize
}

// Every picture keeps its original 32 by 32 canvas for the Pointers tab.
// Hot spot x, y, frame count, step count, then steps (frame, low and high
// bytes of 1/60 second ticks), then palette indices. Equal pictures share
// a record. Previews need just the first step, even for long animations.
fn read(at: usize, still: bool) -> Picture {
    let bytes = SHEET.bytes();
    let entry = &bytes[at..];
    let hot = (i32::from(entry[0]), i32::from(entry[1]));
    let (order, pixels) = entry[4..].split_at(3 * usize::from(entry[3]));
    let first = if still { usize::from(order.first().copied().unwrap_or(0)) } else { 0 };
    let count = if still { 1 } else { usize::from(entry[2]) };
    let frames = pixels[1024 * first..][..1024 * count]
        .as_chunks::<1024>()
        .0
        .iter()
        .map(|frame| {
            frame
                .iter()
                .map(|&i| match i {
                    0 => Px::Clear,
                    1 => Px::Invert,
                    _ => Px::Argb(word(bytes, usize::from(i))),
                })
                .collect()
        })
        .collect();
    let steps = if still {
        Vec::new()
    } else {
        order
            .as_chunks::<3>()
            .0
            .iter()
            .map(|s| (usize::from(s[0]), u32::from(u16::from_le_bytes([s[1], s[2]]))))
            .collect()
    };
    Picture { w: 32, h: 32, hot, frames, steps }
}

/// Roles a scheme leaves blank keep the usual system picture. This also
/// keeps the default path independent of the Mouse Properties sheet.
pub fn chosen_picture(set: Set, role: Role, size: i32, scheme: usize) -> Picture {
    if scheme > 0 && scheme < schemes(set).len() && scheme != default_scheme(set) {
        let at = offset(set, scheme, Some(role));
        if at != offset(set, 0, Some(role)) {
            return read(at, false).enlarged(size);
        }
    }
    picture(set, role, size)
}

/// None is the extra Handwriting row.
pub fn preview(set: Set, scheme: usize, role: Option<Role>) -> Picture {
    let n = schemes(set).len();
    if n == 0 {
        return picture(set, role.unwrap_or(Role::Arrow), 1);
    }
    read(offset(set, if scheme < n { scheme } else { 0 }, role), true)
}

/// Draw the Pointers tab's still image over the actual background colour.
/// The Windows Inverted schemes and the I-beam invert the pixels beneath.
pub fn paint_preview(fb: &mut Framebuffer, rect: Rect, set: Set, scheme: usize, role: Option<Role>) {
    let p = preview(set, scheme, role);
    let side = rect.w.min(rect.h).min(32);
    let left = rect.x + (rect.w - side) / 2;
    let top = rect.y + (rect.h - side) / 2;
    for y in 0..side {
        for x in 0..side {
            let (xx, yy) = (left + x, top + y);
            if xx < 0 || yy < 0 || xx >= fb.width || yy >= fb.height {
                continue;
            }
            let pixel = match p.px(0, x * p.w / side, y * p.h / side) {
                Px::Clear => continue,
                Px::Invert => fb.get(xx, yy) ^ 0xffffff,
                Px::Argb(c) => c,
            };
            fb.set(xx, yy, pixel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_four_looks_with_mouse_properties_take_these_choices() {
        assert_eq!(scheme_label(Set::WinXp, default_scheme(Set::WinXp)), "Windows Default (system scheme)");
        assert_eq!(scheme_label(Set::Win2000, default_scheme(Set::Win2000)), "(None)");
        assert_eq!(scheme_label(Set::Win2000, 11), "Windows Black  (system scheme)");
        assert_eq!(scheme_label(Set::Win98, 3), "Windows Black");
        assert_eq!(schemes(Set::Win95), &["(None)", "Animated Hourglasses", "Windows Standard"]);
        assert_eq!(scheme_index(Set::Win95, "Windows Standard (large)"), None);
        assert_eq!(scheme_index(Set::Win98, "Hands 1"), None);
        assert_eq!(scheme_index(Set::WinXp, "3D Pointers"), None);
        assert_eq!(selected(Set::Win31, 16, false, 3, true), (Set::Win31, 4, 0));
        assert_eq!(selected(Set::Win7, 16, true, 3, true), (Set::Win7, super::super::SHARP + 16, 0));
        for set in [Set::Win95, Set::Win98, Set::Win2000, Set::WinXp] {
            assert_eq!(selected(set, 16, false, usize::MAX, false), (set, 4, default_scheme(set)));
            for (scheme, &name) in schemes(set).iter().enumerate() {
                assert_eq!(scheme_index(set, name), Some(scheme));
                assert_eq!(selected(set, 16, false, scheme, true), (set, 1, scheme));
                assert_eq!(selected(set, 6, false, scheme, false), (set, 2, scheme));
                for role in Role::ALL.into_iter().map(Some).chain([None]) {
                    let p = preview(set, scheme, role);
                    assert_eq!((p.w, p.h), (32, 32));
                    assert!(p.frames[0].iter().any(|&px| px != Px::Clear), "{set:?} {name} {role:?}");
                    let Some(role) = role else { continue };
                    let actual = chosen_picture(set, role, 1, scheme);
                    assert!((0..actual.w).contains(&actual.hot.0) && (0..actual.h).contains(&actual.hot.1));
                    assert!(actual.steps.iter().all(|&(f, t)| f < actual.frames.len() && t > 0));
                    if role == Role::Arrow {
                        assert!(!actual.is_animated(), "the arrow check needs stable pixels");
                    }
                }
            }
        }
    }

    #[test]
    fn the_scheme_picks_a_different_drawing_before_the_whole_factor_is_applied() {
        let count = |p: &Picture| p.frames[0].iter().filter(|&&px| px != Px::Clear).count();
        for set in [Set::Win98, Set::Win2000, Set::WinXp] {
            let large = scheme_index(set, "Windows Standard (large)").unwrap();
            let xl = scheme_index(set, "Windows Standard (extra large)").unwrap();
            let ordinary = chosen_picture(set, Role::Arrow, 1, 0);
            let bigger = chosen_picture(set, Role::Arrow, 1, large);
            let biggest = chosen_picture(set, Role::Arrow, 1, xl);
            assert!(count(&ordinary) < count(&bigger) && count(&bigger) < count(&biggest));
            let actual = chosen_picture(set, Role::Arrow, 4, xl);
            assert_eq!(actual.hot, super::super::hot_at(biggest.hot, 4));
            assert_eq!(count(&actual), 16 * count(&biggest));
        }
    }

    #[test]
    fn animations_keep_their_order_and_timing_and_inverted_ink_sees_the_selection() {
        let pc = Set::Win98;
        let animated = scheme_index(pc, "Animated Hourglasses").unwrap();
        let p = chosen_picture(pc, Role::Wait, 1, animated);
        assert_eq!((p.frames.len(), p.steps.len()), (15, 15));
        assert_ne!(p.frames[0], p.frames[1]);
        let inverted = scheme_index(pc, "Windows Inverted").unwrap();
        let p = preview(pc, inverted, Some(Role::Arrow));
        let i = p.frames[0].iter().position(|&px| px == Px::Invert).unwrap();
        let mut fb = Framebuffer::new(32, 32, 0xff000080);
        paint_preview(&mut fb, Rect::new(0, 0, 32, 32), pc, inverted, Some(Role::Arrow));
        assert_eq!(fb.get(i as i32 % 32, i as i32 / 32), 0xffffff7f);
    }
}
