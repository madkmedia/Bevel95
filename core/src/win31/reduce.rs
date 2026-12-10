//! A picture of today's Windows brought into Windows 3.1's 16 colors (2026-12-10, the person's first
//! live use of the 3.1 look: some pictures came out as an unreadable smear, a yellow blob or flat
//! shapes). Why they did: the old way took each pixel's nearest color by plain distance and dropped
//! every pixel less than half opaque, from whatever picture the window handed over (often a small
//! one, shrunk again). A soft shade between two of the 16 then became one flat color (a folder's
//! shading all yellow, a photo two flat blocks), and a light glyph made for a dark taskbar vanished
//! into the silver desktop.
//!
//! The reduction now, in order:
//! 1. The picture's largest member (the callers read it), shrunk with a box filter (each new pixel
//!    the average of what it covers, weighted by opacity: `Icon::downscaled`).
//! 2. A pixel at least half opaque stays with its own color; the rest is see-through (3.1's icons
//!    had only a mask). Soft edges are not laid over the desktop's silver: that made every edge pale.
//! 3. Each kept color is the nearest of the 16 by a distance close to how the eye sees it ("redmean"),
//!    or a 4 x 4 ordered (Bayer) pattern of two of its four nearest when that is much closer, as
//!    16-color Windows showed a 256-color picture (decisions.md, "16 Colors": Windows 95's and 98's
//!    dotted areas use the same pattern). A pattern must earn its place (it costs a share of how far
//!    apart its two colors are): a flat color stays plain, a gradient or a color halfway between two
//!    of the 16 becomes a pattern.
//! 4. The outline kept readable: when two fifths or more of the shape's edge is pale (white, silver,
//!    yellow, aqua, lime: a light glyph, a photo's light sky), the see-through pixels beside its pale
//!    edge become black, as 3.1's own icons drew their outlines; otherwise the silver desktop would
//!    swallow it.
//!
//! A picture that is already in the 16 colors with a plain mask (3.1's own, a 16-color drawing) is
//! only shrunk: no pattern, no outline.

use crate::colors16::VGA;
use crate::fb::Icon;

/// The 4 x 4 ordered pattern (`colors16`'s, the same numbers): a pixel takes the second color of
/// its pair when its number here is below the pair's share of 16.
const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// What a pattern costs: this share of how far apart its two colors are.
const PATTERN_COST: f32 = 0.3;

fn rgb_of(c: u32) -> [f32; 3] {
    [((c >> 16) & 0xFF) as f32, ((c >> 8) & 0xFF) as f32, (c & 0xFF) as f32]
}

/// How far apart two colors look ("redmean": red and blue weighed by how red the pair is, green
/// most), in the units of a channel.
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let rm = (a[0] + b[0]) / 2.0;
    let (dr, dg, db) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    ((2.0 + rm / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - rm) / 256.0) * db * db).sqrt()
}

/// How `color` is shown: the first of the 16, the second, and how many of 16 pixels take the second.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mix {
    a: usize,
    b: usize,
    share: u32,
}

/// The best way to show `color`: its nearest of the 16, or a pattern of two of its four nearest.
fn best_mix(color: [f32; 3]) -> Mix {
    let mut order: Vec<(f32, usize)> = (0..16).map(|i| (distance(color, rgb_of(VGA[i])), i)).collect();
    order.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (nearest_error, nearest) = order[0];
    let mut best = (nearest_error, Mix { a: nearest, b: nearest, share: 0 });
    for (x, &(_, a)) in order.iter().take(4).enumerate() {
        for &(_, b) in order.iter().take(4).skip(x + 1) {
            let (ca, cb) = (rgb_of(VGA[a]), rgb_of(VGA[b]));
            let cost = PATTERN_COST * distance(ca, cb);
            for share in 1..16u32 {
                let t = share as f32 / 16.0;
                let mixed = [0, 1, 2].map(|k| ca[k] + (cb[k] - ca[k]) * t);
                let error = distance(color, mixed) + cost;
                if error < best.0 {
                    best = (error, Mix { a, b, share });
                }
            }
        }
    }
    best.1
}

/// Whether pixel `p` (0xAARRGGBB) is plainly see-through or plainly one of the 16.
fn plain(p: u32) -> bool {
    let a = p >> 24;
    a == 0 || (a == 0xFF && VGA.contains(&(p & 0x00FF_FFFF)))
}

/// The pale colors of the 16 (white, silver, yellow, aqua, lime).
fn pale(p: u32) -> bool {
    matches!(p & 0x00FF_FFFF, 0xFFFFFF | 0xC0C0C0 | 0xFFFF00 | 0x00FFFF | 0x00FF00)
}

/// `picture` in 3.1's 16 colors at `size` x `size`: every pixel see-through (0) or one of the 16,
/// opaque.
pub fn reduce(picture: &Icon, size: i32) -> Icon {
    let small = picture.downscaled(size);
    if small.pixels.iter().all(|&p| plain(p)) {
        return Icon { width: small.width, height: small.height, pixels: small.pixels.iter().map(|&p| if p >> 24 == 0 { 0 } else { p }).collect() };
    }
    let (w, h) = (small.width, small.height);
    let mut out = vec![0u32; (w * h) as usize];
    let mut known: Vec<(u32, Mix)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let p = small.pixels[i];
            if p >> 24 < 0x80 {
                continue;
            }
            let key = p & 0x00FF_FFFF;
            let mix = match known.iter().find(|(k, _)| *k == key) {
                Some((_, m)) => *m,
                None => {
                    let m = best_mix(rgb_of(key));
                    if known.len() < 4096 {
                        known.push((key, m));
                    }
                    m
                }
            };
            let second = BAYER[(y & 3) as usize][(x & 3) as usize] < mix.share;
            out[i] = 0xFF00_0000 | VGA[if second { mix.b } else { mix.a }];
        }
    }
    outline_pale(&mut out, w, h);
    Icon { width: w, height: h, pixels: out }
}

/// The black outline round a light shape (step 4): only when at least two fifths of its edge (the
/// kept pixels beside a see-through one or the picture's border) are pale (a light glyph; a photo
/// whose sky came out silver).
fn outline_pale(out: &mut [u32], w: i32, h: i32) {
    let at = |v: &[u32], x: i32, y: i32| if x < 0 || y < 0 || x >= w || y >= h { 0 } else { v[(y * w + x) as usize] };
    const NEAR: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
    let snapshot = out.to_vec();
    let (mut edge, mut pale_edge) = (0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let p = at(&snapshot, x, y);
            if p != 0 && NEAR.iter().any(|&(dx, dy)| at(&snapshot, x + dx, y + dy) == 0) {
                edge += 1;
                pale_edge += usize::from(pale(p));
            }
        }
    }
    if edge == 0 || pale_edge * 5 < edge * 2 {
        return;
    }
    for y in 0..h {
        for x in 0..w {
            if at(&snapshot, x, y) == 0 && NEAR.iter().any(|&(dx, dy)| { let n = at(&snapshot, x + dx, y + dy); n != 0 && pale(n) }) {
                out[(y * w + x) as usize] = 0xFF00_0000;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_pixel_is_one_of_the_16(icon: &Icon) -> bool {
        icon.pixels.iter().all(|&p| p == 0 || (p >> 24 == 0xFF && VGA.contains(&(p & 0x00FF_FFFF))))
    }

    fn square(size: i32, f: impl Fn(i32, i32) -> u32) -> Icon {
        Icon { width: size, height: size, pixels: (0..size * size).map(|k| f(k % size, k / size)).collect() }
    }

    fn colors(icon: &Icon) -> Vec<u32> {
        let mut seen: Vec<u32> = icon.pixels.clone();
        seen.sort();
        seen.dedup();
        seen
    }

    #[test]
    fn a_picture_in_the_16_colors_is_only_shrunk() {
        for name in ["program/notepad", "program/winfile", "program/calc"] {
            let own = crate::win31::program_picture(name).unwrap();
            assert_eq!(reduce(&own, 32), own, "{name}");
        }
    }

    #[test]
    fn a_gradient_becomes_a_pattern() {
        let photo = square(256, |x, y| 0xFF00_0000 | (((x * 255 / 256) as u32) << 16) | (((y * 255 / 256) as u32) << 8) | 0x60);
        let r = reduce(&photo, 32);
        assert_eq!((r.width, r.height), (32, 32));
        assert!(every_pixel_is_one_of_the_16(&r));
        assert!(colors(&r).len() >= 4, "{}", colors(&r).len());
    }

    #[test]
    fn a_white_glyph_on_see_through_keeps_a_black_outline() {
        // A white disc on nothing (a glyph made for a dark taskbar).
        let glyph = square(64, |x, y| if (x - 32) * (x - 32) + (y - 32) * (y - 32) < 20 * 20 { 0xFFFF_FFFF } else { 0 });
        let r = reduce(&glyph, 32);
        assert!(every_pixel_is_one_of_the_16(&r));
        assert!(r.pixels.contains(&0xFFFF_FFFF));
        assert!(r.pixels.contains(&0xFF00_0000), "an outline");
        assert_eq!(r.pixels[0], 0, "the corners stay see-through");
    }

    #[test]
    fn a_dark_glyph_is_plain_black_and_gets_no_outline() {
        let glyph = square(64, |x, y| if (x - 32) * (x - 32) + (y - 32) * (y - 32) < 20 * 20 { 0xFF20_2428 } else { 0 });
        let r = reduce(&glyph, 32);
        assert_eq!(colors(&r), vec![0, 0xFF00_0000]);
    }

    #[test]
    fn a_flat_square_stays_plain() {
        assert!(reduce(&square(48, |_, _| 0xFF00_0080), 32).pixels.iter().all(|&p| p == 0xFF00_0080));
        // Today's blue accent (0078D4): one plain color (teal, as Windows 2000's nearest rule too),
        // no pattern and no outline round a square with soft edges.
        let soft = square(64, |x, y| if (4..60).contains(&x) && (4..60).contains(&y) { 0xFF00_78D4 } else if (3..61).contains(&x) && (3..61).contains(&y) { 0x8000_78D4 } else { 0 });
        let r = reduce(&soft, 32);
        assert_eq!(colors(&r), vec![0, 0xFF00_8080]);
    }

    #[test]
    fn a_color_between_two_of_the_16_is_a_pattern_of_them() {
        // Orange (FF8000), halfway between red and yellow: a pattern of the two, half each.
        let r = reduce(&square(32, |_, _| 0xFFFF_8000), 32);
        let red = r.pixels.iter().filter(|&&p| p == 0xFFFF_0000).count();
        let yellow = r.pixels.iter().filter(|&&p| p == 0xFFFF_FF00).count();
        assert_eq!(red + yellow, 1024);
        assert!((384..=640).contains(&red), "{red} red");
    }
}
