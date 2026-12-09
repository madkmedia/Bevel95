//! Windows Vista against the Reference PC made from the person's own disc (2026-12-09): its
//! captures (`private/reference/refs/vm/vista/vista-*.png`, 800x600, Windows Vista Basic) and
//! Windows' own pictures taken from its files (`private/probes/vista-pc/theme`). Every test here is
//! ignored: the material is private, found through BEVEL95_PRIVATE or the `private` folder above
//! this checkout.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Icon, Rect};

/// The private folder: BEVEL95_PRIVATE, or `private` in this folder or any folder above it.
fn private() -> PathBuf {
    if let Ok(p) = std::env::var("BEVEL95_PRIVATE") {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("private"))
        .find(|d| d.join("probes").join("vista-pc").exists())
        .expect("the private folder with probes/vista-pc")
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
    read_png(&private().join("reference").join("refs").join("vm").join("vista").join(format!("vista-{name}.png")))
}

fn theme_image(id: u32) -> Framebuffer {
    read_png(&private().join("probes").join("vista-pc").join("theme").join("aero").join("IMAGE").join(format!("{id}.png")))
}

fn rgb(p: u32) -> u32 {
    p & 0xFF_FFFF
}

/// Writes an opaque PNG (for looking at the differences).
fn write_png(path: &Path, fb: &Framebuffer) {
    let file = std::io::BufWriter::new(File::create(path).unwrap());
    let mut enc = png::Encoder::new(file, fb.width as u32, fb.height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}

fn art_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("art").join("assets").join("vista")
}

fn write_rgba(name: &str, fb: &Framebuffer) {
    std::fs::create_dir_all(art_dir()).unwrap();
    let bytes: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]).collect();
    std::fs::write(art_dir().join(format!("{name}.rgba")), bytes).unwrap();
    println!("wrote {name}.rgba ({}x{})", fb.width, fb.height);
}

fn cut(img: &Framebuffer, x0: i32, y0: i32, w: i32, h: i32) -> Framebuffer {
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| img.get(x0 + x, y0 + y)).collect();
    Framebuffer { width: w, height: h, pixels }
}

/// Stacks pictures of one width top to bottom.
fn stack(parts: &[Framebuffer]) -> Framebuffer {
    let w = parts[0].width;
    assert!(parts.iter().all(|p| p.width == w));
    Framebuffer { width: w, height: parts.iter().map(|p| p.height).sum(), pixels: parts.iter().flat_map(|p| p.pixels.clone()).collect() }
}

/// The bar's top row on the 800x600 captures.
const TOP: i32 = 570;

/// Writes Windows Vista's pictures into art/assets/vista from the Reference PC: the theme's own
/// pictures as stored (premultiplied: `-pm`, aero.msstyles' IMAGE resources), and cuts from the
/// captures where the theme's picture is not known (opaque: the bar under them is the same in
/// every column, so the cut holds over any part of it). Run on request:
/// `cargo test -p bevel-core --test vista_pc -- --ignored cut_vista_art`.
#[test]
#[ignore = "writes art/assets/vista from the Vista Reference PC; run on request"]
fn cut_vista_art() {
    // TaskBar part 1: the bar, 1x30, repeated across.
    write_rgba("bar", &theme_image(737));
    // The orb's part inside the bar, 60x30, normal, under the pointer, pressed (= the Start menu
    // open), cut from the captures: the theme's own picture (StartBottom::Button, 872) laid over the
    // bar is exact in its opaque pixels but 75 of its 244 see-through ones differ by a step by every
    // blend tried (`probe_orb_blend`): Windows draws the orb as a window of its own over the bar.
    let orb: Vec<Framebuffer> = ["basic-desktop-empty", "basic-orb-hot", "basic-orb-menu-open"].iter().map(|n| cut(&capture(n), 0, TOP, 60, 30)).collect();
    write_rgba("orb", &stack(&orb));
    // TaskBand::Toolbar part 1: the task button, 134x174, 6 states of 29.
    write_rgba("task-button-pm", &theme_image(897));
    // TaskBand part 2 (FlashButton): 134x29.
    write_rgba("task-flash-pm", &theme_image(735));
    // TrayNotifyHoriz::Button and its open state at 96 DPI: 19x60, 3 states of 20.
    write_rgba("tray-arrow-pm", &theme_image(911));
    write_rgba("tray-arrow-open-pm", &theme_image(914));
    // TaskBar::Toolbar part 1: Quick Launch's button, 13x174, 6 states of 29.
    write_rgba("quick-button-pm", &theme_image(903));
    // TaskBandGroupMenu::Toolbar: the group's list (53x49) and its entry under the pointer (106x81,
    // 3 states of 27).
    write_rgba("group-list-pm", &theme_image(898));
    write_rgba("group-list-hot-pm", &theme_image(899));
    // Tooltip part 1: 10x22.
    write_rgba("tooltip-pm", &theme_image(771));
    // Menu: Vista's own check background (857), entry under the pointer (859, 4 states) and
    // separator (860); the rest of the popup menu equals Windows 7's pictures.
    write_rgba("menu-check-back-pm", &theme_image(857));
    write_rgba("menu-hot-pm", &theme_image(859));
    write_rgba("menu-separator-pm", &theme_image(860));
    // Cuts: the page arrows of a full bar (17x30, both pages alike) and Quick Launch's chevron:
    // normal (the glyph over the bar), under the pointer, pressed, each 17x30.
    write_rgba("page-arrows", &cut(&capture("basic-bar-full-ungrouped"), 614, TOP, 17, 30));
    // Quick Launch's Show desktop picture: its 13 opaque rows (the rows and columns round it are the
    // bar's own, checked when cut).
    write_rgba("quick-show-desktop", &cut(&capture("basic-desktop-empty"), 65, 579, 16, 13));
    // (the hot and pressed captures have the pointer's tip at 154,595: those few pixels of the
    // frame's bottom-right corner are taken from its mirror image at the left, the frame being
    // symmetric)
    let chevron: Vec<Framebuffer> = ["basic-ql-chevron", "basic-ql-chevron-hot-pointer", "basic-ql-chevron-pressed-pointer"]
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let mut c = cut(&capture(n), 141, TOP, 17, 30);
            if k > 0 {
                for y in 25..30 {
                    for x in 13..17 {
                        let m = c.get(16 - x, y);
                        c.set(x, y, m);
                    }
                }
            }
            c
        })
        .collect();
    write_rgba("quick-chevron", &stack(&chevron));
}

// ---- the bar against the captures ----

use bevel_core::paint::{Bar, PointerPart, Task, TaskState};
use bevel_core::quick_launch::{Band, Control};
use bevel_core::text::{Font, Fonts};

fn fonts_and<R>(f: impl FnOnce(&Fonts) -> R) -> R {
    let regular = Font::parse(include_str!("fixtures/tahoma-11px.font")).unwrap();
    let bold = Font::parse(include_str!("fixtures/tahoma-11px-bold.font")).unwrap();
    f(&Fonts { regular: &regular, bold: &bold })
}

/// One part's counts: equal, differ, masked.
type Counts = std::collections::BTreeMap<String, (usize, usize, usize)>;

/// A scene of the bar as a capture shows it.
struct Scene {
    name: &'static str,
    bar: Bar,
    /// The tray's icons left out (live pictures), and the pointer's box when it is in the picture.
    pointer: Option<(i32, i32)>,
}

const ICON: Option<Icon> = None;

fn blank_icon() -> Option<Icon> {
    Some(Icon { width: 16, height: 16, pixels: vec![0; 256] })
}

fn task(title: &str, state: TaskState) -> Task {
    Task { title: title.into(), icon: blank_icon(), state }
}

/// The bar of the Reference PC: Quick Launch's Show desktop and Switch between windows, the
/// notification icons (`icons`), a clock.
fn vista_bar(tasks: Vec<Task>, icons: usize, arrow: Option<bool>) -> Bar {
    let mut quick = Band { icons: vec![Some(bevel_core::vista::show_desktop_picture()), blank_icon()], ..Band::default() };
    quick.width = None;
    Bar {
        tasks,
        tray: vec![blank_icon(); icons],
        clock: "10:03 AM".into(),
        clock_widest: "12:00 AM".into(),
        quick_launch: Some(quick),
        xp_arrow: arrow,
        // The network and the speaker, after the programs' icons.
        system_icons: 2,
        ..Bar::default()
    }
}

/// Paints `bar` at 800 and counts by part against the capture's bar (rows 570..599): the live
/// pictures and the pointer's box masked, the letters reported apart. The clock's minute is the one
/// between 10:00 and 10:29 that fits best.
fn compare(shot: &Framebuffer, scene: &Scene) -> Counts {
    fonts_and(|fonts| {
        let layout = bevel_core::vista::bar_layout(fonts, 800, &scene.bar);
        let paint = |bar: &Bar| {
            let mut fb = Framebuffer::new(800, 30, 0xFF00_0000);
            bevel_core::vista::paint_bar(&mut fb, fonts, bar);
            fb
        };
        let in_clock = |x: i32| x >= layout.clock.x && x < layout.well.right();
        let fb = (0..30)
            .map(|m| paint(&Bar { clock: format!("10:{m:02} AM"), ..scene.bar.clone() }))
            .max_by_key(|fb| (0..30).flat_map(|y| (0..800).map(move |x| (x, y))).filter(|&(x, y)| in_clock(x) && rgb(fb.get(x, y)) == rgb(shot.get(x, TOP + y))).count())
            .unwrap();
        if let Some(dir) = std::env::var_os("VISTA_DIFF") {
            // Mine over the capture's rows, and the differences in red, for looking at.
            let mut out = Framebuffer::new(800, 90, 0xFF00_0000);
            for y in 0..30 {
                for x in 0..800 {
                    out.set(x, y, fb.get(x, y));
                    out.set(x, 30 + y, shot.get(x, TOP + y));
                    out.set(x, 60 + y, if rgb(fb.get(x, y)) == rgb(shot.get(x, TOP + y)) { 0xFFFF_FFFF } else { 0xFFFF_0000 });
                }
            }
            write_png(&Path::new(&dir).join(format!("{}.png", scene.name)), &out);
        }
        let mut rows = Counts::new();
        let quick = layout.quick.clone().unwrap_or_else(|| bevel_core::vista::quick_layout(800, &bevel_core::quick_launch::Shape::all(0)));
        for y in 0..30 {
            for x in 0..800 {
                let task = layout.tasks.iter().position(|r| r.contains(x, y));
                let icon = task.is_some_and(|i| {
                    let r = layout.tasks[i];
                    Rect::new(r.x + bevel_core::vista::TASK_ICON_X, bevel_core::vista::TASK_ICON_Y, 17, 17).contains(x, y)
                    // (the notification icons are live pictures, and the PC's stand in its own order:
                    // their strip is left out)
                }) || (x >= layout.well.x + 2 && x < layout.clock.x && (5..26).contains(&y))
                    || quick.buttons.iter().skip(1).any(|r| Rect::new(r.x + 3, 7, 16, 16).contains(x, y));
                // (the pointer's box, and the drop shadow of the tooltip that had just appeared above
                // it: its bottom rows lie over the bar's top rows)
                let pointer = scene.pointer.is_some_and(|(px, py)| Rect::new(px, py - TOP, 13, 21).contains(x, y) || (y < 5 && (px - 10..px + 130).contains(&x)));
                let label = task.is_some_and(|i| x >= layout.tasks[i].x + bevel_core::vista::TASK_LABEL_X && x < layout.tasks[i].right() - 4 && (8..21).contains(&y));
                let part = if x < bevel_core::vista::START_W {
                    "orb".to_string()
                } else if let Some(i) = task {
                    if label { format!("task {i} (letters)") } else { format!("task {i}") }
                } else if layout.scroll.is_some_and(|s| x >= s.up.x && x < s.up.right()) {
                    "page arrows".into()
                } else if layout.tray_arrow.is_some_and(|r| r.contains(x, y)) {
                    "tray arrow".into()
                } else if in_clock(x) {
                    "clock (letters)".into()
                } else if x < bevel_core::vista::TASKS_X {
                    "quick launch".into()
                } else {
                    "bar".into()
                };
                let e = rows.entry(part).or_default();
                if icon || pointer {
                    e.2 += 1;
                } else if rgb(fb.get(x, y)) == rgb(shot.get(x, TOP + y)) {
                    e.0 += 1;
                } else {
                    e.1 += 1;
                }
            }
        }
        rows
    })
}

fn scenes() -> Vec<Scene> {
    use TaskState::{Active, Normal};
    let three = || vec![task("Untitled - Notepad", Normal), task("Calculator", Normal), task("Untitled - Paint", Active)];
    let five = |front: usize| {
        let names = ["Untitled - Notepad", "Calculator", "Untitled - Paint", "C:\\Windows\\system32\\cmd.exe", "Untitled - Notepad"];
        names.iter().enumerate().map(|(i, n)| task(n, if i == front { Active } else { Normal })).collect::<Vec<_>>()
    };
    let mut out = vec![
        Scene { name: "basic-desktop-empty", bar: vista_bar(vec![], 5, None), pointer: None },
        Scene { name: "basic-orb-hot", bar: Bar { pointer: Some(PointerPart::Start), ..vista_bar(vec![], 5, None) }, pointer: None },
        Scene { name: "basic-orb-menu-open", bar: Bar { start_pressed: true, ..vista_bar(vec![], 5, None) }, pointer: None },
        Scene { name: "basic-bar-3tasks", bar: vista_bar(three(), 5, None), pointer: None },
        Scene { name: "basic-task-hot-pointer", bar: Bar { pointer: Some(PointerPart::Task(0)), ..vista_bar(three(), 5, None) }, pointer: Some((300, 597)) },
        Scene {
            name: "basic-task-front-hot-pointer",
            bar: Bar { pointer: Some(PointerPart::Task(2)), ..vista_bar(three(), 5, None) },
            pointer: Some((600, 597)),
        },
        Scene {
            name: "basic-task-pressed-pointer",
            bar: Bar { pointer: Some(PointerPart::Task(1)), pointer_down: true, ..vista_bar(three(), 5, None) },
            pointer: Some((450, 597)),
        },
        Scene { name: "basic-bar-5tasks-ungrouped", bar: vista_bar(five(2), 4, Some(false)), pointer: None },
    ];
    // The Quick Launch chevron: 13 icons, three shown.
    let many = |hot: bool, pressed: bool| {
        let mut b = vista_bar(vec![task("10 Notepad", Normal), task("Calculator", Normal), task("Untitled - Paint", Normal), task("C:\\Windows\\system32\\cmd.exe", Active)], 4, Some(false));
        let q = b.quick_launch.as_mut().unwrap();
        q.icons = vec![blank_icon(); 13];
        q.icons[0] = Some(bevel_core::vista::show_desktop_picture());
        q.hot_control = hot.then_some(Control::Chevron);
        q.pressed_control = pressed.then_some(Control::Chevron);
        b.task_windows = vec![10, 1, 1, 1];
        b
    };
    out.push(Scene { name: "basic-ql-chevron", bar: many(false, false), pointer: None });
    out.push(Scene { name: "basic-ql-chevron-hot-pointer", bar: many(true, false), pointer: Some((154, 595)) });
    out.push(Scene { name: "basic-ql-chevron-pressed-pointer", bar: many(true, true), pointer: Some((154, 595)) });
    // A full bar without grouping: 13 buttons, 11 on the first page with the arrows (the window in
    // front is the twelfth, the first on the second page).
    let full: Vec<Task> = (0..13).map(|i| task(["Untitled - Notepad", "Calculator", "Untitled - Paint", "C:\\Windows\\system32\\cmd.exe"].get(i).copied().unwrap_or("Untitled - Notepad"), if i == 11 { Active } else { Normal })).collect();
    out.push(Scene { name: "basic-bar-full-ungrouped-page1", bar: vista_bar(full.clone(), 4, Some(false)), pointer: None });
    out.push(Scene { name: "basic-bar-full-ungrouped", bar: Bar { row: 1, ..vista_bar(full, 4, Some(false)) }, pointer: None });
    // The notification area's arrow under the pointer, held, and the area opened (its tasks as in
    // the capture: five buttons, the Notepads grouped, Taskbar Properties in front).
    let props = |front: usize| {
        let mut b = vista_bar(
            ["2 Notepad", "Calculator", "Untitled - Paint", "C:\\Windows\\system32\\cmd.exe", "Taskbar and Start Menu Properties"]
                .iter()
                .enumerate()
                .map(|(i, n)| task(n, if i == front { Active } else { Normal }))
                .collect(),
            4,
            Some(false),
        );
        b.task_windows = vec![2, 1, 1, 1, 1];
        b
    };
    out.push(Scene { name: "basic-tray-arrow-hot-pointer", bar: Bar { pointer: Some(PointerPart::TrayArrow), ..props(9) }, pointer: Some((648, 593)) });
    out.push(Scene { name: "basic-tray-arrow-pressed-pointer", bar: Bar { pointer: Some(PointerPart::TrayArrow), pointer_down: true, ..props(9) }, pointer: Some((648, 593)) });
    out.push(Scene { name: "basic-tray-open", bar: Bar { xp_arrow: Some(true), tray: vec![blank_icon(); 5], ..props(9) }, pointer: None });
    out
}

fn print_counts(name: &str, rows: &Counts, wrong: &mut Vec<String>) {
    println!("{name}: part | equal | differ | masked");
    for (part, (eq, ne, m)) in rows {
        println!("  {part:<28} {eq:>7} {ne:>7} {m:>7}");
        if *ne > 0 && !part.contains("letters") {
            wrong.push(format!("{name} {part}: {ne} differ"));
        }
    }
}

/// Vista's bar against the Reference PC's captures, by part: the bar, the orb, the task buttons
/// and Quick Launch outside the letters and the live pictures; the letters (Windows 7's stored
/// Segoe UI with ClearType standing for Vista's) reported apart.
#[test]
#[ignore = "reads the Vista Reference PC's private captures (BEVEL95_PRIVATE or private/)"]
fn vista_bar_matches_the_reference_pc() {
    let mut wrong = Vec::new();
    for s in scenes() {
        let shot = capture(s.name);
        let mut rows = compare(&shot, &s);
        // The notification area's scenes: its parts only (their task buttons are not set as the
        // capture's, which were five buttons of passing windows).
        if s.name.starts_with("basic-tray") {
            rows.retain(|part, _| !part.starts_with("task"));
        }
        print_counts(s.name, &rows, &mut wrong);
    }
    let _ = ICON;
    println!("{} parts differ:\n{}", wrong.len(), wrong.join("\n"));
}

// ---- the bar's menus, the group's list and the tooltips ----

use bevel_core::paint::{Mark, Menu, MenuEntry, MenuGlyph};

/// Where `fb` (a menu or a tooltip as painted) stands in `shot` near `around` (searched ±`r`), and
/// how many of its pixels differ there (the masked ones left out).
fn best_place(shot: &Framebuffer, fb: &Framebuffer, mask: &dyn Fn(i32, i32) -> bool, around: (i32, i32), r: i32) -> ((i32, i32), usize, usize) {
    let mut best = ((0, 0), usize::MAX, 0);
    let save = |at: (i32, i32), name: &str| {
        if let Some(dir) = std::env::var_os("VISTA_DIFF") {
            let mut out = Framebuffer::new(fb.width * 3, fb.height, 0xFF00_0000);
            for y in 0..fb.height {
                for x in 0..fb.width {
                    let c = shot.get(at.0 + x, at.1 + y);
                    out.set(x, y, fb.get(x, y));
                    out.set(fb.width + x, y, c);
                    out.set(2 * fb.width + x, y, if rgb(c) == rgb(fb.get(x, y)) { 0xFFFF_FFFF } else { 0xFFFF_0000 });
                }
            }
            write_png(&Path::new(&dir).join(format!("{name}.png")), &out);
        }
    };
    for oy in around.1 - r..=around.1 + r {
        for ox in around.0 - r..=around.0 + r {
            let (mut n, mut all) = (0, 0);
            for y in 0..fb.height {
                for x in 0..fb.width {
                    if mask(x, y) || ox + x < 0 || oy + y < 0 || ox + x >= shot.width || oy + y >= shot.height {
                        continue;
                    }
                    all += 1;
                    if rgb(fb.get(x, y)) != rgb(shot.get(ox + x, oy + y)) {
                        n += 1;
                    }
                }
            }
            if n < best.1 {
                best = ((ox, oy), n, all);
            }
        }
    }
    save(best.0, &format!("menu-{}x{}", fb.width, fb.height));
    best
}

/// Where a picture was found, how many of its pixels differ and how many were compared.
type Found = ((i32, i32), usize, usize);

fn entry(label: &str) -> MenuEntry {
    MenuEntry::item(label, None)
}

/// Vista's popup menus (7's painter with Vista's own pictures), its group list and its tooltip
/// against the Reference PC's captures, each found where it stands; the hovered entry is the one
/// that fits best. Reported: the pixels that differ.
#[test]
#[ignore = "reads the Vista Reference PC's private captures (BEVEL95_PRIVATE or private/)"]
fn vista_menus_match_the_reference_pc() {
    let dpi = bevel_core::seven::Dpi::P100;
    let paint_menu = |m: &Menu| {
        let l = bevel_core::seven::popup::layout(m, dpi);
        let mut fb = Framebuffer::new(l.width, l.height, 0xFF00_0000);
        bevel_core::seven::popup::paint(&mut fb, m, &l, dpi);
        fb
    };
    // The task button's window menu (Restore greyed, Maximize bold, Close with Alt+F4).
    let mut window = Menu::new(vec![entry("&Restore"), entry("&Move"), entry("&Size"), entry("Mi&nimize"), entry("Ma&ximize"), MenuEntry::separator(), entry("&Close\tAlt+F4")]);
    for (i, g) in [(0, MenuGlyph::Restore), (3, MenuGlyph::Minimize), (4, MenuGlyph::Maximize), (6, MenuGlyph::Close)] {
        window.entries[i].glyph = Some(g);
    }
    window.entries[0].disabled = true;
    window.entries[4].bold = true;
    window.vista = true;
    // The bar's menu, locked.
    let mut bar = Menu::new(vec![
        MenuEntry::submenu("&Toolbars", None),
        MenuEntry::separator(),
        entry("Ca&scade Windows"),
        entry("Show Windows S&tacked"),
        entry("Show Windows Side &by Side"),
        entry("&Show the Desktop"),
        MenuEntry::separator(),
        entry("Tas&k Manager"),
        MenuEntry::separator(),
        entry("&Lock the Taskbar"),
        entry("P&roperties"),
    ]);
    for e in &mut bar.entries[2..5] {
        e.disabled = true;
    }
    bar.entries[9].mark = Some(Mark::Check);
    bar.vista = true;
    for (name, menu, around) in [("basic-task-menu", window, (235, 455)), ("basic-bar-menu-locked", bar, (400, 360))] {
        let shot = capture(name);
        let mut best: Option<(Option<usize>, Found)> = None;
        for hover in std::iter::once(None).chain((0..menu.entries.len()).map(Some)) {
            let m = Menu { hover, ..menu.clone() };
            let fb = paint_menu(&m);
            let found = best_place(&shot, &fb, &|_, _| false, around, 30);
            if best.as_ref().is_none_or(|b| found.1 < b.1 .1) {
                best = Some((hover, found));
            }
        }
        let (hover, (at, n, all)) = best.unwrap();
        println!("{name}: at {at:?}, entry under the pointer {hover:?}: {n} of {all} differ");
    }
    // The group's list: two Notepads ("Untitled"), their pictures left out.
    let mut list = Menu::new(vec![entry("Untitled"), entry("Untitled")]);
    list.vista = true;
    let l = bevel_core::seven::popup::list_layout(&list, dpi);
    let mut fb = Framebuffer::new(l.width, l.height, 0xFF00_0000);
    bevel_core::seven::popup::list_paint(&mut fb, &list, &l, dpi);
    let icons = |x: i32, y: i32| (12..28).contains(&x) && ((5..21).contains(&y) || (31..47).contains(&y));
    let (at, n, all) = best_place(&capture("basic-group-list"), &fb, &icons, (160, 518), 6);
    println!("basic-group-list: at {at:?}, {}x{}: {n} of {all} differ", l.width, l.height);
    // Quick Launch's "Show desktop" tooltip (the clock's is Vista's larger one with a calendar
    // picture: not built).
    let text = "Show desktop";
    let (w, h) = bevel_core::seven::popup::tooltip_size_vista(text);
    let shot = capture("basic-tooltip-showdesktop");
    let mut fb = Framebuffer::new(w, h, 0xFFFF_FFFF);
    bevel_core::seven::popup::tooltip_paint_vista(&mut fb, text, 0xFFFF_FFFF);
    let corners = |x: i32, y: i32| (x < 2 || x >= w - 2) && (y < 2 || y >= h - 2);
    let (at, n, all) = best_place(&shot, &fb, &corners, (75, 565), 6);
    println!("basic-tooltip-showdesktop: at {at:?}, {w}x{h}: {n} of {all} differ (the corners left out)");
}

/// A probe: which blend of the orb's premultiplied glow over the bar Windows used (the bar's
/// column under it is known: `vista/bar`, the same in every column).
#[test]
#[ignore = "a probe on the Vista Reference PC's captures"]
fn probe_orb_blend() {
    let shot = capture("basic-desktop-empty");
    let orb = theme_image(872);
    let bar = theme_image(737);
    type Blend = fn(u32, u32, u32) -> u32;
    let ways: [(&str, Blend); 6] = [
        ("dst*(255-a)/255 rounded + src", |d, s, a| (s + (d * (255 - a) + 127) / 255).min(255)),
        ("dst*(255-a)/255 floored + src", |d, s, a| (s + d * (255 - a) / 255).min(255)),
        ("dst*(256-a)>>8 + src", |d, s, a| (s + ((d * (256 - a)) >> 8)).min(255)),
        ("(src*255 + dst*(255-a)) rounded", |d, s, a| ((s * 255 + d * (255 - a) + 127) / 255).min(255)),
        ("straight, rounded", |d, s, a| ((s * a + d * (255 - a) + 127) / 255).min(255)),
        ("straight, floored", |d, s, a| ((s * a + d * (255 - a)) / 255).min(255)),
    ];
    for (name, f) in ways {
        let (mut same, mut all) = (0, 0);
        for y in 0..30 {
            for x in 0..54 {
                let p = orb.get(x, y + 8);
                let a = p >> 24;
                if a == 0 || a == 255 {
                    continue;
                }
                let d = bar.get(0, y);
                let c = |sh: u32| f((d >> sh) & 255, (p >> sh) & 255, a);
                let mine = (c(16) << 16) | (c(8) << 8) | c(0);
                all += 1;
                if mine == rgb(shot.get(x, TOP + y)) {
                    same += 1;
                }
            }
        }
        println!("{name}: {same} of {all} see-through pixels equal");
    }
}

/// A probe: the widths of the cut labels the captures show, to find the room Vista gives a label.
#[test]
#[ignore = "a probe"]
fn probe_label_widths() {
    let f = bevel_core::vista::letters();
    for t in ["Untitle...", "Untitled...", "Calcula...", "Calculat...", "C:\\Win...", "C:\\Wind...", "Untitled - P...", "Untitled - Pa...", "10 Notepad", "Untitled - Notepad"] {
        println!("{t}: {}", f.measure(t));
    }
}

#[allow(dead_code)]
fn unused(_: Icon, _: Rect) {}
