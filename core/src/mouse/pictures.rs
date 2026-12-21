//! The Mouse control panel's small pictures. The test uses the closed
//! box and the raised jack from the original animation.
use crate::art::{self, Look};
use crate::colors16::{self, VGA};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::theme::{Depth, Era, Theme, rgb};
use std::sync::LazyLock;

/// VGA cyan was the transparent key. A row can begin in the low half
/// of a byte, since the diagram's bitmap is 83 pixels wide.
fn draw(fb: &mut Framebuffer, x: i32, y: i32, width: usize, pixels: &[u8], palette: &[u32]) {
    for (i, index) in pixels.iter().flat_map(|&b| [b >> 4, b & 15]).enumerate() {
        if index != 14 {
            fb.set(x + (i % width) as i32, y + (i / width) as i32, rgb(palette[index as usize]));
        }
    }
}

pub(super) fn mouse(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32, swapped: bool) {
    const FIRST: &[u8] = art::exactly::<3320>("mouse/buttons", Look::Win95);
    const LATER: &[u8] = art::exactly::<3320>("mouse/buttons", Look::Win98);
    let pixels = if theme.era == Era::Win95 { FIRST } else { LATER };
    // The source marks the left and right buttons in magenta and yellow,
    // with two darker shades along their edges. Assign highlight to the primary.
    let mut palette = VGA;
    let (primary, other) = if swapped { (11, 13) } else { (13, 11) };
    palette[primary] = if theme.colors.luna { crate::luna_controls::SELECTION } else { theme.colors.flash_face };
    palette[other] = theme.colors.flash_text;
    for i in [primary, other] {
        palette[i - 8] = colors16::line(theme, rgb((palette[i] & 0xfefefe) >> 1));
    }
    draw(fb, x, y, 83, pixels, &palette);
}

pub(super) fn test(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32, open: bool) {
    if theme.colors.luna {
        const SHUT: &[u8] = art::exactly::<512>("mouse/closed", Look::WinXp);
        const OPEN: &[u8] = art::exactly::<512>("mouse/open", Look::WinXp);
        draw(fb, x, y, 32, if open { OPEN } else { SHUT }, &VGA);
        return;
    }
    const JACK: &[u8] = art::exactly::<1536>("mouse/open", Look::Win95);
    const OPEN: [&[u8]; 3] = [JACK, JACK, art::exactly::<1536>("mouse/open", Look::Win2000)];
    const CLOSED: [&[u8]; 3] = [
        art::exactly::<1536>("mouse/closed", Look::Win95),
        art::exactly::<1536>("mouse/closed", Look::Win98),
        art::exactly::<1536>("mouse/closed", Look::Win2000),
    ];
    let pixels = if open { OPEN } else { CLOSED }[theme.era as usize];
    draw(fb, x, y, 48, pixels, &VGA);
}

pub(super) fn speed(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32) {
    const SPEED: &[u8] = art::exactly::<512>("mouse/speed", Look::Win95);
    const XP: &[u8] = art::exactly::<512>("mouse/speed", Look::WinXp);
    draw(fb, x, y, 32, if theme.colors.luna { XP } else { SPEED }, &VGA);
}

pub(super) fn trails(fb: &mut Framebuffer, _theme: &Theme, x: i32, y: i32) {
    const TRAILS: &[u8] = art::exactly::<512>("mouse/trails", Look::Win95);
    draw(fb, x, y, 32, TRAILS, &VGA);
}

pub(super) fn snap(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32) {
    const SNAP: &[u8] = art::exactly::<512>("mouse/snap", Look::Win2000);
    const XP: &[u8] = art::exactly::<512>("mouse/snap", Look::WinXp);
    draw(fb, x, y, 32, if theme.colors.luna { XP } else { SNAP }, &VGA);
}

pub(super) fn hide(fb: &mut Framebuffer, _theme: &Theme, x: i32, y: i32) {
    const HIDE: &[u8] = art::exactly::<512>("mouse/hide", Look::WinXp);
    draw(fb, x, y, 32, HIDE, &VGA);
}

pub(super) fn locate(fb: &mut Framebuffer, _theme: &Theme, x: i32, y: i32) {
    const LOCATE: &[u8] = art::exactly::<512>("mouse/locate", Look::WinXp);
    draw(fb, x, y, 32, LOCATE, &VGA);
}

pub(super) fn xp_track(fb: &mut Framebuffer, x: i32, y: i32, width: i32) {
    const TRACK: &[u8] = art::exactly::<100>("mouse/track", Look::WinXp);
    static IMAGE: LazyLock<Icon> = LazyLock::new(|| crate::luna::icon_of(TRACK, 5));
    crate::xp::paint_part(fb, &IMAGE, 1, 0, (2, 2, 2, 2), Rect::new(x, y, width, 4), false);
}

pub(super) fn xp_thumb(fb: &mut Framebuffer, x: i32, y: i32, disabled: bool, focused: bool) {
    const THUMB: &[u8] = art::exactly::<4620>("mouse/thumb", Look::WinXp);
    static IMAGE: LazyLock<Icon> = LazyLock::new(|| crate::luna::icon_of(THUMB, 11));
    let row = if disabled {
        4
    } else if focused {
        3
    } else {
        0
    };
    crate::xp::paint_part(fb, &IMAGE, 5, row, (0, 0, 0, 0), Rect::new(x, y, 11, 21), false);
}

pub(super) fn folder(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32) {
    const FILES: &[u8] = art::exactly::<512>("mouse/files", Look::Win2000);
    const FILES16: &[u8] = art::exactly::<512>("mouse/files16", Look::Win2000);
    const PALETTE: &[u32] = art::colors("mouse/files-palette", Look::Win2000);
    if theme.depth == Depth::Sixteen {
        draw(fb, x, y, 32, FILES16, &VGA);
    } else {
        // In icon 37 even the masked pixels have a nonzero XOR plane.
        // Over the default 2000 face D4D0C8 they come out D0D4CC.
        if theme.depth == Depth::TrueColor {
            fb.fill(crate::fb::Rect::new(x, y, 32, 32), theme.colors.face ^ PALETTE[0]);
        }
        draw(fb, x, y, 32, FILES, PALETTE);
    }
}
