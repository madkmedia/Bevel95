//! Cuts Windows 3.1's own pictures out of the 3.1 Reference PC's files (decisions.md, "Windows 3.1
//! look"): VGA.DRV's bitmaps (the window frame's boxes and arrows, the scroll arrows, check boxes and
//! option buttons, the menu's marks), its icons (the message boxes') and the programs' icons
//! (PROGMAN.EXE, the accessories' and games' own files). The files are private (BEVEL95_PRIVATE,
//! else the `private` folder above this checkout) and only read, as data.
//!
//! Two ignored tests: `list_win31_icons` photographs every icon group of every file into
//! `private/probes/win31-pc/icons/` (to choose from); `cut_win31_art` writes `art/src/win31.rs`
//! (run only on request).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use bevel_core::fb::Framebuffer;

fn private_dir() -> PathBuf {
    std::env::var_os("BEVEL95_PRIVATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("private"))
}

fn windows_dir() -> PathBuf {
    private_dir().join("probes/win31-pc/files/WINDOWS")
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A resource's id: a number, or a name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Id {
    Num(u16),
    Name(String),
}

/// The resources of a 16-bit (NE) program file: (type, id) -> bytes (numbered types only).
fn ne_resources(b: &[u8]) -> BTreeMap<(u16, Id), Vec<u8>> {
    let ne = u32_at(b, 0x3C) as usize;
    assert_eq!(&b[ne..ne + 2], b"NE");
    let table = ne + u16_at(b, ne + 0x24) as usize;
    let shift = u16_at(b, table);
    let mut at = table + 2;
    let mut out = BTreeMap::new();
    if shift > 16 {
        return out;
    }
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
            if kind & 0x8000 != 0 {
                let id = if id & 0x8000 != 0 {
                    Id::Num(id & 0x7FFF)
                } else {
                    let q = table + id as usize;
                    Id::Name(String::from_utf8_lossy(&b[q + 1..q + 1 + b[q] as usize]).into_owned())
                };
                let end = (offset + length).min(b.len());
                out.insert((kind & 0x7FFF, id), b[offset..end].to_vec());
            }
            at += 12;
        }
    }
    out
}

/// One pixel: a color 0xRRGGBB, see-through, or the screen inverted (an icon's mask).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Px {
    Color(u32),
    Clear,
    Invert,
}

struct Image {
    w: usize,
    h: usize,
    px: Vec<Px>,
}

/// A bitmap resource: BITMAPINFOHEADER (40) or BITMAPCOREHEADER (12), 1 or 4 bits a pixel; or an
/// icon's (the height doubled, the AND mask after the colors).
fn decode(d: &[u8], icon: bool) -> Option<Image> {
    let hs = u32_at(d, 0) as usize;
    let (w, h, bpp, pal_entry) = match hs {
        40 => (u32_at(d, 4) as usize, u32_at(d, 8) as usize, u16_at(d, 14), 4),
        12 => (u16_at(d, 4) as usize, u16_at(d, 6) as usize, u16_at(d, 10), 3),
        _ => return None,
    };
    let h = if icon { h / 2 } else { h };
    let colors = if hs == 40 && u32_at(d, 32) != 0 { u32_at(d, 32) as usize } else { 1 << bpp };
    let pal = hs;
    let bits = pal + colors * pal_entry;
    let stride = (w * bpp as usize).div_ceil(32) * 4;
    let mask = bits + stride * h;
    let mstride = w.div_ceil(32) * 4;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = h - 1 - y;
        for x in 0..w {
            let bit = x * bpp as usize;
            let v = (d[bits + row * stride + bit / 8] >> (8 - bpp as usize - bit % 8)) as usize & ((1 << bpp) - 1);
            let p = pal + v * pal_entry;
            let rgb = (u32::from(d[p + 2]) << 16) | (u32::from(d[p + 1]) << 8) | u32::from(d[p]);
            let m = icon && d[mask + row * mstride + x / 8] >> (7 - x % 8) & 1 == 1;
            px.push(match (m, rgb) {
                (false, c) => Px::Color(c),
                (true, 0) => Px::Clear,
                (true, _) => Px::Invert,
            });
        }
    }
    Some(Image { w, h, px })
}

/// The 32 x 32 member of an icon group the 3.1 Reference PC's VGA screen showed: the LAST 16-color
/// one (VGA.DRV's message-box icons hold a bright drawing, a one-bit one and a dark drawing, and
/// the screen showed the dark: the stop sign maroon, the "i" navy, captures 12 and 67).
/// A group whose last member is a one-bit drawing (WINMINE.EXE's: black and white) gives its
/// 16-color member: the one whose directory entry says 16 colors (capture 16: Minesweeper's mine in
/// gray and silver in Program Manager).
fn group_icon(res: &BTreeMap<(u16, Id), Vec<u8>>, group: &Id) -> Option<Image> {
    let g = res.get(&(14, group.clone()))?;
    let n = u16_at(g, 4) as usize;
    let member = |i: usize| {
        let e = 6 + i * 14;
        let id = u16_at(g, e + 12);
        let img = decode(res.get(&(3, Id::Num(id)))?, true)?;
        (img.w == 32 && img.h == 32).then_some((g[e + 2], img))
    };
    let last = (0..n).rev().find_map(member)?;
    if last.0 == 2 && let Some((_, img)) = (0..n).rev().filter_map(member).find(|(colors, _)| *colors == 16) {
        return Some(img);
    }
    Some(last.1)
}

/// Windows' 16 colors, a letter each (the rows' palette).
const LETTERS: [(u8, u32); 16] = [
    (b'k', 0x000000),
    (b'r', 0x800000),
    (b'g', 0x008000),
    (b'y', 0x808000),
    (b'n', 0x000080),
    (b'm', 0x800080),
    (b'c', 0x008080),
    (b's', 0xC0C0C0),
    (b'd', 0x808080),
    (b'R', 0xFF0000),
    (b'G', 0x00FF00),
    (b'Y', 0xFFFF00),
    (b'B', 0x0000FF),
    (b'M', 0xFF00FF),
    (b'C', 0x00FFFF),
    (b'w', 0xFFFFFF),
];

fn letter(p: Px) -> char {
    match p {
        Px::Clear => '.',
        Px::Invert => '~',
        Px::Color(c) => LETTERS.iter().find(|(_, v)| *v == c).map(|(l, _)| *l as char).unwrap_or_else(|| panic!("a color outside the 16: {c:06X}")),
    }
}

fn file(name: &str) -> BTreeMap<(u16, Id), Vec<u8>> {
    let path = windows_dir().join(name);
    let path = if path.exists() { path } else { windows_dir().join("SYSTEM").join(name) };
    ne_resources(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// Every icon group of every program file, photographed (each icon at 4x on gray, its id under it).
#[test]
#[ignore]
fn list_win31_icons() {
    let out = private_dir().join("probes/win31-pc/icons");
    std::fs::create_dir_all(&out).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(windows_dir())
        .unwrap()
        .chain(std::fs::read_dir(windows_dir().join("SYSTEM")).unwrap())
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".EXE") || n.ends_with(".DLL") || n.ends_with(".DRV"))
        .collect();
    names.sort();
    let mut text = String::new();
    for name in names {
        let path = if windows_dir().join(&name).exists() { windows_dir().join(&name) } else { windows_dir().join("SYSTEM").join(&name) };
        let bytes = std::fs::read(&path).unwrap();
        if bytes.len() < 0x40 || u32_at(&bytes, 0x3C) as usize + 2 > bytes.len() || &bytes[u32_at(&bytes, 0x3C) as usize..u32_at(&bytes, 0x3C) as usize + 2] != b"NE" {
            continue;
        }
        let Ok(res) = std::panic::catch_unwind(|| ne_resources(&bytes)) else { continue };
        let groups: Vec<Id> = res.keys().filter(|(k, _)| *k == 14).map(|(_, id)| id.clone()).collect();
        if groups.is_empty() {
            continue;
        }
        let cols = 8;
        let rows = groups.len().div_ceil(cols);
        let mut fb = Framebuffer::new((cols * 40) as i32, (rows * 40) as i32, 0xFFC0C0C0);
        for (i, g) in groups.iter().enumerate() {
            writeln!(text, "{name} #{i}: {g:?}").unwrap();
            let Some(img) = group_icon(&res, g) else { continue };
            let (ox, oy) = ((i % cols) * 40 + 4, (i / cols) * 40 + 4);
            for y in 0..32 {
                for x in 0..32 {
                    if let Px::Color(c) = img.px[y * 32 + x] {
                        fb.set((ox + x) as i32, (oy + y) as i32, 0xFF00_0000 | c);
                    }
                }
            }
        }
        let mut png = Vec::new();
        let mut enc = png::Encoder::new(&mut png, fb.width as u32, fb.height as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
        w.write_image_data(&data).unwrap();
        w.finish().unwrap();
        std::fs::write(out.join(format!("{name}.png")), png).unwrap();
    }
    std::fs::write(out.join("groups.txt"), text).unwrap();
}

/// VGA.DRV's bitmaps Bevel95 draws with: (OBM_ number, the art's name).
const BITMAPS: &[(u16, &str)] = &[
    (32754, "close"),
    (32749, "reduce"),
    (32748, "zoom"),
    (32747, "restore"),
    (32746, "reduce-down"),
    (32745, "zoom-down"),
    (32744, "restore-down"),
    (32753, "up"),
    (32752, "down"),
    (32751, "right"),
    (32750, "left"),
    (32743, "up-down"),
    (32742, "down-down"),
    (32741, "right-down"),
    (32740, "left-down"),
    (32737, "up-gray"),
    (32736, "down-gray"),
    (32735, "right-gray"),
    (32734, "left-gray"),
    (32739, "menu-arrow"),
    (32738, "combo"),
    (32760, "check"),
    (32759, "check-boxes"),
    (32761, "size-box"),
    (32758, "button-corners"),
];

/// The icons: (file, group, the art's name).
const ICONS: &[(&str, Id, &str)] = &[];

fn icons() -> Vec<(&'static str, Id, &'static str)> {
    let n = |f: &'static str, id: u16, what: &'static str| (f, Id::Num(id), what);
    let s = |f: &'static str, id: &str, what: &'static str| (f, Id::Name(id.to_string()), what);
    let mut v = vec![
        n("VGA.DRV", 32513, "icon/stop"),
        n("VGA.DRV", 32514, "icon/question"),
        n("VGA.DRV", 32515, "icon/exclamation"),
        n("VGA.DRV", 32516, "icon/information"),
    ];
    v.extend(PROGRAM_ICONS.iter().map(|&(f, id, what)| match id {
        IconId::N(i) => n(f, i, what),
        IconId::S(name) => s(f, name, what),
    }));
    v.extend(ICONS.iter().cloned());
    v
}

#[derive(Clone, Copy)]
enum IconId {
    N(u16),
    S(&'static str),
}

/// The programs' icons as Program Manager and the desktop show them (chosen from
/// `list_win31_icons`' photographs).
const PROGRAM_ICONS: &[(&str, IconId, &str)] = &[
    // Program Manager's own: a group as an icon, a Windows program without an icon of its own, the
    // MS-DOS Prompt, a DOS program, Program Manager minimized.
    ("PROGMAN.EXE", IconId::N(1), "program/group"),
    ("PROGMAN.EXE", IconId::N(2), "program/window"),
    ("PROGMAN.EXE", IconId::S("MSDOSICON"), "program/msdos"),
    ("PROGMAN.EXE", IconId::N(6), "program/dos"),
    ("PROGMAN.EXE", IconId::N(3), "program/progman"),
    ("WINFILE.EXE", IconId::N(200), "program/winfile"),
    ("CONTROL.EXE", IconId::N(1001), "program/control"),
    ("NOTEPAD.EXE", IconId::N(1), "program/notepad"),
    ("CALC.EXE", IconId::S("SC"), "program/calc"),
    ("PBRUSH.EXE", IconId::S("PBRUSH"), "program/pbrush"),
    ("WRITE.EXE", IconId::S("MW_ICON"), "program/write"),
    ("CARDFILE.EXE", IconId::N(1), "program/cardfile"),
    ("CALENDAR.EXE", IconId::N(1), "program/calendar"),
    ("CLOCK.EXE", IconId::S("CCKK"), "program/clock"),
    ("TERMINAL.EXE", IconId::N(255), "program/terminal"),
    ("RECORDER.EXE", IconId::S("RECORDER"), "program/recorder"),
    ("CHARMAP.EXE", IconId::N(111), "program/charmap"),
    ("MPLAYER.EXE", IconId::N(10), "program/mplayer"),
    ("SOUNDREC.EXE", IconId::N(1), "program/soundrec"),
    ("PACKAGER.EXE", IconId::N(1), "program/packager"),
    ("CLIPBRD.EXE", IconId::S("CLIPBOARD"), "program/clipbrd"),
    ("PRINTMAN.EXE", IconId::N(1), "program/printman"),
    ("PIFEDIT.EXE", IconId::N(1), "program/pifedit"),
    ("SETUP.EXE", IconId::N(4700), "program/setup"),
    ("WINMINE.EXE", IconId::N(100), "program/winmine"),
    ("SOL.EXE", IconId::S("SOL"), "program/sol"),
    ("WINHELP.EXE", IconId::N(4000), "program/winhelp"),
    // Registry Editor (2026-12-10: today's regedit.exe under the 3.1 look).
    ("REGEDIT.EXE", IconId::N(4097), "program/regedit"),
];

/// The palettes and the pixel values VGA.DRV's message-box icons use (`private/scratch/w31-pal.txt`).
#[test]
#[ignore]
fn list_vga_icon_palettes() {
    let vga = file("VGA.DRV");
    let mut out = String::new();
    // Each group's directory entries: width, height, colors, reserved, planes, bits, size, id.
    for (f, id) in [("VGA.DRV", Id::Num(32513)), ("VGA.DRV", Id::Num(32516)), ("WRITE.EXE", Id::Name("MW_ICON".into())), ("CALC.EXE", Id::Name("SC".into())), ("WINFILE.EXE", Id::Num(200))] {
        let res = file(f);
        let g = &res[&(14, id.clone())];
        for i in 0..u16_at(g, 4) as usize {
            let e = 6 + i * 14;
            writeln!(out, "{f} {id:?}: {}x{} colors {} res {} planes {} bits {} id {}", g[e], g[e + 1], g[e + 2], g[e + 3], u16_at(g, e + 4), u16_at(g, e + 6), u16_at(g, e + 12)).unwrap();
        }
    }
    for group in 32513u16..=32516 {
        let g = &vga[&(14, Id::Num(group))];
        for i in 0..u16_at(g, 4) as usize {
            let id = u16_at(g, 6 + i * 14 + 12);
            let d = &vga[&(3, Id::Num(id))];
            let bpp = u16_at(d, 14);
            let pal: Vec<String> = (0..(1usize << bpp).min(16)).map(|k| format!("{:02X}{:02X}{:02X}", d[40 + k * 4 + 2], d[40 + k * 4 + 1], d[40 + k * 4])).collect();
            let mut hist = [0usize; 16];
            let bits = 40 + (1 << bpp) * 4;
            let stride = (32 * bpp as usize).div_ceil(32) * 4;
            for y in 0..32 {
                for x in 0..32 {
                    let bit = x * bpp as usize;
                    let v = (d[bits + y * stride + bit / 8] >> (8 - bpp as usize - bit % 8)) as usize & ((1 << bpp) - 1);
                    hist[v] += 1;
                }
            }
            writeln!(out, "group {group} icon {id} {}x{} {bpp}bpp pal {} hist {:?}", u32_at(d, 4), u32_at(d, 8), pal.join(" "), hist).unwrap();
        }
    }
    std::fs::write(private_dir().join("scratch/w31-pal.txt"), out).unwrap();
}

fn rows_of(img: &Image) -> Vec<String> {
    (0..img.h).map(|y| (0..img.w).map(|x| letter(img.px[y * img.w + x])).collect()).collect()
}

/// Writes `art/src/win31.rs`.
#[test]
#[ignore]
fn cut_win31_art() {
    let vga = file("VGA.DRV");
    let mut code = String::new();
    let mut entries = String::new();
    let palette: Vec<String> = LETTERS.iter().map(|(l, c)| format!("(b'{}', 0x{c:06X})", *l as char)).collect();
    writeln!(code, "/// Windows' 16 colors as the rows' letters (`~`: the screen inverted, `.`: see-through).\n#[rustfmt::skip]\nconst VGA: &[(u8, u32)] = &[{}];\n", palette.join(", ")).unwrap();
    let mut emit = |name: &str, what: &str, source: &str, img: &Image| {
        let konst = name.to_uppercase().replace(['-', '/'], "_");
        writeln!(code, "// {what}: {source}, {}x{}.\n#[rustfmt::skip]\nconst {konst}: Rows = Rows {{ w: {}, h: {}, palette: VGA, rows: &[", img.w, img.h, img.w, img.h).unwrap();
        for r in rows_of(img) {
            writeln!(code, "    \"{r}\",").unwrap();
        }
        writeln!(code, "] }};\n").unwrap();
        writeln!(entries, "    Entry {{ what: \"win31/{what}\", looks: &[Look::Win31], depth: Sixteen, art: Art::Rows(&{konst}) }},").unwrap();
    };
    for &(id, what) in BITMAPS {
        let img = decode(&vga[&(2, Id::Num(id))], false).unwrap_or_else(|| panic!("bitmap {id}"));
        emit(what, what, &format!("VGA.DRV, bitmap {id}"), &img);
    }
    let mut files: BTreeMap<&str, BTreeMap<(u16, Id), Vec<u8>>> = BTreeMap::new();
    for (f, id, what) in icons() {
        let res = files.entry(f).or_insert_with(|| file(f));
        let img = group_icon(res, &id).unwrap_or_else(|| panic!("{f} icon {id:?}"));
        let shown = match &id {
            Id::Num(n) => n.to_string(),
            Id::Name(s) => format!("\\\"{s}\\\""),
        };
        let _ = shown;
        let label = match &id {
            Id::Num(n) => format!("{f}, icon group {n}"),
            Id::Name(s) => format!("{f}, icon group {s}"),
        };
        emit(what, what, &label, &img);
    }
    let head = "//! Windows 3.1's own pictures (2026-12-10, the Windows 3.1 look): VGA.DRV's bitmaps (the window\n\
//! frame's boxes and arrows, the scroll arrows, the check boxes and option buttons, the menus' marks)\n\
//! and icons (the message boxes'), and the programs' icons as Program Manager showed them; cut by\n\
//! `core/tests/cut_win31.rs` from the files of the project's own Windows 3.1 Reference PC. Windows'\n\
//! LOGICAL 16 colors, as the files hold them (the emulated screen showed navy as 0000A8: decisions.md,\n\
//! \"Windows 3.1 look\"). The private list of sources is `private/art-inventory.md`.\n\n\
use crate::Depth::Sixteen;\nuse crate::{Art, Entry, Look, Rows};\n\n";
    let out = format!("{head}{code}#[rustfmt::skip]\npub(crate) const ENTRIES: &[Entry] = &[\n{entries}];\n");
    let art = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("art/src/win31.rs");
    std::fs::write(&art, out).unwrap();
    println!("wrote {}", art.display());
}
