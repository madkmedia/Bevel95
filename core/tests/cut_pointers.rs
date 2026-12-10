//! Cuts each Windows' own default mouse pointers out of its files (decisions.md, "The look's mouse
//! pointers"): Windows 95's and 98's USER.EXE (16-bit, its CURSOR resources), Windows 2000's and
//! XP's user32.dll, Windows 7's `Cursors\aero_*.cur` / `.ani` (its default scheme, "Windows Aero")
//! and its user32.dll for the two roles that scheme leaves empty (the I-beam and the cross). The
//! files are the Reference PCs' and the project's own discs', private (BEVEL95_PRIVATE, else the
//! `private` folder above this checkout); the files are only read, as data.
//!
//! Two ignored tests: `list_pointer_resources` writes what each file holds to
//! `private/probes/pointers-20261208/resources.txt`; `cut_system_pointers` writes
//! `art/src/system_pointers.rs` and `art/assets/seven/pointer/*` (run only on request).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn private_dir() -> PathBuf {
    std::env::var_os("BEVEL95_PRIVATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("private"))
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A resource: its type, its id (numbers only here) and its bytes.
type Resources = BTreeMap<(u16, u16), Vec<u8>>;

const RT_CURSOR: u16 = 1;
const RT_GROUP_CURSOR: u16 = 12;
const RT_ANICURSOR: u16 = 21;

/// The resources of a 16-bit (NE) program file.
fn ne_resources(b: &[u8]) -> Resources {
    let ne = u32_at(b, 0x3C) as usize;
    assert_eq!(&b[ne..ne + 2], b"NE");
    let table = ne + u16_at(b, ne + 0x24) as usize;
    let shift = u16_at(b, table);
    let mut at = table + 2;
    let mut out = Resources::new();
    loop {
        let kind = u16_at(b, at);
        if kind == 0 {
            break;
        }
        let count = u16_at(b, at + 2) as usize;
        at += 8;
        for _ in 0..count {
            let offset = (u16_at(b, at) as usize) << shift;
            let length = (u16_at(b, at + 2) as usize) << shift;
            let id = u16_at(b, at + 6);
            if kind & 0x8000 != 0 && id & 0x8000 != 0 {
                let end = (offset + length).min(b.len());
                out.insert((kind & 0x7FFF, id & 0x7FFF), b[offset..end].to_vec());
            }
            at += 12;
        }
    }
    out
}

/// The resources of a 32-bit (PE) program file (numbered types and names, the first language).
fn pe_resources(b: &[u8]) -> Resources {
    let pe = u32_at(b, 0x3C) as usize;
    assert_eq!(&b[pe..pe + 4], b"PE\0\0");
    let sections = u16_at(b, pe + 6) as usize;
    let opt_size = u16_at(b, pe + 20) as usize;
    let opt = pe + 24;
    let magic = u16_at(b, opt);
    let dirs = if magic == 0x20B { opt + 112 } else { opt + 96 };
    let res_rva = u32_at(b, dirs + 2 * 8) as usize;
    let sec = opt + opt_size;
    let file_of = |rva: usize| -> usize {
        for i in 0..sections {
            let s = sec + i * 40;
            let va = u32_at(b, s + 12) as usize;
            let vsize = (u32_at(b, s + 8) as usize).max(u32_at(b, s + 16) as usize);
            let raw = u32_at(b, s + 20) as usize;
            if rva >= va && rva < va + vsize {
                return rva - va + raw;
            }
        }
        panic!("rva {rva:#x} outside the sections")
    };
    let root = file_of(res_rva);
    let entries = |dir: usize| -> Vec<(u32, u32)> {
        let n = u16_at(b, dir + 12) as usize + u16_at(b, dir + 14) as usize;
        (0..n).map(|i| (u32_at(b, dir + 16 + i * 8), u32_at(b, dir + 16 + i * 8 + 4))).collect()
    };
    let mut out = Resources::new();
    for (kind, sub) in entries(root) {
        if kind & 0x8000_0000 != 0 || sub & 0x8000_0000 == 0 {
            continue;
        }
        for (name, sub2) in entries(root + (sub & 0x7FFF_FFFF) as usize) {
            if name & 0x8000_0000 != 0 || sub2 & 0x8000_0000 == 0 {
                continue;
            }
            let langs = entries(root + (sub2 & 0x7FFF_FFFF) as usize);
            let Some(&(_, leaf)) = langs.first() else { continue };
            let leaf = root + leaf as usize;
            let rva = u32_at(b, leaf) as usize;
            let size = u32_at(b, leaf + 4) as usize;
            let at = file_of(rva);
            out.insert((kind as u16, name as u16), b[at..at + size].to_vec());
        }
    }
    out
}

/// One pixel of a pointer as Windows draws it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
enum Px {
    Clear,
    /// The screen inverted (AND 1, XOR white).
    Invert,
    /// A color, 0xAARRGGBB (straight alpha).
    Color(u32),
}

/// One picture of a pointer.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Image {
    w: usize,
    h: usize,
    hot: (u16, u16),
    bpp: u16,
    px: Vec<Px>,
}

/// A device-independent bitmap of a cursor (BITMAPINFOHEADER, palette, XOR bits, AND mask).
fn decode_dib(d: &[u8], hot: (u16, u16)) -> Image {
    assert_eq!(u32_at(d, 0), 40, "a BITMAPINFOHEADER");
    let w = u32_at(d, 4) as usize;
    let h = u32_at(d, 8) as usize / 2;
    let bpp = u16_at(d, 14);
    let mut colors = u32_at(d, 32) as usize;
    if colors == 0 && bpp <= 8 {
        colors = 1 << bpp;
    }
    let pal = 40;
    let xor = pal + colors * 4;
    let xor_stride = (w * bpp as usize).div_ceil(32) * 4;
    let and = xor + xor_stride * h;
    let and_stride = w.div_ceil(32) * 4;
    let has_alpha = bpp == 32 && (0..w * h).any(|i| d[xor + (i / w) * xor_stride + (i % w) * 4 + 3] != 0);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = h - 1 - y;
        for x in 0..w {
            let rgb: u32 = match bpp {
                1 | 4 | 8 => {
                    let bit = x * bpp as usize;
                    let v = (d[xor + row * xor_stride + bit / 8] >> (8 - bpp as usize - bit % 8)) as usize
                        & ((1 << bpp) - 1);
                    let p = pal + v * 4;
                    (u32::from(d[p + 2]) << 16) | (u32::from(d[p + 1]) << 8) | u32::from(d[p])
                }
                24 => {
                    let o = xor + row * xor_stride + x * 3;
                    (u32::from(d[o + 2]) << 16) | (u32::from(d[o + 1]) << 8) | u32::from(d[o])
                }
                32 => {
                    let o = xor + row * xor_stride + x * 4;
                    (u32::from(d[o + 3]) << 24)
                        | (u32::from(d[o + 2]) << 16)
                        | (u32::from(d[o + 1]) << 8)
                        | u32::from(d[o])
                }
                other => panic!("{other} bits per pixel"),
            };
            if has_alpha {
                px.push(if rgb >> 24 == 0 { Px::Clear } else { Px::Color(rgb) });
                continue;
            }
            let mask = d[and + row * and_stride + x / 8] >> (7 - x % 8) & 1;
            let rgb = rgb & 0xFF_FFFF;
            px.push(match (mask, rgb) {
                (1, 0) => Px::Clear,
                (1, 0xFF_FFFF) => Px::Invert,
                (1, other) => panic!("a pixel XORed with {other:06X}"),
                _ => Px::Color(0xFF00_0000 | rgb),
            });
        }
    }
    Image { w, h, hot, bpp, px }
}

/// A cursor resource (its hot spot, then the bitmap).
fn decode_cursor_resource(d: &[u8]) -> Image {
    decode_dib(&d[4..], (u16_at(d, 0), u16_at(d, 2)))
}

/// The cursor ids of a group, with each one's size and colors.
fn group_members(d: &[u8]) -> Vec<(u16, u16, u16, u16)> {
    let n = u16_at(d, 4) as usize;
    (0..n)
        .map(|i| {
            let e = 6 + i * 14;
            (u16_at(d, e + 12), u16_at(d, e), u16_at(d, e + 2) / 2, u16_at(d, e + 6))
        })
        .collect()
}

/// The images of a .cur file (or of one frame of an .ani).
fn decode_cur_file(d: &[u8]) -> Vec<Image> {
    assert_eq!(u16_at(d, 2), 2, "a cursor file");
    let n = u16_at(d, 4) as usize;
    (0..n)
        .map(|i| {
            let e = 6 + i * 16;
            let hot = (u16_at(d, e + 4), u16_at(d, e + 6));
            let size = u32_at(d, e + 8) as usize;
            let at = u32_at(d, e + 12) as usize;
            decode_dib(&d[at..at + size], hot)
        })
        .collect()
}

/// An animated pointer: its frames (each with every size), and its steps (frame, jiffies).
struct Animation {
    frames: Vec<Vec<Image>>,
    steps: Vec<(usize, u32)>,
}

fn decode_ani(d: &[u8]) -> Animation {
    assert_eq!(&d[0..4], b"RIFF");
    assert_eq!(&d[8..12], b"ACON");
    let mut frames = Vec::new();
    let (mut n_steps, mut rate_all, mut rates, mut seq) = (0usize, 0u32, None::<Vec<u32>>, None::<Vec<u32>>);
    let mut at = 12;
    while at + 8 <= d.len() {
        let id = &d[at..at + 4];
        let len = u32_at(d, at + 4) as usize;
        let body = &d[at + 8..at + 8 + len];
        match id {
            b"anih" => {
                n_steps = u32_at(body, 8) as usize;
                rate_all = u32_at(body, 28);
            }
            b"rate" => rates = Some((0..len / 4).map(|i| u32_at(body, i * 4)).collect()),
            b"seq " => seq = Some((0..len / 4).map(|i| u32_at(body, i * 4)).collect()),
            b"LIST" if &body[0..4] == b"fram" => {
                let mut p = 4;
                while p + 8 <= body.len() {
                    let l = u32_at(body, p + 4) as usize;
                    if &body[p..p + 4] == b"icon" {
                        frames.push(decode_cur_file(&body[p + 8..p + 8 + l]));
                    }
                    p += 8 + l + (l & 1);
                }
            }
            _ => {}
        }
        at += 8 + len + (len & 1);
    }
    let steps = (0..n_steps)
        .map(|i| {
            let frame = seq.as_ref().map_or(i, |s| s[i] as usize);
            let rate = rates.as_ref().map_or(rate_all, |r| r[i]);
            (frame, rate)
        })
        .collect();
    Animation { frames, steps }
}

/// The roles Windows has system pointers for (SetSystemCursor's OCR_ numbers), the name the art
/// uses and Windows 7's Aero file for it ("" where its scheme leaves the role to user32.dll).
const ROLES: &[(u16, &str, &str)] = &[
    (32512, "arrow", "aero_arrow.cur"),
    (32513, "ibeam", ""),
    (32514, "wait", "aero_busy.ani"),
    (32515, "cross", ""),
    (32516, "up", "aero_up.cur"),
    (32642, "size-nwse", "aero_nwse.cur"),
    (32643, "size-nesw", "aero_nesw.cur"),
    (32644, "size-we", "aero_ew.cur"),
    (32645, "size-ns", "aero_ns.cur"),
    (32646, "size-all", "aero_move.cur"),
    (32648, "no", "aero_unavail.cur"),
    (32649, "hand", "aero_link.cur"),
    (32650, "app-starting", "aero_working.ani"),
    (32651, "help", "aero_helpsel.cur"),
];

/// The five Windows: the art's name for the look, the file of its own pointers.
fn sources() -> Vec<(&'static str, PathBuf)> {
    let p = private_dir().join("probes");
    vec![
        ("Win95", p.join("file-icons/exes/win95/WINDOWS/SYSTEM/USER.EXE")),
        ("Win98", p.join("file-icons/exes/win98/WINDOWS/SYSTEM/USER.EXE")),
        ("Win2000", p.join("xp-programs/files/w2k/WINNT/system32/user32.dll")),
        ("WinXp", p.join("xp-icons/files/WINDOWS/system32/user32.dll")),
        ("Win7", p.join("pointers-20261208/files/win7/System32/user32.dll")),
        // Windows 3.1 (2026-12-10): its pointers are the display driver's, VGA.DRV's.
        ("Win31", p.join("win31-pc/files/WINDOWS/SYSTEM/VGA.DRV")),
    ]
}

fn resources_of(path: &Path) -> Resources {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    if u16_at(&b, 0) != 0x5A4D {
        panic!("{}: not a program file", path.display());
    }
    let off = u32_at(&b, 0x3C) as usize;
    if &b[off..off + 2] == b"NE" { ne_resources(&b) } else { pe_resources(&b) }
}

/// A picture as rows: `#` black, `o` white, `.` see-through, `~` inverted, `*` the hot spot,
/// letters for other colors.
fn ascii(img: &Image) -> Vec<String> {
    let mut others: Vec<u32> = Vec::new();
    (0..img.h)
        .map(|y| {
            (0..img.w)
                .map(|x| {
                    if (x, y) == (img.hot.0 as usize, img.hot.1 as usize) {
                        return '*';
                    }
                    match img.px[y * img.w + x] {
                        Px::Clear => '.',
                        Px::Invert => '~',
                        Px::Color(0xFF00_0000) => '#',
                        Px::Color(0xFFFF_FFFF) => 'o',
                        Px::Color(c) => {
                            let i = others.iter().position(|&o| o == c).unwrap_or_else(|| {
                                others.push(c);
                                others.len() - 1
                            });
                            (b'a' + (i % 26) as u8) as char
                        }
                    }
                })
                .collect()
        })
        .collect()
}

fn describe(img: &Image) -> String {
    let colors: std::collections::BTreeSet<Px> = img.px.iter().copied().collect();
    let kinds =
        if colors.iter().all(|p| matches!(p, Px::Clear | Px::Invert | Px::Color(0xFF00_0000) | Px::Color(0xFFFF_FFFF)))
        {
            "black/white/clear/invert".to_string()
        } else {
            format!("{} distinct", colors.len())
        };
    format!("{}x{} {}bpp hot {:?} {}", img.w, img.h, img.bpp, img.hot, kinds)
}

/// The resource group of each role in USER.EXE (95, 98) and user32.dll (2000, XP, 7): the same
/// order in all five (read off the pictures: arrow, I-beam, hourglass, cross, up arrow, the four
/// sizing arrows, the four-headed arrow, "no", arrow with hourglass, arrow with question mark,
/// the pen, then the hand where the Windows has one; then the icon square).
fn group_of(look: &str, role: &str) -> Option<u16> {
    // Windows 3.1's VGA.DRV numbers its groups by the roles' own OCR_ numbers; its four-headed
    // arrow is OCR_SIZE (32640). It has no "no", hand, arrow with hourglass or question mark.
    if look == "Win31" {
        return match role {
            "size-all" => Some(32640),
            "no" | "hand" | "app-starting" | "help" => None,
            _ => ROLES.iter().find(|r| r.1 == role).map(|r| r.0),
        };
    }
    let order = [
        "arrow",
        "ibeam",
        "wait",
        "cross",
        "up",
        "size-nwse",
        "size-nesw",
        "size-we",
        "size-ns",
        "size-all",
        "no",
        "app-starting",
        "help",
    ];
    if let Some(i) = order.iter().position(|r| *r == role) {
        return Some(100 + i as u16);
    }
    // 95's USER.EXE has no hand (its group 114 is the icon square): it shows its arrow there.
    (role == "hand" && look != "Win95").then_some(114)
}

/// What one role of one Windows shows: its pictures (one per size the file holds, the 32 first),
/// or the frames of an animation with their steps.
#[derive(Clone, PartialEq, Eq)]
struct Shown {
    /// frames[f][size]
    frames: Vec<Vec<Image>>,
    /// (frame, jiffies of 1/60 s); empty for a still picture.
    steps: Vec<(usize, u32)>,
    /// Where it was read: file, resource or member ids.
    source: String,
    /// The sizes the file held (before `trimmed`), the smaller first.
    sizes: Vec<usize>,
}

fn by_size(mut imgs: Vec<Image>) -> Vec<Image> {
    imgs.sort_by_key(|i| i.w);
    imgs
}

/// `s` cut to what it shows: each size to the smallest box holding every frame's visible pixels,
/// the hot spot moved with it (Windows 2000's and later user32 store the drawings 10 pixels in
/// from the corner of their 32 x 32, 95's and 98's USER.EXE at the corner: only this way can two
/// Windows' equal pointers be found equal). The bits per pixel are forgotten (what shows counts).
fn trimmed(mut s: Shown) -> Shown {
    s.sizes = s.frames[0].iter().map(|i| i.w).collect();
    let sizes = s.frames[0].len();
    for k in 0..sizes {
        let (w, h) = (s.frames[0][k].w, s.frames[0][k].h);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for f in &s.frames {
            for y in 0..h {
                for x in 0..w {
                    if f[k].px[y * w + x] != Px::Clear {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x + 1);
                        y1 = y1.max(y + 1);
                    }
                }
            }
        }
        for f in &mut s.frames {
            let img = &f[k];
            let px = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| img.px[y * w + x]).collect();
            let hot = (img.hot.0 - x0 as u16, img.hot.1 - y0 as u16);
            f[k] = Image { w: x1 - x0, h: y1 - y0, hot, bpp: 0, px };
        }
    }
    s
}

fn shown_of(look: &str, path: &Path, res: &Resources, role: &str, aero: &str) -> Option<Shown> {
    if look == "Win7" && !aero.is_empty() {
        let file = private_dir().join("probes/pointers-20261208/files/win7/Cursors").join(aero);
        let d = std::fs::read(&file).unwrap();
        let source = format!(
            "Windows 7 SP1 disc, install.wim image 4, Windows\\Cursors\\{aero} (the default scheme \"Windows Aero\")"
        );
        return Some(if aero.ends_with(".ani") {
            let a = decode_ani(&d);
            Shown { frames: a.frames.into_iter().map(by_size).collect(), steps: a.steps, source, sizes: Vec::new() }
        } else {
            Shown { frames: vec![by_size(decode_cur_file(&d))], steps: Vec::new(), source, sizes: Vec::new() }
        });
    }
    let group = group_of(look, role)?;
    let members = group_members(&res[&(RT_GROUP_CURSOR, group)]);
    let imgs = members.iter().map(|(m, ..)| decode_cursor_resource(&res[&(RT_CURSOR, *m)])).collect();
    let ids: Vec<String> = members.iter().map(|(m, ..)| m.to_string()).collect();
    let file = path.file_name().unwrap().to_string_lossy();
    Some(Shown {
        frames: vec![by_size(imgs)],
        steps: Vec::new(),
        source: format!("{file}, cursor group {group} (cursor {})", ids.join(", ")),
        sizes: Vec::new(),
    })
}

/// Whether every picture of `s` can be written as rows (no partial see-through).
fn as_rows(s: &Shown) -> bool {
    s.frames.iter().flatten().all(|i| {
        i.px.iter().all(|p| match p {
            Px::Color(c) => c >> 24 == 0xFF,
            _ => true,
        })
    })
}

fn rows_text(img: &Image, palette: &mut Vec<(u8, u32)>) -> Vec<String> {
    const LETTERS: &[u8] = b"abcdefghijklmnpqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..img.h)
        .map(|y| {
            (0..img.w)
                .map(|x| match img.px[y * img.w + x] {
                    Px::Clear => '.',
                    Px::Invert => '~',
                    Px::Color(0xFF00_0000) => '#',
                    Px::Color(0xFFFF_FFFF) => 'o',
                    Px::Color(c) => {
                        let rgb = c & 0xFF_FFFF;
                        let ch = palette.iter().find(|(_, p)| *p == rgb).map(|(ch, _)| *ch).unwrap_or_else(|| {
                            let ch = LETTERS[palette.len()];
                            palette.push((ch, rgb));
                            ch
                        });
                        ch as char
                    }
                })
                .collect()
        })
        .collect()
}

fn rgba_bytes(imgs: &[&Image]) -> Vec<u8> {
    let mut out = Vec::new();
    for img in imgs {
        for p in &img.px {
            let c = match p {
                Px::Clear => 0,
                Px::Color(c) => *c,
                Px::Invert => panic!("an inverted pixel in a picture with alpha"),
            };
            out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8]);
        }
    }
    out
}

const LOOKS: [&str; 6] = ["Win95", "Win98", "Win2000", "WinXp", "Win7", "Win31"];

fn look_title(look: &str) -> &'static str {
    match look {
        "Win95" => "Windows 95",
        "Win98" => "Windows 98",
        "Win2000" => "Windows 2000",
        "WinXp" => "Windows XP",
        "Win31" => "Windows 3.1",
        _ => "Windows 7",
    }
}

/// Cuts every role of every look into `art/src/system_pointers.rs` (and Windows 7's pictures with
/// alpha into `art/assets/seven/pointer/`), each picture once: where two Windows' pictures, masks
/// and hot spots are equal pixel for pixel, both looks point at one entry. Also writes the
/// comparison table to `private/probes/pointers-20261208/comparison.txt`.
#[test]
#[ignore]
fn cut_system_pointers() {
    let art = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("art");
    let assets = art.join("assets/seven/pointer");
    std::fs::create_dir_all(&assets).unwrap();
    // (role, look) -> what it shows
    let mut table: BTreeMap<(usize, usize), Shown> = BTreeMap::new();
    for (li, (look, path)) in sources().into_iter().enumerate() {
        let res = resources_of(&path);
        for (ri, (_, role, aero)) in ROLES.iter().enumerate() {
            if let Some(s) = shown_of(look, &path, &res, role, aero) {
                table.insert((ri, li), trimmed(s));
            }
        }
    }
    let mut code = String::new();
    let mut entries = String::new();
    let mut compare = String::new();
    writeln!(compare, "role x Windows: own = a picture of its own; = X: identical (pixels, mask, hot spot, sizes) to X's; arrow: has none, shows its arrow").unwrap();
    for (ri, (ocr, role, _)) in ROLES.iter().enumerate() {
        let mut line = format!("{role:<13} ({ocr})");
        // Each distinct picture once, with the looks that show it.
        let mut groups: Vec<(Shown, Vec<usize>)> = Vec::new();
        for (li, look) in LOOKS.iter().enumerate() {
            let Some(s) = table.get(&(ri, li)) else {
                write!(line, " | {look}: its arrow").unwrap();
                continue;
            };
            let same = groups.iter_mut().find(|(g, _)| g.frames == s.frames && g.steps == s.steps);
            match same {
                Some((_, looks)) => {
                    write!(line, " | {look}: = {}", LOOKS[looks[0]]).unwrap();
                    looks.push(li);
                }
                None => {
                    let kind = if s.steps.is_empty() { "own" } else { "own, animated" };
                    write!(line, " | {look}: {kind}").unwrap();
                    groups.push((s.clone(), vec![li]));
                }
            }
        }
        writeln!(compare, "{line}").unwrap();
        for (s, looks) in groups {
            let first = LOOKS[looks[0]];
            let looks_code: Vec<String> = looks.iter().map(|&l| format!("Look::{}", LOOKS[l])).collect();
            let looks_code = looks_code.join(", ");
            let titles: Vec<&str> = looks.iter().map(|&l| look_title(LOOKS[l])).collect();
            let sizes: Vec<String> = s.sizes.iter().map(|w| w.to_string()).collect();
            let hots: Vec<String> = s.frames[0]
                .iter()
                .map(|i| format!("0x{:02X}{:02X}_{:02X}{:02X}", i.w, i.h, i.hot.0, i.hot.1))
                .collect();
            let hot_text: Vec<String> = s.frames[0]
                .iter()
                .zip(&s.sizes)
                .map(|(i, full)| {
                    format!("({}, {}) in the {}x{} cut of the {full}-pixel picture", i.hot.0, i.hot.1, i.w, i.h)
                })
                .collect();
            let name = format!("{}_{}", role.to_uppercase().replace('-', "_"), first.to_uppercase());
            writeln!(code, "// {role} of {}: {}; hot spot {}.", titles.join(", "), s.source, hot_text.join(", "))
                .unwrap();
            if as_rows(&s) {
                assert!(s.steps.is_empty(), "an animation written as rows");
                for (k, img) in s.frames[0].iter().enumerate() {
                    let suffix = if k == 0 { String::new() } else { format!("_{}", sizes[k]) };
                    let mut palette = Vec::new();
                    let rows = rows_text(img, &mut palette);
                    let pal: Vec<String> =
                        palette.iter().map(|(ch, c)| format!("(b'{}', 0x{c:06X})", *ch as char)).collect();
                    writeln!(
                        code,
                        "#[rustfmt::skip]\nconst {name}{suffix}: Rows = Rows {{ w: {}, h: {}, palette: &[{}], rows: &[",
                        img.w,
                        img.h,
                        pal.join(", ")
                    )
                    .unwrap();
                    for r in rows {
                        writeln!(code, "    \"{r}\",").unwrap();
                    }
                    writeln!(code, "] }};\n").unwrap();
                    let what = if k == 0 { format!("pointer/{role}") } else { format!("pointer/{role}-{}", sizes[k]) };
                    writeln!(entries, "    Entry {{ what: \"{what}\", looks: &[{looks_code}], depth: TrueColor, art: Art::Rows(&{name}{suffix}) }},").unwrap();
                }
                writeln!(entries, "    Entry {{ what: \"pointer/{role}/hot\", looks: &[{looks_code}], depth: TrueColor, art: Art::Colors(&[{}]) }},", hots.join(", ")).unwrap();
            } else {
                assert_eq!(looks, vec![4], "pictures with alpha are Windows 7's only");
                for (k, w) in sizes.iter().enumerate() {
                    let frames: Vec<&Image> = s.frames.iter().map(|f| &f[k]).collect();
                    let file = if k == 0 { format!("{role}.rgba") } else { format!("{role}-{w}.rgba") };
                    std::fs::write(assets.join(&file), rgba_bytes(&frames)).unwrap();
                    let what =
                        if k == 0 { format!("seven/pointer/{role}") } else { format!("seven/pointer/{role}-{w}") };
                    writeln!(
                        entries,
                        "    // The {w}-pixel picture cut to {}x{}, {} frame(s), R G B A (straight alpha).",
                        frames[0].w,
                        frames[0].h,
                        frames.len()
                    )
                    .unwrap();
                    writeln!(entries, "    Entry {{ what: \"{what}\", looks: &[{looks_code}], depth: TrueColor, art: Art::Bytes(include_bytes!(\"../assets/seven/pointer/{file}\")) }},").unwrap();
                }
                writeln!(entries, "    Entry {{ what: \"seven/pointer/{role}/hot\", looks: &[{looks_code}], depth: TrueColor, art: Art::Colors(&[{}]) }},", hots.join(", ")).unwrap();
                if !s.steps.is_empty() {
                    let steps: Vec<String> = s.steps.iter().map(|(f, j)| format!("0x{:04X}_{j:04X}", f)).collect();
                    writeln!(entries, "    Entry {{ what: \"seven/pointer/{role}/steps\", looks: &[{looks_code}], depth: TrueColor, art: Art::Colors(&[{}]) }},", steps.join(", ")).unwrap();
                }
            }
        }
    }
    let head = "//! Each Windows' own default mouse pointers (what a fresh install shows with no pointer scheme\n\
//! chosen), for the look's pointers over the whole screen while Bevel95 runs (`core::pointers`).\n\
//! Cut by `core/tests/cut_pointers.rs` (`cut_system_pointers`) from the files of the project's own\n\
//! Windows: 95's and 98's USER.EXE, 2000's and XP's user32.dll (their CURSOR resources: 32 x 32,\n\
//! one bit), Windows 7's default scheme (\"Windows Aero\": `Cursors\\aero_*`, 32 and 48 pixels with\n\
//! alpha, in `assets/seven/pointer`) and its user32.dll for the two roles that scheme leaves to it\n\
//! (the I-beam and the cross), and Windows 3.1's display driver VGA.DRV (2026-12-10). Where two\n\
//! Windows had the same picture, mask and hot spot, the entry answers for both. The private list of\n\
//! sources is `private/art-inventory.md`.\n\
//!\n\
//! Rows: `#` black, `o` white, `.` see-through, `~` the screen inverted, other letters the\n\
//! palette's colors. Each picture is cut to the box of its visible pixels (Windows 2000's and later\n\
//! user32 store theirs 10 pixels in from the corner of 32 x 32). `.../hot`: for each size the\n\
//! file held (the smaller first), its width, height and hot spot, one byte each from the top:\n\
//! 0xWWHH_XXYY. `.../steps`: an animation's steps, frame * 65536 + its time in 1/60 s.\n\n\
use crate::Depth::TrueColor;\nuse crate::{Art, Entry, Look, Rows};\n\n";
    let out = format!("{head}{code}#[rustfmt::skip]\npub(crate) const ENTRIES: &[Entry] = &[\n{entries}];\n");
    std::fs::write(art.join("src/system_pointers.rs"), out).unwrap();
    let path = private_dir().join("probes/pointers-20261208/comparison.txt");
    std::fs::write(&path, compare).unwrap();
    println!("wrote art/src/system_pointers.rs and {}", path.display());
}

#[test]
#[ignore]
fn list_pointer_resources() {
    let mut out = String::new();
    for (look, path) in sources() {
        let res = resources_of(&path);
        writeln!(out, "== {look}").unwrap();
        for (&(kind, id), data) in &res {
            match kind {
                RT_GROUP_CURSOR => {
                    let members = group_members(data);
                    let mut line = format!("group cursor {id}:");
                    for (m, w, h, bpp) in members {
                        let img = res
                            .get(&(RT_CURSOR, m))
                            .map(|d| describe(&decode_cursor_resource(d)))
                            .unwrap_or_else(|| "missing".into());
                        write!(line, " [#{m} {w}x{h} {bpp}bpp: {img}]").unwrap();
                    }
                    writeln!(out, "{line}").unwrap();
                    for (m, ..) in group_members(data) {
                        if let Some(d) = res.get(&(RT_CURSOR, m)) {
                            let img = decode_cursor_resource(d);
                            if img.w == 32 {
                                for row in ascii(&img) {
                                    writeln!(out, "    {row}").unwrap();
                                }
                            }
                        }
                    }
                }
                RT_ANICURSOR => {
                    let a = decode_ani(data);
                    writeln!(
                        out,
                        "animated cursor {id}: {} frames, steps {:?}, first {}",
                        a.frames.len(),
                        a.steps,
                        describe(&a.frames[0][0])
                    )
                    .unwrap();
                }
                _ => {}
            }
        }
    }
    let dir = private_dir().join("probes/pointers-20261208/files/win7/Cursors");
    writeln!(out, "== Win7 Aero files").unwrap();
    for (_, role, file) in ROLES {
        if file.is_empty() {
            continue;
        }
        let d = std::fs::read(dir.join(file)).unwrap();
        if file.ends_with(".ani") {
            let a = decode_ani(&d);
            let sizes: Vec<String> = a.frames[0].iter().map(describe).collect();
            writeln!(out, "{role} {file}: {} frames, steps {:?}, sizes {sizes:?}", a.frames.len(), a.steps).unwrap();
        } else {
            let sizes: Vec<String> = decode_cur_file(&d).iter().map(describe).collect();
            writeln!(out, "{role} {file}: {sizes:?}").unwrap();
        }
    }
    let path = private_dir().join("probes/pointers-20261208/resources.txt");
    std::fs::write(&path, out).unwrap();
    println!("wrote {}", path.display());
}
