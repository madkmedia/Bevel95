//! Windows XP's Start menu fold-outs (All Programs and its folders, My Recent Documents) against
//! the XP Reference PC (2026-12-09): the captures `winxp-truecolor-allprograms*` (2026-11-25) and
//! `winxp-truecolor-foldout-*` (this job), 800x600, the Start menu's top at row 92. Every test here
//! is ignored: the material is private, found through BEVEL95_PRIVATE or the `private` folder above
//! this checkout.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::paint::{Menu, MenuEntry, MenuLayout};
use bevel_core::text::{Font, Fonts};
use bevel_core::{xp_cascade, xp_start};

/// The private folder: BEVEL95_PRIVATE, or `private` in this folder or any folder above it.
fn private() -> PathBuf {
    if let Ok(p) = std::env::var("BEVEL95_PRIVATE") {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("private"))
        .find(|d| d.join("probes").join("xp-pc").exists())
        .expect("the private folder with probes/xp-pc")
}

/// A PNG as 0xAARRGGBB pixels (an RGB file opaque).
fn read_png(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => panic!("{}: {other:?}", path.display()),
    };
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| match step {
            4 => (u32::from(c[3]) << 24) | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]),
            _ => 0xFF00_0000 | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]),
        })
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn capture(name: &str) -> Framebuffer {
    read_png(&private().join("reference").join("refs").join("vm").join(format!("winxp-truecolor-{name}.png")))
}

/// A Luna bitmap (`BLUE_<NAME>_BMP.png`), its see-through colour (`key`) made alpha 0.
fn luna(name: &str, key: Option<u32>) -> Framebuffer {
    let mut img = read_png(&private().join("probes").join("xp-pc").join("theme").join("png").join(format!("BLUE_{name}_BMP.png")));
    if let Some(key) = key {
        for p in &mut img.pixels {
            if *p & 0xFF_FFFF == key {
                *p = 0;
            }
        }
    }
    img
}

fn rgb(p: u32) -> u32 {
    p & 0xFF_FFFF
}

fn art_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("art").join("assets").join("xp")
}

fn write_rgba(name: &str, fb: &Framebuffer) {
    let bytes: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]).collect();
    std::fs::write(art_dir().join(format!("{name}.rgba")), bytes).unwrap();
    println!("wrote {name}.rgba ({}x{})", fb.width, fb.height);
}

/// The share of black `a` that turns `base` into `shot` with Windows' rounding.
fn share(base: u32, shot: u32) -> u32 {
    (0..=255u32)
        .min_by_key(|&a| {
            let ch = |s: u32| ((((base >> s) & 0xFF) * (255 - a) + 127) / 255).abs_diff((shot >> s) & 0xFF);
            (ch(16) + ch(8) + ch(0), a)
        })
        .unwrap()
}

/// Writes the fold-outs' pictures into art/assets/xp: Luna's StartGroupBackground (184x22),
/// StartGroupToolbarButton (8x6, red see-through) and StartGroupSeperator (185x9, alpha) as stored;
/// and Windows' drop shadow (5x21), each pixel's share of black, measured on `allprograms-first`
/// (All Programs at x 145..361, rows 217..523) against `start-open` (the same Start menu without
/// it): rows 0..4 the right shadow's first rows (x 362..366, rows 222..226), row 5 the right
/// shadow further down (row 300), rows 6..10 the corner (rows 524..528), rows 11..15 the bottom
/// shadow's first columns (x 150..154, rows 524..528, a row of the shadow per picture row), rows
/// 16..20 the bottom shadow further right (x 250, in the picture's first column). Run on request:
/// `cargo test -p bevel-core --test xp_foldouts_pc -- --ignored cut_xp_foldout_art`.
#[test]
#[ignore = "writes art/assets/xp from the XP Reference PC; run on request"]
fn cut_xp_foldout_art() {
    write_rgba("menu-group", &luna("STARTGROUPBACKGROUND", None));
    write_rgba("menu-group-button", &luna("STARTGROUPTOOLBARBUTTON", Some(0xFF0000)));
    write_rgba("menu-group-separator", &luna("STARTGROUPSEPERATOR", None));
    let (shot, base) = (capture("allprograms-first"), capture("start-open"));
    let a = |x: i32, y: i32| share(rgb(base.get(x, y)), rgb(shot.get(x, y))) << 24;
    let mut s = Framebuffer::new(5, 21, 0);
    for d in 0..5 {
        for k in 0..5 {
            s.set(d, k, a(362 + d, 222 + k));
            s.set(d, 6 + k, a(362 + d, 524 + k));
            s.set(d, 11 + k, a(150 + d, 524 + k));
        }
        s.set(d, 5, a(362 + d, 300));
        s.set(0, 16 + d, a(250, 524 + d));
        for c in 1..5 {
            s.set(c, 16 + d, a(250, 524 + d));
        }
    }
    // The edges are even: every row of the right shadow from 227 to 523, and every column of the
    // bottom one from 155 to 361, has the same shares (reported).
    let mut uneven = 0;
    for y in 227..524 {
        for d in 0..5 {
            uneven += usize::from(a(362 + d, y) != s.get(d, 5));
        }
    }
    for x in 155..362 {
        for d in 0..5 {
            uneven += usize::from(a(x, 524 + d) != s.get(0, 16 + d));
        }
    }
    println!("shadow shares off the edge's: {uneven}");
    for k in 0..21 {
        println!("{k:2}: {:?}", (0..5).map(|d| s.get(d, k) >> 24).collect::<Vec<_>>());
    }
    write_rgba("menu-cascade-shadow", &s);
    // XP's folder picture as XP laid it on a row (`foldout-plain-allprograms`, Accessories: x 157,
    // row 253, over the menu's white): the capture less white's share is its premultiplied colour,
    // `a` the icon file's own alpha (XP lays `(d * (255 - a) + 127) / 255` of what is under it; its
    // colours are a level off the file's).
    let plain = capture("foldout-plain-allprograms");
    let native = bevel_core::style_pictures::xp_programs_folder();
    let white_share = |a: u32| (255 * (255 - a) + 127) / 255;
    let mut folder = Framebuffer::new(16, 16, 0);
    for y in 0..16 {
        for x in 0..16 {
            let a = native.pixels[(y * 16 + x) as usize] >> 24;
            let p = plain.get(157 + x, 253 + y);
            let c = |s: u32| ((p >> s) & 255).saturating_sub(white_share(a));
            folder.set(x, y, if a == 0 { 0 } else { (a << 24) | (c(16) << 16) | (c(8) << 8) | c(0) });
        }
    }
    write_rgba("menu-group-folder", &folder);
}

// ---- the comparisons ----

const MENU_TOP: i32 = 92;
const SCREEN: Rect = Rect::new(0, 0, 800, 600);

fn fonts_and<R>(f: impl FnOnce(&Fonts) -> R) -> R {
    let regular = Font::parse(include_str!("fixtures/tahoma-11px.font")).unwrap();
    let bold = Font::parse(include_str!("fixtures/tahoma-11px-bold.font")).unwrap();
    f(&Fonts { regular: &regular, bold: &bold })
}

/// A menu of rows as the PC shows them: "-" a separator, a name ending in ">" a folder (XP's own
/// folder picture, counted), any other a program (no picture: its box is masked, the PC's
/// programs' pictures are the shell's).
fn rows(labels: &[&str]) -> Menu {
    let folder = bevel_core::style_pictures::xp_programs_folder();
    Menu::new(
        labels
            .iter()
            .map(|l| match l.strip_suffix('>') {
                _ if *l == "-" => MenuEntry::separator(),
                Some(f) => MenuEntry::submenu(f, Some(folder.clone())),
                None => MenuEntry::item(l, None),
            })
            .collect(),
    )
}

/// All Programs on the PC: before this job's test folders, and with them ("Empty", "Long").
const ALL_OLD: &[&str] = &[
    "Set Program Access and Defaults", "Windows Catalog", "Windows Update", "-", "Accessories>", "Games>", "Startup>", "Internet Explorer", "MSN",
    "Outlook Express", "Remote Assistance", "Windows Media Player", "Windows Messenger", "Windows Movie Maker",
];
const ALL_NEW: &[&str] = &[
    "Set Program Access and Defaults", "Windows Catalog", "Windows Update", "-", "Accessories>", "Empty>", "Games>", "Long>", "Startup>",
    "Internet Explorer", "MSN", "Outlook Express", "Remote Assistance", "Windows Media Player", "Windows Messenger", "Windows Movie Maker",
];
const ACCESSORIES: &[&str] = &[
    "Accessibility>", "Communications>", "Entertainment>", "System Tools>", "Address Book", "Calculator", "Command Prompt", "Notepad", "Paint",
    "Program Compatibility Wizard", "Remote Desktop Connection", "Synchronize", "Tour Windows XP", "Windows Explorer", "WordPad",
];
const GAMES: &[&str] = &[
    "FreeCell", "Hearts", "Internet Backgammon", "Internet Checkers", "Internet Hearts", "Internet Reversi", "Internet Spades", "Minesweeper",
    "Pinball", "Solitaire", "Spider Solitaire",
];
const SYSTEM_TOOLS: &[&str] = &[
    "Backup", "Character Map", "Disk Cleanup", "Disk Defragmenter", "Files and Settings Transfer Wizard", "Scheduled Tasks", "Security Center",
    "System Information", "System Restore",
];

fn long_folder() -> Menu {
    Menu::new((10..50).map(|i| MenuEntry::item(&format!("Entry {i}"), None)).collect())
}

fn documents(names: &[&str]) -> Menu {
    let docs: Vec<bevel_core::programs::Item> = names.iter().map(|n| bevel_core::programs::Item { name: n.to_string(), target: String::new() }).collect();
    xp_cascade::documents_menu(&docs, |_| None)
}

/// The index of the entry labelled `label`.
fn at(menu: &Menu, label: &str) -> usize {
    menu.entries.iter().position(|e| e.label == label).unwrap_or_else(|| panic!("{label}"))
}

/// One fold-out of a scene: its menu, the entry under the pointer, the entry that opens the next.
struct Level {
    menu: Menu,
    hover: Option<usize>,
    next: Option<usize>,
}

fn level(menu: Menu, hover: Option<&str>, next: Option<&str>) -> Level {
    let hover = hover.map(|h| at(&menu, h));
    let next = next.map(|n| at(&menu, n));
    Level { menu, hover, next }
}

/// Counts per part: equal, differ, masked.
type Counts = std::collections::BTreeMap<String, (usize, usize, usize)>;

/// What one scene's comparison found.
struct Found {
    lines: Vec<String>,
    differ: usize,
    pictures: (Framebuffer, Framebuffer),
}

fn copy_from(dst: &mut Framebuffer, src: &Framebuffer, x0: i32, y0: i32) {
    for y in 0..dst.height {
        for x in 0..dst.width {
            if SCREEN.contains(x0 + x, y0 + y) {
                dst.set(x, y, src.get(x0 + x, y0 + y));
            }
        }
    }
}

/// Bevel95's Start menu (two pinned programs, five used ones: start-open's) with `open` its open
/// fold-out, as the comparisons use it; its layout.
fn start_menu(open: Option<xp_start::Item>) -> (Menu, MenuLayout) {
    let names = |n: usize| (0..n).map(|i| (format!("Program {i}"), None)).collect::<Vec<_>>();
    let mut m = xp_start::menu("User", &names(2), &names(5));
    m.open_child = open.and_then(|item| (0..m.entries.len()).find(|&i| xp_start::item_at(&m, i) == Some(item)));
    let l = xp_start::layout(&m);
    (m, l)
}

/// Draws the scene over `start-open` (the same Start menu without anything open): Bevel95's fill
/// of All Programs when that is `root`, each fold-out where Bevel95 places it, with its shadow; and
/// counts, against the capture `name`, each fold-out and its shadow (the higher one first where
/// they overlap) and All Programs' fill left of its menu. Masked: the programs' pictures, a box
/// round the pointer's tip (`pointer`), an infotip with its shadow (the capture's FFFFE1 pixels'
/// box), and XP's light orange of newly installed programs (FEEAB6 where Bevel95 has white: not
/// built).
fn compare(name: &str, root: xp_start::Item, levels: &[Level], pointer: Option<(i32, i32)>) -> Found {
    let shot = capture(name);
    let mut ours = capture("start-open");
    let (sm, sl) = start_menu(Some(root));
    let index = (0..sm.entries.len()).find(|&i| xp_start::item_at(&sm, i) == Some(root)).unwrap();
    let (b, up) = xp_start::cascade_box(&sm, &sl, index).unwrap();
    let mut from = Rect::new(b.x, MENU_TOP + b.y, b.w, b.h);
    let mut regions: Vec<(String, Rect)> = Vec::new();
    let mut masks: Vec<Rect> = Vec::new();
    // Where the labels stand: a pixel there that is the letters' or the row's colour in one picture
    // and the other's in the other is a letter of XP's Tahoma that the stored one draws otherwise
    // (counted apart, as "letters").
    let mut letters: Vec<Rect> = Vec::new();
    if root == xp_start::Item::AllPrograms {
        let mut fb = Framebuffer::new(xp_start::WIDTH, sl.height, 0xFF00_0000);
        copy_from(&mut fb, &ours, 0, MENU_TOP);
        fonts_and(|f| xp_start::paint(&mut fb, f, &sm, &sl));
        let fill = Rect::new(8, MENU_TOP + sl.rects[index].y + 6, 137, 24);
        for y in fill.y..fill.bottom() {
            for x in fill.x..fill.right() {
                ours.set(x, y, fb.get(x, y - MENU_TOP));
            }
        }
        regions.push(("all programs' fill".into(), fill));
        // its label: XP's Tahoma Bold is not the stored one (the Start menu's comparison masks it)
        letters.push(Rect::new(40, fill.y, 86, 24));
    }
    for (k, lv) in levels.iter().enumerate() {
        let menu = Menu { hover: lv.hover, open_child: lv.next, ..lv.menu.clone() };
        let layout = fonts_and(|f| xp_cascade::layout(f, &menu, xp_cascade::max_height(SCREEN.h)));
        let (w, h) = xp_cascade::menu_size(&layout);
        let (x, y) = xp_cascade::place(w, h, from, up && k == 0, SCREEN, 1);
        let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
        copy_from(&mut fb, &ours, x, y);
        fonts_and(|f| xp_cascade::paint(&mut fb, f, &menu, &layout));
        for yy in 0..fb.height {
            for xx in 0..fb.width {
                ours.set(x + xx, y + yy, fb.get(xx, yy));
            }
        }
        regions.push((format!("level {} shadow", k + 1), Rect::new(x + w, y + 5, 5, h)));
        regions.push((format!("level {} shadow", k + 1), Rect::new(x + 5, y + h, w, 5)));
        regions.push((format!("level {} menu", k + 1), Rect::new(x, y, w, h)));
        for (e, r) in menu.entries.iter().zip(&layout.rects) {
            if e.kind == bevel_core::paint::EntryKind::Separator {
                continue;
            }
            if e.icon.is_none() && e.label != "(Empty)" {
                masks.push(Rect::new(x + r.x + 12, y + r.y + 5, 16, 16));
            }
            let lw = fonts_and(|f| f.regular.measure_label(&e.label));
            letters.push(Rect::new(x + r.x + 35, y + r.y + 4, lw + 3, 16));
            // XP's light orange of a newly installed program (not built): the row masked
            if (x + r.x + 7..x + r.x + r.w - 1).any(|xx| SCREEN.contains(xx, y + r.y + 1) && rgb(shot.get(xx, y + r.y + 1)) == 0xFEEAB6) {
                masks.push(Rect::new(x + r.x, y + r.y, r.w, r.h));
            }
        }
        println!("{name}: level {} at {x},{y} {w}x{h} ({} columns)", k + 1, layout.columns.len());
        if let Some(n) = lv.next {
            let r = xp_cascade::row_box(&layout, n).unwrap();
            from = Rect::new(x + r.x, y + r.y, r.w, r.h);
        }
    }
    if let Some((px, py)) = pointer {
        // (the pointer and its drop shadow)
        masks.push(Rect::new(px - 3, py - 3, 22, 30));
    }
    let tips: Vec<(i32, i32)> = (0..600).flat_map(|y| (0..800).map(move |x| (x, y))).filter(|&(x, y)| rgb(shot.get(x, y)) == 0xFFFFE1).collect();
    if !tips.is_empty() {
        let (x0, y0) = (tips.iter().map(|p| p.0).min().unwrap(), tips.iter().map(|p| p.1).min().unwrap());
        let (x1, y1) = (tips.iter().map(|p| p.0).max().unwrap(), tips.iter().map(|p| p.1).max().unwrap());
        masks.push(Rect::new(x0 - 1, y0 - 1, x1 - x0 + 8, y1 - y0 + 8));
    }
    let mut counted = vec![false; 800 * 600];
    let mut rows = Counts::new();
    let dump = std::env::var_os("XP_DUMP").is_some();
    for (part, r) in regions.iter().rev() {
        for y in r.y.max(0)..r.bottom().min(600) {
            for x in r.x.max(0)..r.right().min(800) {
                let i = (y * 800 + x) as usize;
                if counted[i] {
                    continue;
                }
                counted[i] = true;
                let (a, c) = (rgb(ours.get(x, y)), rgb(shot.get(x, y)));
                let ink = |p: u32| matches!(p, 0x000000 | 0xFFFFFF | 0x1665CB | 0x316AC5);
                let letter = a != c && ink(a) && ink(c) && letters.iter().any(|m| m.contains(x, y));
                let e = rows.entry(if letter { "letters".to_string() } else { part.clone() }).or_default();
                if masks.iter().any(|m| m.contains(x, y)) || (c == 0xFEEAB6 && a == 0xFFFFFF) {
                    e.2 += 1;
                } else if a == c {
                    e.0 += 1;
                } else if letter {
                    e.1 += 1;
                } else {
                    e.1 += 1;
                    if dump {
                        println!("  {name} {part} differs at {x},{y}: ours {a:06X} / XP {c:06X}");
                    }
                }
            }
        }
    }
    let lines: Vec<String> = rows.iter().map(|(p, (eq, d, m))| format!("{name}: {p}: {eq} equal, {d} differ, {m} masked")).collect();
    for l in &lines {
        println!("{l}");
    }
    let differ = rows.iter().filter(|(p, _)| p.as_str() != "letters").map(|(_, v)| v.1).sum();
    Found { lines, differ, pictures: (ours, shot) }
}

/// The fold-outs against the XP Reference PC, counted: All Programs as it opens (the menu, its
/// shadow over the Start menu, All Programs' fill), two and three levels open, the two-column menu,
/// My Recent Documents with documents and with none, an empty folder, a row under the pointer.
/// The captures taken with XP's light orange of new programs on are counted with it masked.
#[test]
#[ignore = "reads the private Windows XP captures (BEVEL95_PRIVATE or private/)"]
fn xp_foldouts_match_the_reference_pc() {
    use xp_start::{Item, Right};
    let all = |hover: Option<&str>, next: Option<&str>| level(rows(ALL_NEW), hover, next);
    let old = |hover: Option<&str>, next: Option<&str>| level(rows(ALL_OLD), hover, next);
    let recent = Item::Right(Right::MyRecentDocuments);
    let mut found = vec![
        compare("foldout-plain-allprograms", Item::AllPrograms, &[all(None, None)], Some((100, 512))),
        compare("foldout-plain-third-level", Item::AllPrograms, &[all(Some("Accessories"), Some("Accessories")), level(rows(ACCESSORIES), Some("System Tools"), Some("System Tools")), level(rows(SYSTEM_TOOLS), None, None)], Some((450, 330))),
        compare("foldout-plain-two-columns", Item::AllPrograms, &[all(Some("Long"), Some("Long")), level(long_folder(), None, None)], Some((250, 330))),
        compare("foldout-recent", recent, &[level(documents(&["Budget", "Letter", "Recipe"]), None, None)], Some((355, 210))),
        compare("foldout-recent-hot", recent, &[level(documents(&["Budget", "Letter", "Recipe"]), Some("Letter"), None)], Some((440, 232))),
        compare("foldout-recent-empty", recent, &[level(documents(&[]), None, None)], Some((355, 210))),
        compare("foldout-recent-empty-hot", recent, &[level(documents(&[]), Some("(Empty)"), None)], Some((420, 208))),
        compare("foldout-empty-folder", Item::AllPrograms, &[all(Some("Empty"), Some("Empty")), level(rows(&[]).with_empty(), None, None)], Some((250, 284))),
        compare("allprograms-accessories", Item::AllPrograms, &[old(Some("Accessories"), Some("Accessories")), level(rows(ACCESSORIES), None, None)], Some((222, 307))),
        compare("allprograms-games", Item::AllPrograms, &[old(Some("Games"), Some("Games")), level(rows(GAMES), None, None)], Some((222, 330))),
        compare("allprograms-hot-row", Item::AllPrograms, &[old(Some("Internet Explorer"), None)], Some((222, 376))),
        compare("foldout-two-columns-hot", Item::AllPrograms, &[all(Some("Long"), Some("Long")), level(long_folder(), Some("Entry 46"), None)], Some((545, 290))),
        // By the keys (the pointer parked at the screen's top right): Right on All Programs opens
        // it with its first row chosen; Down three times; Right on Accessories; the letter G.
        compare("foldout-keys-right-first", Item::AllPrograms, &[all(Some("Set Program Access and Defaults"), None)], None),
        compare("foldout-keys-down3", Item::AllPrograms, &[all(Some("Accessories"), None)], None),
        compare("foldout-keys-second-right", Item::AllPrograms, &[all(Some("Accessories"), Some("Accessories")), level(rows(ACCESSORIES), Some("Accessibility"), None)], None),
        compare("foldout-keys-letter", Item::AllPrograms, &[all(Some("Games"), Some("Games")), level(rows(GAMES), Some("FreeCell"), None)], None),
        compare_selected("foldout-keys-allprograms-selected"),
    ];
    let differ: usize = found.iter().map(|f| f.differ).sum();
    // Reported, not counted: All Programs opened by the pointer that has not left it (XP leaves it
    // unfilled until then; Bevel95 fills it at once).
    found.push(compare("allprograms-first", Item::AllPrograms, &[old(None, None)], Some((75, 512))));
    if let Ok(dir) = std::env::var("XP_FOLDOUT_DIFF") {
        for (f, n) in found.iter().zip(0..) {
            save_png(&Path::new(&dir).join(format!("{n:02}-ours.png")), &f.pictures.0);
        }
    }
    let lines: Vec<String> = found.iter().flat_map(|f| f.lines.clone()).collect();
    assert_eq!(differ, 0, "\n{}", lines.join("\n"));
}

/// All Programs chosen by its letter (P) and not open: XP's fill x 8..181 over the arrow's rows,
/// the arrow over it; the label masked (XP's Tahoma Bold).
fn compare_selected(name: &str) -> Found {
    let shot = capture(name);
    let (mut sm, _) = start_menu(None);
    let index = (0..sm.entries.len()).find(|&i| xp_start::item_at(&sm, i) == Some(xp_start::Item::AllPrograms)).unwrap();
    sm.hover = Some(index);
    sm.show_keys = true;
    let sl = xp_start::layout(&sm);
    let mut fb = Framebuffer::new(xp_start::WIDTH, sl.height, 0xFF00_0000);
    copy_from(&mut fb, &shot, 0, MENU_TOP);
    fonts_and(|f| xp_start::paint(&mut fb, f, &sm, &sl));
    let r = sl.rects[index];
    let (mut eq, mut d, mut m) = (0, 0, 0);
    for y in r.y + 4..r.y + 32 {
        for x in 4..186 {
            let (a, c) = (rgb(fb.get(x, y)), rgb(shot.get(x, MENU_TOP + y)));
            if (40..126).contains(&x) && a != c {
                m += 1;
            } else if a == c {
                eq += 1;
            } else {
                d += 1;
            }
        }
    }
    let lines = vec![format!("{name}: all programs chosen by a key: {eq} equal, {d} differ, {m} masked (the label)")];
    println!("{}", lines[0]);
    let mut ours = shot.clone();
    for y in 0..sl.height {
        for x in 0..xp_start::WIDTH {
            ours.set(x, MENU_TOP + y, fb.get(x, y));
        }
    }
    Found { lines, differ: d, pictures: (ours, shot) }
}

/// A row's picture in the previews: XP's own where Bevel95 has it (`xp_icons`), a text file's for a
/// document or a test entry, else none.
fn preview_icon(label: &str) -> Option<bevel_core::fb::Icon> {
    use bevel_core::xp_icons::{XpIcon, icon};
    let which = match label {
        "Calculator" => XpIcon::Calculator,
        "Notepad" => XpIcon::Notepad,
        "Paint" => XpIcon::Paint,
        "Windows Explorer" => XpIcon::WindowsExplorer,
        "Internet Explorer" => XpIcon::InternetExplorer,
        "Outlook Express" => XpIcon::OutlookExpress,
        "Minesweeper" => XpIcon::Minesweeper,
        "Solitaire" => XpIcon::Solitaire,
        l if l.starts_with("Entry") || ["Budget", "Letter", "Recipe"].contains(&l) => XpIcon::Text,
        _ => return None,
    };
    Some(icon(which, 16))
}

fn with_pictures(mut m: Menu) -> Menu {
    for e in &mut m.entries {
        if e.kind == bevel_core::paint::EntryKind::Item && e.icon.is_none() {
            e.icon = preview_icon(&e.label);
        }
    }
    m
}

/// A whole screen as Bevel95 draws it at size 1: the PC's desktop picture behind, Bevel95's XP bar
/// with Start pressed, its Start menu (`root` open), the fold-outs `levels`.
fn preview(root: xp_start::Item, levels: &[Level]) -> Framebuffer {
    let mut screen = capture("desktop");
    let bar = bevel_core::paint::Bar { tray: vec![None, None], clock: "10:10 AM".into(), clock_widest: "12:00 AM".into(), start_pressed: true, ..bevel_core::paint::Bar::default() };
    let mut band = Framebuffer::new(800, 30, 0xFF00_0000);
    fonts_and(|f| bevel_core::paint::paint_bar(&mut band, &bevel_core::theme::WINXP, f, &bar));
    for y in 0..30 {
        for x in 0..800 {
            screen.set(x, 570 + y, band.get(x, y));
        }
    }
    let (mut sm, sl) = start_menu(Some(root));
    let index = (0..sm.entries.len()).find(|&i| xp_start::item_at(&sm, i) == Some(root)).unwrap();
    // (a right column entry stays under the pointer while its fold-out is open: the bar keeps it so)
    if matches!(root, xp_start::Item::Right(_)) {
        sm.hover = Some(index);
    }
    let mut fb = Framebuffer::new(xp_start::WIDTH, sl.height, 0xFF00_0000);
    copy_from(&mut fb, &screen, 0, MENU_TOP);
    fonts_and(|f| xp_start::paint(&mut fb, f, &sm, &sl));
    for y in 0..sl.height {
        for x in 0..xp_start::WIDTH {
            screen.set(x, MENU_TOP + y, fb.get(x, y));
        }
    }
    let (b, up) = xp_start::cascade_box(&sm, &sl, index).unwrap();
    let mut from = Rect::new(b.x, MENU_TOP + b.y, b.w, b.h);
    for (k, lv) in levels.iter().enumerate() {
        let menu = Menu { hover: lv.hover, open_child: lv.next, ..with_pictures(lv.menu.clone()) };
        let layout = fonts_and(|f| xp_cascade::layout(f, &menu, xp_cascade::max_height(SCREEN.h)));
        let (w, h) = xp_cascade::menu_size(&layout);
        let (x, y) = xp_cascade::place(w, h, from, up && k == 0, SCREEN, 1);
        let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
        copy_from(&mut fb, &screen, x, y);
        fonts_and(|f| xp_cascade::paint(&mut fb, f, &menu, &layout));
        for yy in 0..fb.height {
            for xx in 0..fb.width {
                screen.set(x + xx, y + yy, fb.get(xx, yy));
            }
        }
        if let Some(n) = lv.next {
            let r = xp_cascade::row_box(&layout, n).unwrap();
            from = Rect::new(x + r.x, y + r.y, r.w, r.h);
        }
    }
    screen
}

/// Writes the main session's pictures of the fold-outs as Bevel95 draws them at size 1 (lossless
/// PNG) into `private/probes/xp-foldouts/preview/`: All Programs open, a third level, the
/// two-column menu, My Recent Documents (with documents and empty), a row under the pointer. Run on
/// request: `cargo test -p bevel-core --test xp_foldouts_pc -- --ignored write_xp_foldout_previews`.
#[test]
#[ignore = "writes pictures into private/probes/xp-foldouts/preview; run on request"]
fn write_xp_foldout_previews() {
    use xp_start::{Item, Right};
    let dir = private().join("probes").join("xp-foldouts").join("preview");
    std::fs::create_dir_all(&dir).unwrap();
    let all = |hover: Option<&str>, next: Option<&str>| level(rows(ALL_NEW), hover, next);
    let recent = Item::Right(Right::MyRecentDocuments);
    for (file, picture) in [
        ("1-all-programs-open.png", preview(Item::AllPrograms, &[all(None, None)])),
        ("2-third-level.png", preview(Item::AllPrograms, &[all(Some("Accessories"), Some("Accessories")), level(rows(ACCESSORIES), Some("System Tools"), Some("System Tools")), level(rows(SYSTEM_TOOLS), None, None)])),
        ("3-two-columns.png", preview(Item::AllPrograms, &[all(Some("Long"), Some("Long")), level(long_folder(), Some("Entry 46"), None)])),
        ("4-my-recent-documents.png", preview(recent, &[level(documents(&["Budget", "Letter", "Recipe"]), None, None)])),
        ("5-my-recent-documents-empty.png", preview(recent, &[level(documents(&[]), Some("(Empty)"), None)])),
        ("6-hot-row.png", preview(Item::AllPrograms, &[all(Some("Internet Explorer"), None)])),
    ] {
        save_png(&dir.join(file), &picture);
        println!("wrote {}", dir.join(file).display());
    }
}

trait WithEmpty {
    fn with_empty(self) -> Menu;
}

impl WithEmpty for Menu {
    /// An empty folder's menu as `programs::Folder::menu` makes it: one "(Empty)" row.
    fn with_empty(self) -> Menu {
        bevel_core::programs::Folder::default().menu(None, |_| None)
    }
}

fn save_png(path: &Path, fb: &Framebuffer) {
    let file = File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), fb.width as u32, fb.height as u32);
    enc.set_color(png::ColorType::Rgb);
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}
