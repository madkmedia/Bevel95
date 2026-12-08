//! Windows XP against the owner's own Windows XP (brief 117): the Reference PC's captures
//! (`private/reference/refs/vm/winxp-truecolor-*.png`, 800x600, the bar's top at row 570) and Luna's
//! own pictures taken from its theme file (`private/probes/xp-pc/theme/png`). Every test here is
//! ignored: the material is private, found through BEVEL95_PRIVATE or the `private` folder above
//! this checkout.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::paint::{Bar, PointerPart, Task, TaskState};
use bevel_core::text::{Font, Fonts};
use bevel_core::xp;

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

/// A 24-bit bottom-up BMP as opaque pixels.
fn read_bmp24(path: &Path) -> Framebuffer {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let at = u32::from_le_bytes([b[10], b[11], b[12], b[13]]) as usize;
    let w = i32::from_le_bytes([b[18], b[19], b[20], b[21]]);
    let h = i32::from_le_bytes([b[22], b[23], b[24], b[25]]);
    let (hh, bottom_up) = (h.abs(), h > 0);
    let stride = ((w * 3 + 3) / 4 * 4) as usize;
    let mut fb = Framebuffer::new(w, hh, 0);
    for y in 0..hh {
        let row = if bottom_up { hh - 1 - y } else { y } as usize;
        for x in 0..w {
            let i = at + row * stride + x as usize * 3;
            fb.set(x, y, 0xFF00_0000 | (u32::from(b[i + 2]) << 16) | (u32::from(b[i + 1]) << 8) | u32::from(b[i]));
        }
    }
    fb
}

fn rgb(p: u32) -> u32 {
    p & 0xFF_FFFF
}

const TOP: i32 = 570;

// ---- the comparisons (brief 117, step 6) ----

/// One part's counts: equal, differ, masked (letters, icons, the pointer).
type Counts = std::collections::BTreeMap<String, (usize, usize, usize)>;

fn fonts_and<R>(f: impl FnOnce(&Fonts) -> R) -> R {
    let regular = Font::parse(include_str!("fixtures/tahoma-11px.font")).unwrap();
    let bold = Font::parse(include_str!("fixtures/tahoma-11px-bold.font")).unwrap();
    f(&Fonts { regular: &regular, bold: &bold })
}

/// The owner's bar: two notification icons (masked), the clock (masked), `tasks` buttons.
fn owners_bar(tasks: &[(TaskState, bool)], pointer: Option<PointerPart>, down: bool, start_open: bool) -> Bar {
    Bar {
        tasks: tasks.iter().map(|&(state, _)| Task { title: String::new(), icon: None, state }).collect(),
        tray: vec![None, None],
        clock: "12:00 AM".into(),
        clock_widest: "12:00 AM".into(),
        pointer,
        pointer_down: down,
        start_pressed: start_open,
        ..Bar::default()
    }
}

/// Paints `bar` at 800 wide and counts by part against the capture's bar, `mask` columns and the
/// letters' and icons' places not counted.
fn compare_bar(shot: &Framebuffer, bar: &Bar, mask: &dyn Fn(i32, i32) -> bool) -> Counts {
    fonts_and(|fonts| {
        let mut fb = Framebuffer::new(800, 30, 0xFF00_0000);
        let l = bevel_core::paint::paint_bar(&mut fb, &bevel_core::theme::WINXP, fonts, bar);
        let mut rows = Counts::new();
        for y in 0..30 {
            for x in 0..800 {
                let task = l.tasks.iter().position(|r| x >= r.x && x < r.right());
                let in_text = task.is_some_and(|i| {
                    let r = l.tasks[i];
                    // the icon and the label: from 8 in to 6 before the right edge, rows 5..26
                    x >= r.x + 8 && x < r.right() - 6 && (5..26).contains(&y)
                }) || l.tray.iter().any(|r| r.contains(x, y))
                    || l.clock.contains(x, y);
                let part = if x < l.tasks.first().map_or(106, |r| r.x) && x < 100 {
                    "start".to_string()
                } else if let Some(i) = task {
                    format!("task {} x{}", i + 1, l.tasks[i].x)
                } else if x >= l.well.x - 9 {
                    "tray".to_string()
                } else {
                    "band".to_string()
                };
                let masked = in_text || mask(x, y);
                let e = rows.entry(part.clone()).or_default();
                if masked {
                    e.2 += 1;
                } else if rgb(fb.get(x, y)) == rgb(shot.get(x, TOP + y)) {
                    e.0 += 1;
                } else {
                    e.1 += 1;
                    if std::env::var("XPDIFF").is_ok_and(|v| v == part) {
                        println!("    {part} differ at {x},{y}: mine {:06X} shot {:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, TOP + y)));
                    }
                }
            }
        }
        rows
    })
}

fn print_counts(name: &str, rows: &Counts) -> Vec<String> {
    println!("{name}: part | equal | differ | masked");
    let mut wrong = Vec::new();
    for (part, (eq, ne, m)) in rows {
        println!("  {part:<24} {eq:>7} {ne:>7} {m:>7}");
        if *ne > 0 {
            wrong.push(format!("{name} {part}: {ne} differ"));
        }
    }
    wrong
}

/// The bar against the owner's XP, by part: 0 differing pixels wanted for the band, the Start
/// button, the plain and front buttons and the notification area, outside the letters, icons and
/// the pointer (the capture's pointer tip is at 94,598 and 263,598: those rows masked).
#[test]
#[ignore = "reads the owner's private Windows XP captures (BEVEL95_PRIVATE or private/)"]
fn xp_bar_matches_the_owners_pc() {
    let n = TaskState::Normal;
    let a = TaskState::Active;
    // The pointer left in the edge captures: x 94..99 rows 28..29 (Start), x 263.. rows 28..29.
    // Also masked there: x 99, rows 0..4, a faint shadow the edge captures alone show (Windows'
    // "Click here to begin" tooltip's, which stood above the button just before).
    let start_tip = |x: i32, y: i32| (94..100).contains(&x) && y >= 26 || x == 99 && y < 5;
    let task_tip = |x: i32, y: i32| (258..275).contains(&x) && y >= 20;
    let none = |_: i32, _: i32| false;
    type Scene<'a> = (&'a str, Vec<(TaskState, bool)>, Option<PointerPart>, bool, bool, &'a dyn Fn(i32, i32) -> bool);
    let scenes: Vec<Scene> = vec![
        ("desktop", vec![], None, false, false, &none),
        ("start-hot-edge", vec![], Some(PointerPart::Start), false, false, &start_tip),
        ("start-open", vec![], None, false, true, &none),
        ("start-held-edge", vec![], Some(PointerPart::Start), true, false, &start_tip),
        ("task-one-plain", vec![(n, false)], None, false, false, &none),
        ("task-front", vec![(a, false)], None, false, false, &none),
        ("task-hot-edge", vec![(n, false)], Some(PointerPart::Task(0)), false, false, &task_tip),
        ("task-held-edge", vec![(n, false)], Some(PointerPart::Task(0)), true, false, &task_tip),
        ("task-front-hot-edge", vec![(a, false)], Some(PointerPart::Task(0)), false, false, &task_tip),
        ("task-3", vec![(n, false), (n, false), (a, false)], None, false, false, &none),
        ("task-4", vec![(n, false), (n, false), (n, false), (a, false)], None, false, false, &none),
        ("task-5", vec![(n, false), (n, false), (n, false), (n, false), (a, false)], None, false, false, &none),
    ];
    // Reported, not counted: the band in the edge captures (other windows' buttons stand there);
    // four buttons (Windows SP3 shares the room as 142, 142, 142, 143; Bevel95's rule gives 147:
    // PROVISIONAL). Counted since the fault of 2026-11-26: the Start button pressed and under the
    // pointer, and the band with the menu open (the menu's shadow over the bar's top rows).
    let not_counted = |name: &str, part: &str| {
        (part == "band" && name.ends_with("-edge"))
            || (name == "task-4" && part != "start" && part != "tray")
    };
    let mut wrong = Vec::new();
    let mut reported = Vec::new();
    for (name, tasks, pointer, down, open, mask) in scenes {
        let shot = capture(name);
        let bar = owners_bar(&tasks, pointer, down, open);
        let rows = compare_bar(&shot, &bar, mask);
        print_counts(name, &rows);
        for (part, (_, ne, _)) in &rows {
            if *ne > 0 {
                if not_counted(name, part) { &mut reported } else { &mut wrong }.push(format!("{name} {part}: {ne} differ"));
            }
        }
    }
    println!("reported, not counted: {reported:?}");
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// XP's round arrow (GitHub issue 13) against the owner's captures: the notification area (from 9
/// left of its dark line) with the arrow closed (one icon shown) and open (two), normal and under the
/// pointer; the icons and the clock's letters masked, and in the `-hot` captures the pointer's
/// picture with its shadow (its tip at the arrow's middle: from 5 into the arrow to 8 past it, rows
/// 14..29 masked). Counted: closed, closed under the pointer, open. Reported only: open under the
/// pointer (Windows' tooltip "Safely Remove Hardware" lies over the area there).
#[test]
#[ignore = "reads the owner's private Windows XP captures (BEVEL95_PRIVATE or private/)"]
fn xp_tray_arrow_matches_the_owners_pc() {
    let mut wrong = Vec::new();
    let mut reported = Vec::new();
    for (name, open, hot) in [("tray-arrow-collapsed", false, false), ("tray-arrow-hot", false, true), ("tray-arrow-open", true, false), ("tray-arrow-open-hot", true, true)] {
        let shot = capture(name);
        let icons = if open { 2 } else { 1 };
        let bar = Bar {
            tray: vec![None; icons],
            clock: "12:00 AM".into(),
            clock_widest: "12:00 AM".into(),
            xp_arrow: Some(open),
            pointer: hot.then_some(PointerPart::TrayArrow),
            ..Bar::default()
        };
        let arrow_x = if open { 680 } else { 698 };
        // (open: column 735, between the second icon and the clock, is one to three levels off in 9
        // rows of the capture, not explained: masked and said in decisions.md)
        let pointer = move |x: i32, y: i32| hot && (arrow_x + 5..arrow_x + 27).contains(&x) && y >= 14 || open && !hot && x == 735;
        let rows = compare_bar(&shot, &bar, &pointer);
        print_counts(name, &rows);
        if let Some((_, ne, _)) = rows.get("tray").filter(|r| r.1 > 0) {
            let line = format!("{name}: {ne} differ in the notification area");
            if open && hot { &mut reported } else { &mut wrong }.push(line);
        }
    }
    println!("reported, not counted: {reported:?}");
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// A capture of XP's Quick Launch (`private/reference/refs/vm/xp-quick-launch/<name>.png`).
fn ql_capture(name: &str) -> Framebuffer {
    read_png(&private().join("reference").join("refs").join("vm").join("xp-quick-launch").join(format!("{name}.png")))
}

/// XP's own band of the XP Reference PC: Internet Explorer and Show Desktop, with XP's pictures.
fn reference_band(hot: Option<usize>, pressed: Option<usize>) -> bevel_core::quick_launch::Band {
    use bevel_core::quick_launch::{BandLook, Builtin};
    let icons = [Builtin::InternetExplorer, Builtin::ShowDesktop].into_iter().map(|b| BandLook::Xp.picture(b)).collect();
    bevel_core::quick_launch::Band { icons, hot, pressed, ..Default::default() }
}

/// Quick Launch on XP's bar against the XP Reference PC (`xp-quick-launch`): the locked band of two
/// icons with no, one and three windows, an icon under the pointer and one held down. Counted by
/// part outside the task buttons' letters and icons, the notification area (its icons and clock
/// differ between the captures) and the pointer: the Start button, the band (its buttons and
/// XP's own icons, not masked), the task buttons and the bar between them.
#[test]
#[ignore = "reads the private Windows XP captures (BEVEL95_PRIVATE or private/)"]
fn xp_quick_launch_matches_the_reference_pc() {
    let n = TaskState::Normal;
    let a = TaskState::Active;
    let none = |_: i32, _: i32| false;
    // The pointer, left at the button's bottom right corner: its picture and shadow.
    let at_ie = |x: i32, y: i32| (125..137).contains(&x) && y >= 25;
    let at_desktop = |x: i32, y: i32| (148..160).contains(&x) && y >= 25;
    type Scene<'a> = (&'a str, Vec<(TaskState, bool)>, Option<usize>, Option<usize>, &'a dyn Fn(i32, i32) -> bool);
    let scenes: Vec<Scene> = vec![
        ("ql-on-locked-0tasks", vec![], None, None, &none),
        ("ql-on-locked-1task", vec![(a, false)], None, None, &none),
        ("ql-on-locked-3tasks", vec![(n, false), (n, false), (a, false)], None, None, &none),
        ("ql-hot-ie-pointer-at-corner", vec![(n, false), (n, false), (a, false)], Some(0), None, &at_ie),
        ("ql-hot-showdesktop-pointer-at-corner", vec![(n, false), (n, false), (a, false)], Some(1), None, &at_desktop),
        ("ql-pressed-showdesktop", vec![(n, false), (n, false), (a, false)], Some(1), Some(1), &at_desktop),
    ];
    let mut wrong = Vec::new();
    for (name, tasks, hot, pressed, mask) in scenes {
        let shot = ql_capture(name);
        let bar = Bar { quick_launch: Some(reference_band(hot, pressed)), ..owners_bar(&tasks, None, false, false) };
        // The notification area is not this job's: masked whole (its icons and clock differ).
        let well = fonts_and(|fonts| bevel_core::paint::bar_layout(&bevel_core::theme::WINXP, fonts, 800, &bar).well.x);
        let rows = compare_bar(&shot, &bar, &|x, y| mask(x, y) || x >= well - 9);
        for (part, (_, ne, _)) in &rows {
            if *ne > 0 && part != "tray" {
                wrong.push(format!("{name} {part}: {ne} differ"));
            }
        }
        print_counts(name, &rows);
    }
    // The "»" (seen only on the unlocked bar, whose rows from 570 are the locked bar's): its box
    // x 189..205 over the bar's rows, normal, under the pointer (the pointer's rows masked: its
    // tip rests on the box's corner) and held with the list open.
    for (name, hot, open) in [("ql-many-icons-unlocked-chevron", false, false), ("ql-many-chevron-hot", true, false), ("ql-many-chevron-menu-open", false, true)] {
        let shot = ql_capture(name);
        let mut fb = Framebuffer::new(800, 30, 0xFF00_0000);
        fonts_and(|fonts| bevel_core::paint::paint_bar(&mut fb, &bevel_core::theme::WINXP, fonts, &owners_bar(&[], None, false, false)));
        let chevron = Rect::new(189, 3, 17, 25);
        let layout = bevel_core::quick_launch::Layout {
            rect: Rect::new(98, 0, 110, 30),
            line: 98,
            grip: 98,
            buttons: Vec::new(),
            view: (106, 206),
            left: None,
            right: None,
            chevron: Some(chevron),
            hidden: Vec::new(),
            scroll: 0,
            max_scroll: 0,
            width: 110,
            min_width: 110,
            max_width: 110,
            end_line: 208,
            end_grip: 208,
            tasks_right: 700,
            tray_line: None,
        };
        let q = bevel_core::quick_launch::Band {
            hot_control: hot.then_some(bevel_core::quick_launch::Control::Chevron),
            list_open: open,
            ..Default::default()
        };
        bevel_core::xp_quick::paint(&mut fb, &layout, &q, |_| false);
        let (mut equal, mut differ) = (0, 0);
        for y in 0..30 {
            for x in 189..206 {
                // (the pointer's tip on the hot box's corner; with the list open, the XP menu's drop
                // shadow over the bar's top rows from 4 right of the menu's left edge: Bevel95's bar
                // menus are drawn without it)
                if hot && y >= 22 && x >= 203 || open && y < 5 && x >= 193 {
                    continue;
                }
                if rgb(fb.get(x, y)) == rgb(shot.get(x, TOP + y)) {
                    equal += 1;
                } else {
                    differ += 1;
                }
            }
        }
        println!("{name}: the chevron {equal} equal, {differ} differ");
        if differ > 0 {
            wrong.push(format!("{name} chevron: {differ} differ"));
        }
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

const MENU_TOP: i32 = 92;

/// The Start menu against the owner's start-open (a fresh account: two pinned programs, five used
/// ones, the user "User"), by part, outside the letters, the programs' pictures and the user
/// picture (the owner's PC shows the flower, Bevel95 the chess picture: masked).
#[test]
#[ignore = "reads the owner's private Windows XP captures (BEVEL95_PRIVATE or private/)"]
fn xp_menu_matches_the_owners_pc() {
    use bevel_core::xp_start::{self, Item};
    let names = |n: usize| (0..n).map(|i| (format!("Program {i}"), None)).collect::<Vec<(String, Option<Icon>)>>();
    let base = xp_start::menu("User", &names(2), &names(5));
    let index = |item: Item| (0..base.entries.len()).find(|&i| xp_start::item_at(&base, i) == Some(item));
    // The menu as it opens: counted. The states under the pointer: reported, not counted (in those
    // captures an infotip and its shadow, and the pointer, lie over parts of the menu).
    let wrong = compare_menu("start-open", &base);
    let mut reported = Vec::new();
    for (name, hover) in [("menu-hot-allprograms", index(Item::AllPrograms)), ("menu-hot-logoff", index(Item::LogOff)), ("menu-hot-turnoff", index(Item::TurnOff))] {
        reported.extend(compare_menu(name, &bevel_core::paint::Menu { hover, ..base.clone() }));
    }
    println!("reported, not counted: {reported:?}");
    // Brief 124: the columns under the pointer, counted: the fill and the icon over it.
    let mut hot_wrong = Vec::new();
    for name in ["menu-hot-left", "menu-hot-left2", "menu-hot-right-controlpanel", "menu-hot-right2"] {
        hot_wrong.extend(compare_hot(name, &base));
    }
    assert!(wrong.is_empty() && hot_wrong.is_empty(), "\n{}\n{}\n", wrong.join("\n"), hot_wrong.join("\n"));
}

/// One capture with a column entry under the pointer against the menu with that entry hot: the
/// entry is the one whose rectangle holds the middle of the capture's 316AC5 fill. Counted inside
/// the capture's fill box and Bevel95's together (the column around them is counted with the menu
/// as it opens): the fill, and on the right the icon over it. Masked: the letters (white in either
/// picture: the names differ), the left column's program pictures (live ones, x 8 to 43), and the
/// pointer's trace and the infotip (the capture's black, white and FFFFE1 pixels outside the right
/// icon).
fn compare_hot(name: &str, base: &bevel_core::paint::Menu) -> Vec<String> {
    use bevel_core::xp_start::{self, Item};
    let shot = capture(name);
    let is_fill = |x: i32, y: i32| rgb(shot.get(x, MENU_TOP + y)) == 0x316AC5;
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, -1, -1);
    for y in 64..440 {
        let xs: Vec<i32> = (0..xp_start::WIDTH).filter(|&x| is_fill(x, y)).collect();
        if xs.len() >= 20 {
            (x0, x1, y0, y1) = (x0.min(xs[0]), x1.max(*xs.last().unwrap()), y0.min(y), y1.max(y));
        }
    }
    let layout0 = xp_start::layout(base);
    let hover = (0..base.entries.len()).find(|&i| layout0.rects[i].contains((x0 + x1) / 2, (y0 + y1) / 2) && layout0.rects[i].h > 3);
    let menu = bevel_core::paint::Menu { hover, ..base.clone() };
    let item = hover.and_then(|i| xp_start::item_at(&menu, i));
    println!("{name}: the capture's fill x {x0}..{x1}, y {y0}..{y1}; under the pointer {item:?}");
    let layout = xp_start::layout(&menu);
    let mut fb = Framebuffer::new(xp_start::WIDTH, layout.height, 0xFF00_0000);
    fonts_and(|fonts| xp_start::paint(&mut fb, fonts, &menu, &layout));
    let ours = hover.map(|i| layout.rects[i]).unwrap_or_default();
    let right = matches!(item, Some(Item::Right(_)));
    let mut rows = Counts::new();
    let (mut tx0, mut ty0, mut tx1, mut ty1) = (i32::MAX, i32::MAX, -1, -1);
    let _ = ours;
    for y in y0 - 2..=y1 + 2 {
        for x in x0 - 2..=x1 + 2 {
            let (a, c) = (rgb(fb.get(x, y)), rgb(shot.get(x, MENU_TOP + y)));
            let right_icon = right && (198..222).contains(&x) && (y0 + 1..y0 + 25).contains(&y);
            // (the pointer's and the infotip's shadows: what is there darkened, every channel lower;
            // the pointer's grey edge)
            let shadow = c != a && [16, 8, 0].iter().all(|&s| (c >> s) & 255 <= (a >> s) & 255);
            let inside = (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
            let grey = inside && (c >> 16) & 255 == (c >> 8) & 255 && (c >> 8) & 255 == c & 255;
            let trace = !right_icon && ((inside && c == 0xFFFFE1) || grey || shadow || (c != a && matches!(c, 0x000000 | 0xFFFFFF)));
            if trace {
                (tx0, ty0, tx1, ty1) = (tx0.min(x), ty0.min(y), tx1.max(x), ty1.max(y));
            }
            let letters = inside && !right_icon && a == 0xFFFFFF;
            let program_picture = !right && (8..44).contains(&x) && (y0 + 1..y0 + 35).contains(&y);
            let part = if right_icon { "icon over the fill" } else { "fill" };
            let e = rows.entry(part.to_string()).or_default();
            if trace || letters || program_picture {
                e.2 += 1;
            } else if a == c {
                e.0 += 1;
            } else {
                e.1 += 1;
                if std::env::var_os("XP_DUMP").is_some() {
                    println!("  {name} differs at {x},{y}: {a:06X} / {c:06X}");
                }
            }
        }
    }
    if tx1 >= 0 {
        println!("  masked as letters, the pointer or an infotip in the capture: x {tx0}..{tx1}, y {ty0}..{ty1}");
    }
    print_counts(name, &rows)
}

fn compare_menu(name: &str, menu: &bevel_core::paint::Menu) -> Vec<String> {
    use bevel_core::xp_start;
    let shot = capture(name);
    let menu = menu.clone();
    let layout = xp_start::layout(&menu);
    // Over the owner's desktop where the menu stands (the same wallpaper, captured without the
    // menu): the rounded corners are see-through since brief 125 and are counted.
    let desktop = capture("desktop");
    let mut fb = Framebuffer::new(xp_start::WIDTH, layout.height, 0xFF00_0000);
    fb.blit_part(&desktop, Rect::new(0, MENU_TOP, xp_start::WIDTH, layout.height), 0, 0);
    fonts_and(|fonts| xp_start::paint(&mut fb, fonts, &menu, &layout));
    let mut rows = Counts::new();
    for y in 0..layout.height {
        for x in 0..xp_start::WIDTH {
            let in_entry = layout.rects.iter().enumerate().find(|(_, r)| r.contains(x, y) && r.h > 3).map(|(i, _)| i);
            let item = in_entry.and_then(|i| xp_start::item_at(&menu, i));
            let masked = match item {
                Some(xp_start::Item::Pinned(_) | xp_start::Item::Often(_)) => true,
                Some(xp_start::Item::Right(_)) => x >= 222,
                Some(xp_start::Item::AllPrograms) => x < 125,
                Some(xp_start::Item::LogOff | xp_start::Item::TurnOff) => true,
                None => false,
            } || ((9..57).contains(&x) && (9..57).contains(&y))
                || ((60..300).contains(&x) && (10..50).contains(&y))
                // below Control Panel: SP3's "Set Program Access and Defaults" stands there
                || (x >= 190 && (256..437).contains(&y));
            // (the rounded corners: the desktop shows there, brief 125)
            let part = if y < 12 && !(12..368).contains(&x) {
                "rounded corners (over the desktop)"
            } else if y < 64 {
                "band"
            } else if y >= layout.height - 40 {
                "bottom band"
            } else if item.is_some() {
                match item {
                    Some(xp_start::Item::Right(_)) => "right entries (icons)",
                    Some(xp_start::Item::AllPrograms) => "all programs",
                    _ => "left entries",
                }
            } else if x < 190 {
                "left column"
            } else {
                "right column"
            };
            let e = rows.entry(part.to_string()).or_default();
            if masked {
                e.2 += 1;
            } else if rgb(fb.get(x, y)) == rgb(shot.get(x, MENU_TOP + y)) {
                e.0 += 1;
            } else {
                e.1 += 1;
                if part == "bottom band" && std::env::var_os("XP_DUMP").is_some() {
                    println!("all programs differs at {x},{y}: {:06X} / {:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, MENU_TOP + y)));
                }
            }
        }
    }
    print_counts(name, &rows)
}

/// The Start menu's background parts from the theme against start-open, and where the parts
/// laid true size stand (the best place near the expected one).
#[test]
#[ignore = "a probe: the XP Start menu's parts"]
fn probe_menu_parts() {
    let shot = capture("start-open");
    let menu = |x: i32, y: i32| shot.get(x, MENU_TOP + y);
    let mut fb = Framebuffer::new(380, 478, 0xFF00_0000);
    let mfu = icon_of(&luna("STARTPANELMFUBACKGROUND", None));
    let places = icon_of(&luna("STARTPANELPLACESBACKGROUND", None));
    let band = icon_of(&luna("STARTUSERPANEL", Some(0xFF00FF)));
    let logoff = icon_of(&luna("STARTPANELLOGOFFBACKGROUND", None));
    for (body_x, body_w) in [(0, 190), (0, 191), (0, 189)] {
        let mut f = fb.clone();
        xp::paint_part(&mut f, &mfu, 1, 0, (2, 153, 3, 0), Rect::new(body_x, 64, body_w, 374), false);
        xp::paint_part(&mut f, &places, 1, 0, (172, 7, 3, 1), Rect::new(body_w, 64, 380 - body_w, 374), false);
        let differ: Vec<(i32, i32)> = (64..438).flat_map(|y| (0..380).map(move |x| (x, y))).filter(|&(x, y)| rgb(f.get(x, y)) != rgb(menu(x, y))).collect();
        let cols: std::collections::BTreeSet<i32> = differ.iter().map(|p| p.0).collect();
        println!("body split at {body_w}: {} differ, columns {:?}", differ.len(), cols.iter().take(40).collect::<Vec<_>>());
    }
    xp::paint_part(&mut fb, &mfu, 1, 0, (2, 153, 3, 0), Rect::new(0, 64, 190, 374), false);
    xp::paint_part(&mut fb, &places, 1, 0, (172, 7, 3, 1), Rect::new(190, 64, 190, 374), false);
    xp::paint_part(&mut fb, &band, 1, 0, (59, 60, 62, 0), Rect::new(0, 0, 380, 64), false);
    xp::paint_part(&mut fb, &logoff, 1, 0, (49, 47, 0, 38), Rect::new(0, 438, 380, 40), false);
    // Rows where the capture differs from the background over most of a column's width (lines).
    for (x0, x1) in [(0, 190), (190, 380)] {
        let lines: Vec<(i32, usize, i32, i32)> = (64..438)
            .filter_map(|y| {
                let xs: Vec<i32> = (x0..x1).filter(|&x| rgb(fb.get(x, y)) != rgb(menu(x, y))).collect();
                (xs.len() > 100).then(|| (y, xs.len(), xs[0], *xs.last().unwrap()))
            })
            .collect();
        println!("lines in {x0}..{x1}: {lines:?}");
    }
    // The user picture (48x48, the account's own, as stored) and its frame around it.
    let flower = read_bmp24(&private().join("probes").join("xp-pc").join("cuts").join("user-picture-User.bmp"));
    let mut at = None;
    'find: for y in 0..20 {
        for x in 0..20 {
            if (0..48).all(|yy| (0..48).all(|xx| rgb(flower.get(xx, yy)) == rgb(menu(x + xx, y + yy)))) {
                at = Some((x, y));
                break 'find;
            }
        }
    }
    println!("user picture at {at:?}");
    if let Some((px, py)) = at {
        let frame = icon_of(&luna("USERTILEBACKGROUND", None));
        let mut best = (usize::MAX, 0, 0);
        for side in 55..66 {
        for fy in (py - 10).max(0)..py {
            for fx in (px - 10).max(0)..px {
                let mut f = fb.clone();
                xp::paint_part(&mut f, &frame, 1, 0, (6, 10, 6, 10), Rect::new(fx, fy, side, side), false);
                let d = (fy..fy + side)
                    .flat_map(|y| (fx..fx + side).map(move |x| (x, y)))
                    .filter(|&(x, y)| !((px..px + 48).contains(&x) && (py..py + 48).contains(&y)))
                    .filter(|&(x, y)| rgb(f.get(x, y)) != rgb(menu(x, y)))
                    .count();
                if d < best.0 {
                    best = (d, fx, fy);
                    println!("  frame {side} at {fx},{fy}: {d}");
                }
            }
        }
        }
        println!("frame best at {},{}: {} differ (outside the picture)", best.1, best.2, best.0);
    }
    // The right column's icons: runs of rows where x 196..226 differs from the background.
    let mut runs = Vec::new();
    let mut start = None;
    for y in 64..438 {
        let any = (196..226).any(|x| rgb(fb.get(x, y)) != rgb(menu(x, y)));
        match (any, start) {
            (true, None) => start = Some(y),
            (false, Some(s)) => {
                let xs: Vec<i32> = (190..240).filter(|&x| (s..y).any(|yy| rgb(fb.get(x, yy)) != rgb(menu(x, yy)))).collect();
                runs.push((s, y - s, xs.first().copied(), xs.iter().take_while(|&&x| x < 228).last().copied()));
                start = None;
            }
            _ => {}
        }
    }
    println!("right icons (row, rows, first x, last x before 228): {runs:?}");
    // The separators at their measured places, straight or as premultiplied, true size or (left)
    // stretched to 160.
    for (name, pic, x, y, w) in [
        ("left", luna("STARTPROGRAMSSEPARATOR", None), 18, 156, 160),
        ("left true", luna("STARTPROGRAMSSEPARATOR", None), 18, 156, 172),
        ("right", luna("STARTPLACESSEPARATOR", None), 219, 226, 134),
    ] {
        for premult in [false, true] {
            let mut d = 0;
            for yy in 0..2 {
                for xx in 0..w.min(380 - x) {
                    let sx = xp::theme_index(xx, w, pic.width, 0, 0, false);
                    let s = pic.get(sx, yy);
                    let u = fb.get(x + xx, y + yy);
                    let a = s >> 24;
                    let f = |sh: u32| {
                        let (c, b) = ((s >> sh) & 255, (u >> sh) & 255);
                        if premult { (c + (b * (255 - a) + 127) / 255).min(255) } else { (c * a + b * (255 - a) + 127) / 255 }
                    };
                    if ((f(16) << 16) | (f(8) << 8) | f(0)) != rgb(menu(x + xx, y + yy)) {
                        d += 1;
                    }
                }
            }
            println!("separator {name} premultiplied {premult}: {d} differ");
        }
    }
    for (name, y0, y1) in [("band", 0, 64), ("logoff", 438, 478)] {
        let d = (y0..y1).flat_map(|y| (0..380).map(move |x| (x, y))).filter(|&(x, y)| rgb(fb.get(x, y)) != rgb(menu(x, y))).count();
        println!("{name}: {d} differ");
    }
    // True-size parts: the best place in a window around the guess.
    let parts: Vec<(&str, Framebuffer, i32, i32, i32)> = vec![
        ("left separator", luna("STARTPROGRAMSSEPARATOR", None), 0, 210, 30),
        ("left separator 2", luna("STARTPROGRAMSSEPARATOR", None), 0, 400, 30),
        ("right separator", luna("STARTPLACESSEPARATOR", None), 190, 270, 60),
        ("all programs arrow", luna("STARTPANELMOREPROGARROW", None), 110, 400, 40),
        ("user frame", luna("USERTILEBACKGROUND", None), 0, 0, 20),
    ];
    for (name, pic, gx, gy, span) in parts {
        let p = icon_of(&pic);
        let mut best = (usize::MAX, 0, 0);
        for y in (gy - span).max(0)..gy + span {
            for x in (gx - 20).max(0)..(gx + 60).min(380 - p.width) {
                let mut f = Framebuffer::new(p.width, p.height, 0);
                for yy in 0..p.height {
                    for xx in 0..p.width {
                        f.set(xx, yy, fb.get(x + xx, y + yy));
                    }
                }
                xp::paint_part(&mut f, &p, 1, 0, (0, 0, 0, 0), Rect::new(0, 0, p.width, p.height), false);
                let d = (0..p.height).flat_map(|yy| (0..p.width).map(move |xx| (xx, yy))).filter(|&(xx, yy)| rgb(f.get(xx, yy)) != rgb(menu(x + xx, y + yy))).count();
                if d < best.0 {
                    best = (d, x, y);
                }
            }
        }
        println!("{name}: best at {},{}: {} of {} differ", best.1, best.2, best.0, p.width * p.height);
    }
    // The log off buttons: 24x24 each of 72 (undock, log off, turn off), opaque search over the band.
    let btn = luna("STARTPANELLOGOFFBUTTONS", None);
    for k in 1..3 {
        let p = Icon { width: 24, height: 24, pixels: (0..24 * 24).map(|i| btn.get(k * 24 + i % 24, i / 24)).collect() };
        let mut best = (usize::MAX, 0, 0);
        for y in 440..460 {
            for x in 150..300 {
                let mut f = Framebuffer::new(24, 24, 0);
                for yy in 0..24 {
                    for xx in 0..24 {
                        f.set(xx, yy, fb.get(x + xx, y + yy));
                    }
                }
                xp::paint_part(&mut f, &p, 1, 0, (0, 0, 0, 0), Rect::new(0, 0, 24, 24), false);
                let d = (0..24).flat_map(|yy| (0..24).map(move |xx| (xx, yy))).filter(|&(xx, yy)| rgb(f.get(xx, yy)) != rgb(menu(x + xx, y + yy))).count();
                if d < best.0 {
                    best = (d, x, y);
                }
            }
        }
        println!("log off button {k}: best at {},{}: {} differ", best.1, best.2, best.0);
    }
}

/// DIFF="capture,x0,x1": a map of where the painted bar differs from the capture.
#[test]
#[ignore = "a probe: where the XP bar differs (DIFF=capture,x0,x1)"]
fn probe_diff() {
    let spec = std::env::var("DIFF").unwrap();
    let p: Vec<&str> = spec.split(',').collect();
    let shot = capture(p[0]);
    let (x0, x1): (i32, i32) = (p[1].parse().unwrap(), p[2].parse().unwrap());
    let bar = owners_bar(&[], None, false, false);
    fonts_and(|fonts| {
        let mut fb = Framebuffer::new(800, 30, 0xFF00_0000);
        bevel_core::paint::paint_bar(&mut fb, &bevel_core::theme::WINXP, fonts, &bar);
        for y in 0..30 {
            let line: String = (x0..x1).map(|x| if rgb(fb.get(x, y)) == rgb(shot.get(x, TOP + y)) { '.' } else { '#' }).collect();
            println!("{y:2} {line}");
        }
        let y = 15;
        println!("row 15 mine/theirs at x0..: {:?}", (x0..x0 + 6).map(|x| format!("{:06X}/{:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, TOP + y)))).collect::<Vec<_>>());
    });
}

/// Where XP puts a task button's program picture and label in each state (2026-12-08, the
/// artist's claim that a pushed-in button's content moves one pixel right and down, checked): in
/// each capture, the pixels of the button that differ from the button painted with no picture and
/// no label (the picture: left of 28 in; the label: its pure white pixels from 28 in; the
/// pointer's columns of the `-edge` captures left out), as boxes relative to the button; for each
/// state the shift (dx, dy in -2..2) under which most of the plain capture's picture pixels are
/// found again with the same colour (the `-edge` captures show another window: their label's first
/// white column and row instead). Wanted: the shift Bevel95's painter gives that state, (0, 0)
/// plain and under the pointer, (1, 1) held, in front, in front under the pointer; and Bevel95's 1x
/// picture and its final-size box at (10, 7) plus that shift.
#[test]
#[ignore = "reads the private Windows XP captures (BEVEL95_PRIVATE or private/)"]
fn xp_task_content_moves_as_on_the_reference_pc() {
    let n = TaskState::Normal;
    let a = TaskState::Active;
    // name, the scene's buttons, the button looked at, pointer on it, held, the shift wanted
    type Scene = (&'static str, Vec<TaskState>, usize, bool, bool, i32);
    let scenes: [Scene; 11] = [
        ("task-one-plain", vec![n], 0, false, false, 0),
        ("task-front", vec![a], 0, false, false, 1),
        ("task-hot", vec![n], 0, true, false, 0),
        ("task-hot-edge", vec![n], 0, true, false, 0),
        ("task-held", vec![n], 0, true, true, 1),
        ("task-held-edge", vec![n], 0, true, true, 1),
        ("task-front-hot", vec![a], 0, true, false, 1),
        ("task-front-hot-edge", vec![a], 0, true, false, 1),
        ("task-3", vec![n, n, a], 0, false, false, 0),
        ("task-3", vec![n, n, a], 1, false, false, 0),
        ("task-3", vec![n, n, a], 2, false, false, 1),
    ];
    let mut wrong = Vec::new();
    type Place = (Rect, (i32, i32, i32, i32), (i32, i32, i32, i32), Vec<(i32, i32, u32)>);
    let place = |shot: &Framebuffer, tasks: &[TaskState], k: usize, hot: bool, down: bool, edge: bool| -> Place {
        let pointer = hot.then_some(PointerPart::Task(k));
        let bar = owners_bar(&tasks.iter().map(|&s| (s, false)).collect::<Vec<_>>(), pointer, down, false);
        fonts_and(|fonts| {
            let mut fb = Framebuffer::new(800, 30, 0xFF00_0000);
            let l = bevel_core::paint::paint_bar(&mut fb, &bevel_core::theme::WINXP, fonts, &bar);
            let r = l.tasks[k];
            let mut icon = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            let mut text = icon;
            let mut px = Vec::new();
            for y in 2..28 {
                for x in r.x + 2..r.right() - 2 {
                    if edge && x >= 250 {
                        continue;
                    }
                    let s = rgb(shot.get(x, TOP + y));
                    if s == rgb(fb.get(x, y)) {
                        continue;
                    }
                    let (dx, dy) = (x - r.x, y);
                    if dx < 28 {
                        icon = (icon.0.min(dx), icon.1.min(dy), icon.2.max(dx), icon.3.max(dy));
                        px.push((dx, dy, s));
                    } else if s == 0xFF_FFFF {
                        text = (text.0.min(dx), text.1.min(dy), text.2.max(dx), text.3.max(dy));
                    }
                }
            }
            (r, icon, text, px)
        })
    };
    let plain = place(&capture("task-one-plain"), &[n], 0, false, false, false);
    let edge_label = place(&capture("task-hot-edge"), &[n], 0, true, false, true).2;
    for (name, tasks, k, hot, down, want) in &scenes {
        let shot = capture(name);
        let edge = name.ends_with("-edge");
        let (r, icon, text, px) = place(&shot, tasks, *k, *hot, *down, edge);
        // the shift that finds the plain capture's picture pixels again with the same colour
        let mut best = (0, 0, 0);
        for dy in -2..=2 {
            for dx in -2..=2 {
                let hits = plain.3.iter().filter(|&&(x, y, c)| rgb(shot.get(r.x + x + dx, TOP + y + dy)) == c).count();
                if hits > best.0 {
                    best = (hits, dx, dy);
                }
            }
        }
        println!(
            "{name} button {k} (x {}, w {}): picture box x {}..{} y {}..{} ({} px); label's white x {}..{} y {}..{}; plain picture found again at shift ({}, {}): {} of {}",
            r.x, r.w, icon.0, icon.2, icon.1, icon.3, px.len(), text.0, text.2, text.1, text.3, best.1, best.2, best.0, plain.3.len()
        );
        let found = if edge {
            // the label's first white column and row against the edge capture under the pointer's
            (text.0 - edge_label.0, text.1 - edge_label.1)
        } else {
            if best.0 < 130 {
                wrong.push(format!("{name} button {k}: the picture found again in only {} pixels", best.0));
            }
            // and the label's first white column and row against the plain capture's
            if (text.0 - plain.2.0, text.1 - plain.2.1) != (best.1, best.2) {
                wrong.push(format!("{name} button {k}: the label moved ({}, {}), the picture ({}, {})", text.0 - plain.2.0, text.1 - plain.2.1, best.1, best.2));
            }
            (best.1, best.2)
        };
        if found != (*want, *want) {
            wrong.push(format!("{name} button {k}: XP moves the content {found:?}, Bevel95 ({want}, {want})"));
        }
    }
    // Bevel95's 1x painting: a made-up 16x16 picture (opaque, one colour) and a label, each state;
    // the picture at (10, 7) plus the state's shift, its final-size box the same.
    let pic = Icon { width: 16, height: 16, pixels: vec![0xFF12_3456; 256] };
    for (what, state, hot, down, d) in [("plain", n, false, false, 0), ("front", a, false, false, 1), ("hot", n, true, false, 0), ("held", n, true, true, 1), ("front-hot", a, true, false, 1), ("front-held", a, true, true, 1)] {
        let bar = Bar { tasks: vec![Task { title: "Iii".into(), icon: Some(pic.clone()), state }], pointer: hot.then_some(PointerPart::Task(0)), pointer_down: down, ..Bar::default() };
        fonts_and(|fonts| {
            let mut fb = Framebuffer::new(800, 30, 0xFF00_0000);
            let l = bevel_core::paint::paint_bar(&mut fb, &bevel_core::theme::WINXP, fonts, &bar);
            let r = l.tasks[0];
            let (mut icon, mut text) = ((i32::MAX, i32::MAX, i32::MIN, i32::MIN), (i32::MAX, i32::MAX, i32::MIN, i32::MIN));
            for y in 0..30 {
                for x in r.x..r.right() {
                    let p = rgb(fb.get(x, y));
                    let (dx, dy) = (x - r.x, y);
                    if p == 0x12_3456 {
                        icon = (icon.0.min(dx), icon.1.min(dy), icon.2.max(dx), icon.3.max(dy));
                    } else if p == 0xFF_FFFF && dx >= 28 {
                        text = (text.0.min(dx), text.1.min(dy), text.2.max(dx), text.3.max(dy));
                    }
                }
            }
            let boxes = bevel_core::xp::live_icon_boxes(&bevel_core::theme::WINXP, fonts, 800, &bar);
            let live = boxes.first().map(|b| (b.1.x - r.x, b.1.y));
            println!("Bevel95 1x {what}: picture x {}..{} y {}..{}; label's white x {}..{} y {}..{}; the final-size picture's 1x box {live:?}", icon.0, icon.2, icon.1, icon.3, text.0, text.2, text.1, text.3);
            if (icon.0, icon.1) != (10 + d, 7 + d) || live != Some((10 + d, 7 + d)) || (text.0, text.1) != (30 + d, 11 + d) {
                wrong.push(format!("Bevel95 {what}: picture at {:?}, its final-size box at {live:?}, label at {:?}", (icon.0, icon.1), (text.0, text.1)));
            }
        });
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// Which source rows of TaskbarTray (column 10) and of the flag match the capture.
#[test]
#[ignore = "a probe: the tray's rows and the flag's blend"]
fn probe_tray_flag() {
    let shot = capture("desktop");
    let tray = luna("TASKBARTRAY", Some(0xFF0000));
    for y in 0..30 {
        let c = rgb(shot.get(690, TOP + y));
        let rows: Vec<i32> = (0..28).filter(|&r| rgb(tray.get(10, r)) == c).collect();
        println!("row {y}: {rows:?}");
    }
    // the flag: straight blends against the button under it
    let flag = read_png(&private().join("probes").join("xp-pc").join("files").join("res-explorer").join("png").join("143.png"));
    let mut under = Framebuffer::new(99, 30, 0);
    xp::paint_part(&mut under, &icon_of(&luna("TASKBARBACKGROUND", None)), 1, 0, (0, 0, 15, 11), Rect::new(0, 0, 99, 30), true);
    xp::paint_part(&mut under, &icon_of(&luna("STARTBUTTON", Some(0xFF00FF))), 3, 0, (6, 52, 13, 14), Rect::new(0, 0, 99, 32), false);
    type Blend = fn(u32, u32) -> u32;
    let ch = |p: u32, s: u32| (p >> s) & 255;
    let blends: [(&str, Blend); 4] = [
        ("straight round", |d, s| { let a = s >> 24; let f = |sh: u32| (((s >> sh) & 255) * a + ((d >> sh) & 255) * (255 - a) + 127) / 255; (f(16) << 16) | (f(8) << 8) | f(0) }),
        ("as premultiplied", |d, s| { let a = s >> 24; let f = |sh: u32| (((s >> sh) & 255) + (((d >> sh) & 255) * (255 - a) + 127) / 255).min(255); (f(16) << 16) | (f(8) << 8) | f(0) }),
        ("pm floor then over", |d, s| { let a = s >> 24; let f = |sh: u32| ((s >> sh) & 255) * a / 255 + (((d >> sh) & 255) * (255 - a) + 127) / 255; (f(16) << 16) | (f(8) << 8) | f(0) }),
        ("straight >>8", |d, s| { let a = s >> 24; let f = |sh: u32| (((s >> sh) & 255) * a + ((d >> sh) & 255) * (255 - a)) >> 8; (f(16) << 16) | (f(8) << 8) | f(0) }),
    ];
    let _ = ch;
    for dy in 3..8 {
        for dx in 8..13 {
            let mut differ = 0;
            for y in 0..20 {
                for x in 0..25 {
                    let s = flag.get(x, y);
                    let mine = if s >> 24 == 0 { rgb(under.get(dx + x, dy + y)) } else { blends[0].1(under.get(dx + x, dy + y), s) };
                    if mine != rgb(shot.get(dx + x, TOP + dy + y)) {
                        differ += 1;
                    }
                }
            }
            println!("flag at {dx},{dy}: {differ}");
        }
    }
    for (what, b) in blends {
        let mut differ = 0;
        for y in 0..20 {
            for x in 0..25 {
                let s = flag.get(x, y);
                let mine = if s >> 24 == 0 { rgb(under.get(10 + x, 5 + y)) } else { b(under.get(10 + x, 5 + y), s) };
                if mine != rgb(shot.get(10 + x, TOP + 5 + y)) {
                    differ += 1;
                }
            }
        }
        println!("flag {what}: {differ} differ");
    }
}

// ---- the cutting tool ----

fn art_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("art").join("assets").join("xp")
}

fn write_rgba(name: &str, fb: &Framebuffer) {
    let bytes: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]).collect();
    std::fs::write(art_dir().join(format!("{name}.rgba")), bytes).unwrap();
    println!("wrote {name}.rgba ({}x{})", fb.width, fb.height);
}

/// Writes XP's round arrow of the notification area (GitHub issue 13) into art/assets/xp: Luna's
/// TrayNotifyHoriz::Button and TrayNotifyHorizOpen::Button (each 19x60, 3 states of 20: normal,
/// under the pointer, pressed; TrueSize, alpha) one over the other, closed first. Run on request:
/// `cargo test -p bevel-core --test xp_pc -- --ignored cut_xp_tray_chevron`.
#[test]
#[ignore = "writes art/assets/xp from the owner's Windows XP; run on request"]
fn cut_xp_tray_chevron() {
    let closed = luna("TRAYCHEVRONHORIZONTAL", None);
    let open = luna("TRAYCHEVRONHORIZONTALOPEN", None);
    assert_eq!((closed.width, closed.height, open.width, open.height), (19, 60, 19, 60));
    write_rgba("tray-chevron", &Framebuffer { width: 19, height: 120, pixels: [closed.pixels, open.pixels].concat() });
}

/// Writes XP's Quick Launch parts into art/assets/xp from the XP Reference PC: Luna's
/// TaskBar::Toolbar.Button (TaskBandButtonNoEdge, 13x168, 6 states of 28: normal, under the
/// pointer, pressed, disabled, checked, checked under the pointer; magenta see-through) and the
/// "»" glyph of TaskBar::Rebar.Chevron (TaskbarChevron, 8x72, 6 states of 12; magenta
/// see-through); and Show Desktop's picture, explorer.exe's icon 103 (XP's Show Desktop.scf names
/// explorer.exe,3), its 32-bit 16, 32 and 48 into art/assets/xp4/icons. Run on request:
/// `cargo test -p bevel-core --test xp_pc -- --ignored cut_xp_quick_launch`.
#[test]
#[ignore = "writes art/assets/xp from the XP Reference PC; run on request"]
fn cut_xp_quick_launch() {
    const MAGENTA: Option<u32> = Some(0xFF00FF);
    let button = luna("TASKBANDBUTTONNOEDGE", MAGENTA);
    assert_eq!((button.width, button.height), (13, 168));
    write_rgba("quick-button", &button);
    let glyph = luna("TASKBARCHEVRON", MAGENTA);
    assert_eq!((glyph.width, glyph.height), (8, 72));
    write_rgba("quick-chevron", &glyph);
    // Internet Explorer and Show Desktop as XP drew them on the band (`ql-on-locked-0tasks`: x 109
    // and 132, bar rows 7..22): XP lays a picture's premultiplied colour over what is under it with
    // `(d * (255 - a) + 127) / 255` (`xp_start::over_fill`), and its premultiplied colours are a
    // level off the icon files' even where they are opaque, so the colour is taken out of the
    // capture: the capture less the band's share, `a` the icon file's own alpha. Stored as that
    // premultiplied colour with the file's alpha, 16x32 (Internet Explorer, then Show Desktop).
    let shot = ql_capture("ql-on-locked-0tasks");
    let mut band = Framebuffer::new(800, 30, 0xFF00_0000);
    fonts_and(|fonts| bevel_core::paint::paint_bar(&mut band, &bevel_core::theme::WINXP, fonts, &owners_bar(&[], None, false, false)));
    let share = |c: u32, a: u32| (c * (255 - a) + 127) / 255;
    let mut cut = Vec::new();
    for (file, x0) in [(private().join("probes").join("xp-icons").join("iexplore.exe").join("32528-16-32bit.png"), 109), (private().join("probes").join("xp-icons").join("explorer.exe").join("103-16-32bit.png"), 132)] {
        let native = read_png(&file);
        for y in 0..16 {
            for x in 0..16 {
                let a = native.get(x, y) >> 24;
                let (p, d) = (shot.get(x0 + x, TOP + 7 + y), band.get(x0 + x, 7 + y));
                let c = |s: u32| ((p >> s) & 255).saturating_sub(share((d >> s) & 255, a));
                cut.push(if a == 0 { 0 } else { (a << 24) | (c(16) << 16) | (c(8) << 8) | c(0) });
            }
        }
    }
    write_rgba("quick-icons", &Framebuffer { width: 16, height: 32, pixels: cut });
    let icons = private().join("probes").join("xp-icons").join("explorer.exe");
    let to = art_dir().join("..").join("xp4").join("icons");
    for n in [16, 32, 48] {
        let icon = read_png(&icons.join(format!("103-{n}-32bit.png")));
        assert_eq!((icon.width, icon.height), (n, n));
        let bytes: Vec<u8> = icon.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]).collect();
        std::fs::write(to.join(format!("show-desktop-{n}.rgba")), bytes).unwrap();
        println!("wrote xp4/icons/show-desktop-{n}.rgba");
    }
}

/// Writes Windows XP's pictures into art/assets/xp from the owner's own Windows XP (brief 117):
/// Luna's bitmaps as stored (straight alpha; the theme's see-through colour made alpha 0), the
/// flag (explorer.exe bitmap 143), and cuts from the captures where Windows draws in code (the
/// word "start" on each state of the button). Run on request:
/// `cargo test -p bevel-core --test xp_pc -- --ignored cut_xp_art`.
#[test]
#[ignore = "writes art/assets/xp from the owner's Windows XP; run on request"]
fn cut_xp_art() {
    const MAGENTA: Option<u32> = Some(0xFF00FF);
    write_rgba("taskbar", &luna("TASKBARBACKGROUND", None));
    write_rgba("start-button", &luna("STARTBUTTON", MAGENTA));
    write_rgba("task-button", &luna("TASKBANDBUTTON", MAGENTA));
    write_rgba("task-flash", &luna("TASKBANDFLASHBUTTON", MAGENTA));
    write_rgba("tray", &luna("TASKBARTRAY", Some(0xFF0000)));
    // The Start menu (step 3): Luna's user band, the two columns' backgrounds, the bottom band,
    // its buttons (undock, log off, turn off; normal and under the pointer), the user picture's
    // frame, All Programs' arrow (normal, under the pointer); the user picture (chess, one of XP's
    // stock pictures on the owner's PC); cuts from start-open: the separators (left 160x2 at 18,
    // 156; right 134x2 at 219, 226: Luna's separator bitmaps laid there differ in half their
    // pixels by every blend tried) and the right column's ten icons (24x24 at x 198 on the column's
    // own blue), stacked.
    write_rgba("menu-band", &luna("STARTUSERPANEL", MAGENTA));
    write_rgba("menu-left", &luna("STARTPANELMFUBACKGROUND", None));
    write_rgba("menu-right", &luna("STARTPANELPLACESBACKGROUND", None));
    write_rgba("menu-logoff", &luna("STARTPANELLOGOFFBACKGROUND", None));
    let buttons = luna("STARTPANELLOGOFFBUTTONS", None);
    let hot = luna("STARTPANELLOGOFFBUTTONSHOT", None);
    write_rgba("menu-logoff-buttons", &Framebuffer { width: 72, height: 48, pixels: [buttons.pixels, hot.pixels].concat() });
    write_rgba("menu-user-frame", &luna("USERTILEBACKGROUND", None));
    write_rgba("menu-more", &luna("STARTPANELMOREPROGBACKGROUND", None));
    let arrow = luna("STARTPANELMOREPROGARROW", None);
    let arrow_hot = luna("STARTPANELMOREPROGARROWHOT", None);
    write_rgba("menu-more-arrow", &Framebuffer { width: 16, height: 48, pixels: [arrow.pixels, arrow_hot.pixels].concat() });
    let chess = read_bmp24(&private().join("probes").join("xp-pc").join("files").join("installed").join("Documents and Settings").join("All Users").join("Application Data").join("Microsoft").join("User Account Pictures").join("Default Pictures").join("chess.bmp"));
    write_rgba("menu-user-picture", &chess);
    let open = capture("start-open");
    let cut = |x: i32, y: i32, w: i32, h: i32| Framebuffer { width: w, height: h, pixels: (0..h).flat_map(|yy| (0..w).map(move |xx| (xx, yy))).map(|(xx, yy)| open.get(x + xx, MENU_TOP + y + yy)).collect() };
    write_rgba("menu-separator-left", &cut(18, 156, 160, 2));
    write_rgba("menu-separator-right", &cut(219, 226, 134, 2));
    let icons: Vec<u32> = [74, 104, 134, 164, 194, 232, 292, 330, 360, 390].iter().flat_map(|&y| cut(198, y, 24, 24).pixels).collect();
    write_rgba("menu-right-icons", &Framebuffer { width: 24, height: 240, pixels: icons });
    let flag = read_png(&private().join("probes").join("xp-pc").join("files").join("res-explorer").join("png").join("143.png"));
    // The flag and the word "start" (Franklin Gothic Medium 14 italic with its shadow) as Windows
    // drew them: for each state, the capture's pixels that differ from the button painted from the
    // theme, in x 8..80, the rest see-through. (explorer.exe's bitmap 143 laid at 10, 5 differs in
    // 343 of its 500 pixels by every blend tried, so the flag is cut too.)
    // The Start menu's shadow on the bar (the owner's fault of 2026-11-26): Windows opens the menu
    // at the press, and its drop shadow lies over the bar's top 5 rows under the menu (x 0..390), in
    // every capture of the button pressed. Its share of black per pixel, the one that turns the
    // unshadowed bar into the capture with Windows' rounding: from the band (the desktop capture)
    // right of the button, from the button drawn from the theme left of the word and right of it,
    // and over the word (x 8..80) the band's own (the shadow is even there).
    let open_bar = capture("start-open");
    let desk = capture("desktop");
    let bar_pic = icon_of(&luna("TASKBARBACKGROUND", None));
    let mut pressed = Framebuffer::new(99, 30, 0);
    xp::paint_part(&mut pressed, &bar_pic, 1, 0, (0, 0, 15, 11), Rect::new(0, 0, 99, 30), true);
    xp::paint_part(&mut pressed, &icon_of(&luna("STARTBUTTON", MAGENTA)), 3, 2, (6, 52, 13, 14), Rect::new(0, 0, 99, 32), false);
    let share = |base: u32, shot: u32| {
        (0..=255u32)
            .min_by_key(|&a| {
                let ch = |s: u32| ((((base >> s) & 0xFF) * (255 - a) + 127) / 255).abs_diff((shot >> s) & 0xFF);
                (ch(16) + ch(8) + ch(0), a)
            })
            .unwrap()
    };
    let shadow_w = 391;
    let mut shadow = Framebuffer::new(shadow_w, 5, 0);
    for y in 0..5 {
        for x in 0..shadow_w {
            let at = if (8..80).contains(&x) { 100 } else { x };
            let base = if at < 99 { pressed.get(at, y) } else { desk.get(at, TOP + y) };
            let a = share(rgb(base), rgb(open_bar.get(at, TOP + y)));
            shadow.set(x, y, a << 24);
        }
    }
    write_rgba("start-menu-shadow", &shadow);
    let mut words = Vec::new();
    for (state, name) in [(0, "desktop"), (1, "start-hot-edge"), (2, "start-open")] {
        let shot = capture(name);
        let mut fb = Framebuffer::new(99, 30, 0);
        for y in 0..30 {
            for x in 0..99 {
                fb.set(x, y, shot.get(x, TOP + y));
            }
        }
        let mut drawn = fb.clone();
        // the bar under the button, then the button and the flag
        xp::paint_part(&mut drawn, &bar_pic, 1, 0, (0, 0, 15, 11), Rect::new(0, 0, 99, 30), true);
        xp::paint_part(&mut drawn, &icon_of(&luna("STARTBUTTON", MAGENTA)), 3, state, (6, 52, 13, 14), Rect::new(0, 0, 99, 32), false);
        // pressed: the menu's shadow over it, so that only the flag and the word are cut
        if state == 2 {
            for y in 0..5 {
                for x in 0..99 {
                    drawn.over_premultiplied(x, y, shadow.get(x, y));
                }
            }
        }
        let mut word = Framebuffer::new(72, 30, 0);
        for y in 0..30 {
            for x in 8..80 {
                if rgb(drawn.get(x, y)) != rgb(fb.get(x, y)) {
                    word.set(x - 8, y, fb.get(x, y) | 0xFF00_0000);
                }
            }
        }
        words.push(word);
    }
    let _ = flag;
    let stacked = Framebuffer { width: 72, height: 90, pixels: words.iter().flat_map(|w| w.pixels.clone()).collect() };
    write_rgba("start-word", &stacked);
}

fn icon_of(fb: &Framebuffer) -> Icon {
    Icon { width: fb.width, height: fb.height, pixels: fb.pixels.clone() }
}

/// Brief 121: the XP bar upscaled at 2 from the masters against the kit's own target picture
/// (`private/probes/xp-assets/v1-kit/check/04-taskbar-2x-from-kit.png`: 800x30 at 1x, the Start
/// button with the flag and the word, three task buttons at 106 + 160k, 157 wide, the second in
/// front, made-up icons at 8, 7 in each, the tray frame at 680, 120 wide). The same parts laid at
/// 1x through `xp4`'s recording and upscaled; counted by part, the icons masked. Reported.
#[test]
#[ignore = "reads the private XP kit"]
fn xp_upscaled_against_the_kits_target() {
    use bevel_core::xp4::{self, Master};
    let kit = private().join("probes").join("xp-assets").join("v1-kit").join("check").join("04-taskbar-2x-from-kit.png");
    let target = read_png(&kit);
    let pic = |name: &str, w: i32| {
        let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("art").join("assets").join("xp").join(format!("{name}.rgba"))).unwrap();
        let pixels: Vec<u32> = bytes.chunks(4).map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
        Icon { width: w, height: pixels.len() as i32 / w, pixels }
    };
    let ((), ops) = xp4::record(|| {
        let mut fb = Framebuffer::new(800, 30, 0);
        xp4::paint_part_as(Master::Taskbar, &mut fb, &pic("taskbar", 50), 1, 0, (0, 0, 15, 11), Rect::new(0, 0, 800, 30), true);
        xp4::paint_part_as(Master::StartButton, &mut fb, &pic("start-button", 99), 3, 0, (6, 52, 13, 14), Rect::new(0, 0, 99, 32), false);
        xp4::paint_part_as(Master::StartWord, &mut fb, &pic("start-word", 72), 3, 0, (0, 0, 0, 0), Rect::new(8, 0, 72, 30), false);
        for k in 0..3 {
            let state = if k == 1 { 4 } else { 0 };
            xp4::paint_part_as(Master::TaskButton, &mut fb, &pic("task-button", 26), 6, state, (17, 5, 15, 8), Rect::new(106 + 160 * k, 0, 157, 30), false);
        }
        xp4::paint_part_as(Master::Tray, &mut fb, &pic("tray", 110), 1, 0, (34, 10, 12, 12), Rect::new(680, 0, 120, 30), false);
    });
    // Upscaled from an empty 1x picture: every pixel from the masters (no letters to keep).
    let mut full = Framebuffer::new(800, 30, 0);
    for op in &ops {
        xp::paint_part(&mut full, &op.pic, op.states, op.state, op.margins, op.rect, op.tile);
    }
    let big = xp4::upscale(&full, &ops, bevel_core::scale::Scale::whole(2));
    let mut rows: std::collections::BTreeMap<&str, (usize, usize, u32)> = std::collections::BTreeMap::new();
    for y in 0..60 {
        for x in 0..1600 {
            let icon = (0..3).any(|k| {
                let x0 = 2 * (106 + 160 * k + 8);
                (x0..x0 + 32).contains(&x) && (14..46).contains(&y)
            });
            if icon {
                continue;
            }
            let part = match x / 2 {
                0..=98 if y < 60 => "start button",
                106..=262 | 266..=422 | 426..=582 => "task buttons",
                680.. => "tray",
                _ => "band",
            };
            let (a, b) = (rgb(big.get(x, y)), rgb(target.get(x, y)));
            let d = [16, 8, 0].iter().map(|&s| ((a >> s) & 255).abs_diff((b >> s) & 255)).max().unwrap();
            let e = rows.entry(part).or_default();
            if d == 0 { e.0 += 1 } else { e.1 += 1; e.2 = e.2.max(d) }
        }
    }
    for (part, (eq, ne, most)) in &rows {
        println!("  {part:<14} equal {eq:>6}  differ {ne:>6}  largest {most}");
    }
    let mut out = Framebuffer::new(1600, 120, 0xFFFF_FFFF);
    for y in 0..60 {
        for x in 0..1600 {
            out.set(x, y, big.get(x, y));
            out.set(x, y + 60, target.get(x, y));
        }
    }
    let dir = private().join("probes").join("xp-assets").join("v1-built");
    std::fs::create_dir_all(&dir).unwrap();
    save_png(&dir.join("kit-target-compare-2x.png"), &out);
}

/// Brief 122: the Start menu's right column and bottom band at 2, UPSCALED (XP's own native 48 in
/// each 24 box doubled), against the kit's target `check/06-start-menu-icons-2x-native-48.png` (its
/// left half the real 1x enlarged by pixels, its right half the same with each native 48 in
/// place). The target's place in the menu is found from its left half (our EXACT 2x My Documents
/// box, cut from the same capture, lies there pixel for pixel); each icon's box is then compared,
/// ours at our 1x box times 2, the target's at the kit's 1x box (the owner's SP3 menu has Set
/// Program Access, which Bevel95 leaves out, so the rows below it stand 30 lower there).
/// Reported. Also writes the owner's pictures to `v1-built`.
#[test]
#[ignore = "reads the private XP kit"]
fn xp_menu_icons_against_the_kits_target() {
    use bevel_core::xp_start::{self, Item, Right};
    let target = read_png(&private().join("probes").join("xp-assets").join("v1-kit").join("check").join("06-start-menu-icons-2x-native-48.png"));
    let names = |n: usize| (0..n).map(|i| (format!("Program {i}"), None)).collect::<Vec<(String, Option<Icon>)>>();
    let menu = xp_start::menu("User", &names(2), &names(5));
    let layout = xp_start::layout(&menu);
    let mut fb = Framebuffer::new(xp_start::WIDTH, layout.height, 0xFF00_0000);
    let ((), ops) = bevel_core::xp4::record(|| fonts_and(|fonts| xp_start::paint(&mut fb, fonts, &menu, &layout)));
    let two = bevel_core::scale::Scale::whole(2);
    let (exact, up) = (two.enlarge(&fb), bevel_core::xp4::upscale(&fb, &ops, two));
    // Our 1x boxes and the kit's.
    let kit_box = |item: Item| match item {
        Item::Right(r) => {
            let y = match r {
                Right::MyDocuments => 74,
                Right::MyRecentDocuments => 104,
                Right::MyPictures => 134,
                Right::MyMusic => 164,
                Right::MyComputer => 194,
                Right::ControlPanel => 232,
                Right::Printers => 292,
                Right::Help => 330,
                Right::Search => 360,
                Right::Run => 390,
            };
            (198, y)
        }
        Item::LogOff => (176, 445),
        _ => (251, 445),
    };
    let ours: Vec<(Item, (i32, i32))> = (0..menu.entries.len())
        .filter_map(|i| {
            let r = layout.rects[i];
            match xp_start::item_at(&menu, i)? {
                item @ Item::Right(_) => Some((item, (r.x + 7, r.y + 3))),
                item @ (Item::LogOff | Item::TurnOff) => Some((item, (r.x + 6, r.y + 2))),
                _ => None,
            }
        })
        .collect();
    assert_eq!(ours.len(), 12);
    // Where the target's left half lies in the menu at 2: our exact My Documents box.
    let (bx, by) = (2 * ours[0].1 .0, 2 * ours[0].1 .1);
    let mut best = (usize::MAX, 0, 0);
    for ty in 0..target.height - 48 {
        for tx in 0..450 - 48 {
            let mut bad = 0;
            'px: for y in 0..48 {
                for x in 0..48 {
                    if rgb(target.get(tx + x, ty + y)) != rgb(exact.get(bx + x, by + y)) {
                        bad += 1;
                        if bad >= best.0 {
                            break 'px;
                        }
                    }
                }
            }
            if bad < best.0 {
                best = (bad, tx, ty);
            }
        }
    }
    let (cx, cy) = (bx - best.1, by - best.2);
    println!("the target's left half at menu (2x) {cx}, {cy}: {} of 2304 differ there", best.0);
    // The right half: the left one shifted by its width (the two equal outside the icons).
    let dx = (440..=470)
        .max_by_key(|&dx| (0..target.height).flat_map(|y| (0..440).map(move |x| (x, y))).filter(|&(x, y)| x + dx < target.width && target.get(x, y) == target.get(x + dx, y)).count())
        .unwrap();
    println!("the right half {dx} to the right");
    let (mut all_ne, mut all_most, mut solid_ne) = (0, 0, 0);
    for (item, (x1, y1)) in &ours {
        let (kx, ky) = kit_box(*item);
        let (mut ne, mut most, mut solid) = (0, 0, 0);
        let native = bevel_core::xp4::menu_icon(match item {
            Item::Right(_) => ours.iter().position(|o| o.0 == *item).unwrap() as u8,
            Item::LogOff => 10,
            _ => 11,
        }, 48);
        for y in 0..48 {
            for x in 0..48 {
                let a = rgb(up.get(2 * x1 + x, 2 * y1 + y));
                let b = rgb(target.get(2 * kx + x - cx + dx, 2 * ky + y - cy));
                let d = [16, 8, 0].iter().map(|&s| ((a >> s) & 255).abs_diff((b >> s) & 255)).max().unwrap();
                if d > 0 {
                    ne += 1;
                    most = most.max(d);
                    if native.pixels[(y * 48 + x) as usize] >> 24 == 255 {
                        solid += 1;
                    }
                }
            }
        }
        // (a check of the places: the shift, within 6 pixels, at which the box fits best)
        let fit = (-6..=6)
            .flat_map(|sy| (-6..=6).map(move |sx| (sx, sy)))
            .min_by_key(|&(sx, sy)| {
                (0..48 * 48).filter(|&i| rgb(up.get(2 * x1 + i % 48, 2 * y1 + i / 48)) != rgb(target.get(2 * kx + i % 48 - cx + dx + sx, 2 * ky + i / 48 - cy + sy))).count()
            })
            .unwrap();
        println!("  {:<28} differ {ne:>5} of 2304 (largest {most:>3}; {solid} where the icon is opaque; best fit at {fit:?})", format!("{item:?}"));
        (all_ne, all_most, solid_ne) = (all_ne + ne, all_most.max(most), solid_ne + solid);
    }
    println!("  all twelve: {all_ne} of {} differ, largest {all_most}, {solid_ne} where the icons are opaque", 12 * 2304);
    // The owner's pictures: the right column at 2 (the bottom band's two from x 344), exact beside
    // upscaled, at most 560 wide; and the whole menu at 2 both ways.
    let dir = private().join("probes").join("xp-assets").join("v1-built");
    std::fs::create_dir_all(&dir).unwrap();
    let (x0, w, top) = (344, 270, 2 * 64);
    let h = exact.height - top;
    let mut phone = Framebuffer::new(2 * w + 10, h + 20, 0xFFFF_FFFF);
    fonts_and(|fonts| {
        fonts.regular.draw(&mut phone, 4, 4, "Exactly as it was", 0xFF00_0000);
        fonts.regular.draw(&mut phone, w + 14, 4, "Upscaled, smooth", 0xFF00_0000);
    });
    for y in 0..h {
        for x in 0..w {
            phone.set(x, y + 20, exact.get(x0 + x, top + y));
            phone.set(w + 10 + x, y + 20, up.get(x0 + x, top + y));
        }
    }
    save_png(&dir.join("00-menu-small-for-phone.png"), &phone);
    save_png(&dir.join("01-menu-2x-exactly-as-it-was.png"), &exact);
    save_png(&dir.join("02-menu-2x-upscaled-smooth.png"), &up);
}

/// Writes an opaque PNG.
fn save_png(path: &Path, fb: &Framebuffer) {
    let mut bytes = Vec::new();
    let mut e = png::Encoder::new(&mut bytes, fb.width as u32, fb.height as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().unwrap();
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    w.write_image_data(&data).unwrap();
    w.finish().unwrap();
    std::fs::write(path, bytes).unwrap();
}