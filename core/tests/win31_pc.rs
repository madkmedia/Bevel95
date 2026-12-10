//! Windows 3.1's look compared with the 3.1 Reference PC's captures (decisions.md, "Windows 3.1
//! look"; the captures in `private/reference/refs/vm/win31/`, INDEX.md). Ignored: the captures are
//! private. The emulated VGA showed Windows' logical colours through its own palette (navy 0000A8,
//! gray C0C7C8, dark gray 87888F, ...): `read_capture` translates them back to Windows' 16 logical
//! colours, as the 95 look's 16-colour cases do (`sixteen_cases`), and every case compares those.
//!
//! `dump_region` (ignored, a measuring aid): prints a region of a capture as letters
//! (`W31_CAPTURE=<file> W31_REGION=x,y,w,h`).

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::Framebuffer;

pub fn private_dir() -> PathBuf {
    std::env::var_os("BEVEL95_PRIVATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("private"))
}

pub fn captures() -> PathBuf {
    private_dir().join("reference/refs/vm/win31")
}

/// The emulated screen's colours and Windows' logical colours they stand for (INDEX.md).
const SCREEN_TO_LOGICAL: [(u32, u32); 16] = [
    (0x000000, 0x000000),
    (0xA80057, 0x800000),
    (0x00A857, 0x008000),
    (0xA8A857, 0x808000),
    (0x0000A8, 0x000080),
    (0xA857A8, 0x800080),
    (0x57A8A8, 0x008080),
    (0xC0C7C8, 0xC0C0C0),
    (0x87888F, 0x808080),
    (0xFF0000, 0xFF0000),
    (0x00FF00, 0x00FF00),
    (0xFFFF00, 0xFFFF00),
    (0x0000FF, 0x0000FF),
    (0xFF00FF, 0xFF00FF),
    (0x00FFFF, 0x00FFFF),
    (0xFFFFFF, 0xFFFFFF),
];

/// A capture with its colours translated to Windows' logical 16 (0xFFRRGGBB).
pub fn read_capture(name: &str) -> Framebuffer {
    let path = captures().join(name);
    let file = BufReader::new(File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| {
            let screen = (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
            let logical = SCREEN_TO_LOGICAL.iter().find(|(s, _)| *s == screen).map_or(screen, |(_, l)| *l);
            0xFF00_0000 | logical
        })
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

pub fn write_png(path: &Path, fb: &Framebuffer) {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// A logical colour as one letter (the art's rows' letters).
pub fn letter(p: u32) -> char {
    match p & 0xFF_FFFF {
        0x000000 => 'k',
        0x800000 => 'r',
        0x008000 => 'g',
        0x808000 => 'y',
        0x000080 => 'n',
        0x800080 => 'm',
        0x008080 => 'c',
        0xC0C0C0 => 's',
        0x808080 => 'd',
        0xFF0000 => 'R',
        0x00FF00 => 'G',
        0xFFFF00 => 'Y',
        0x0000FF => 'B',
        0xFF00FF => 'M',
        0x00FFFF => 'C',
        0xFFFFFF => 'w',
        _ => '?',
    }
}

/// Where the comparison pictures go (ours, theirs, and the differing pixels in red over theirs).
fn out_dir() -> PathBuf {
    let d = private_dir().join("probes/win31-pc/compare");
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Compares `ours` (drawn with its top left at `at` of the screen) with the capture inside `ours`'
/// rectangle; writes the three pictures; returns the number of differing pixels.
fn compare(case: &str, capture: &str, ours: &Framebuffer, at: (i32, i32)) -> usize {
    let theirs = read_capture(capture);
    let mut diff = Framebuffer::new(ours.width, ours.height, 0);
    let mut crop = Framebuffer::new(ours.width, ours.height, 0);
    let mut n = 0;
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    for y in 0..ours.height {
        for x in 0..ours.width {
            let t = theirs.get(at.0 + x, at.1 + y);
            let o = ours.get(x, y);
            crop.set(x, y, t);
            let same = (t & 0xFF_FFFF) == (o & 0xFF_FFFF);
            n += usize::from(!same);
            if !same {
                let b = bounds.get_or_insert((x, y, x, y));
                *b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            }
            diff.set(x, y, if same { t } else { 0xFFFF_0000 });
        }
    }
    if let Some((x0, y0, x1, y1)) = bounds {
        println!("  {case}: the differing pixels lie in {x0},{y0} .. {x1},{y1} (screen {},{} .. {},{})", x0 + at.0, y0 + at.1, x1 + at.0, y1 + at.1);
    }
    let d = out_dir();
    write_png(&d.join(format!("{case}-ours.png")), ours);
    write_png(&d.join(format!("{case}-theirs.png")), &crop);
    write_png(&d.join(format!("{case}-diff.png")), &diff);
    n
}

/// The cases (ignored: the captures are private). Each prints its count of differing pixels; the
/// pictures are in `private/probes/win31-pc/compare/`.
#[test]
#[ignore = "compares with the private captures of the 3.1 Reference PC"]
fn win31_matches_the_reference_pc() {
    use bevel_core::kit::Form;
    use bevel_core::win31;
    let regular = bevel_core::text::stored("MS Sans Serif", 11, false).unwrap();
    let bold = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &regular, bold: &bold };
    let theme = bevel_core::theme::theme_in(bevel_core::theme::Era::Win95, bevel_core::theme::Depth::Sixteen);
    let mut report = String::new();
    let mut line = |case: &str, n: usize, total: i32| {
        let l = format!("{case}: {n} of {total} pixels differ\n");
        print!("{l}");
        report.push_str(&l);
    };

    for l in ["OK", "Cancel", "Switch To", "End Task", "Cascade", "Tile", "Arrange Icons"] {
        println!("width {l}: {}", bold.measure(l));
    }
    // The Exit Windows box (capture 12), at 175,185.
    let m = win31::msgbox::MessageBox::exit_windows("This will end your Windows session.");
    let (w, h) = m.size();
    let mut fb = Framebuffer::new(w, h, 0);
    m.paint(&mut fb, theme, &fonts);
    line("exit-windows", compare("exit-windows", "12-dialog-exit-windows.png", &fb, (175, 185)), w * h);

    // The Task List (capture 33), centred.
    let titles = [
        "Clock - 6/15", "Write - (Untitled)", "Notepad - (Untitled)", "File Manager", "Control Panel", "Calculator",
        "Cardfile - (Untitled)", "Calendar - (Untitled)", "Paintbrush - (Untitled)", "Minesweeper", "Solitaire",
        "Character Map", "Clipboard Viewer", "Print Manager", "Program Manager",
    ];
    let t = win31::task_list::TaskList::new(titles.iter().map(|s| s.to_string()).collect());
    let (w, h) = t.size();
    let mut fb = Framebuffer::new(w, h, 0);
    t.paint(&mut fb, theme, &fonts);
    line("task-list", compare("task-list", "33-task-list-ctrl-esc-many-tasks.png", &fb, (175, 138)), w * h);

    // Program Manager's File menu (capture 03): the menu with its shadow at 72,89, New... chosen.
    use win31::menu::Entry;
    let entries = vec![
        Entry::item("&New...", ""),
        Entry::item("&Open", "Enter"),
        Entry::item("&Move...", "F7"),
        Entry::item("&Copy...", "F8"),
        Entry::item("&Delete", "Del"),
        Entry::item("&Properties...", "Alt+Enter"),
        Entry::Separator,
        Entry::item("&Run...", ""),
        Entry::Separator,
        Entry::item("E&xit Windows...", ""),
    ];
    let (w, h) = win31::menu::size(win31::system(), &entries);
    let theirs = read_capture("03-progman-menu-file.png");
    let mut fb = Framebuffer::new(w + 1, h + 1, 0);
    // What is under the shadow's corner pixels: the capture's own.
    fb.blit_part(&theirs, bevel_core::fb::Rect::new(72, 89, w + 1, h + 1), 0, 0);
    win31::menu::paint(&mut fb, 0, 0, &win31::DEFAULT, win31::system(), &entries, Some(0));
    line("menu-file", compare("menu-file", "03-progman-menu-file.png", &fb, (72, 89)), (w + 1) * (h + 1));

    // Minimized windows on the desktop (capture 35): the bottom row but the live Clock, Calculator
    // the active icon; the cells 75..600 x 404..480.
    let row = [
        ("program/write", "Write - (Untitled)"),
        ("program/notepad", "Notepad - (Untitled)"),
        ("program/winfile", "File Manager"),
        ("program/control", "Control Panel"),
        ("program/calc", "Calculator"),
        ("program/cardfile", "Cardfile - (Untitled)"),
        ("program/calendar", "Calendar - (Untitled)"),
    ];
    let mut fb = Framebuffer::new(525, 76, win31::DEFAULT.desktop);
    for (k, (pic, label)) in row.iter().enumerate() {
        let (x, y) = win31::desktop::picture_at(k + 1, 640, 480);
        let icon = win31::program_picture(pic).unwrap();
        win31::desktop::paint_icon(&mut fb, x - 75, y - 404, &icon, label, *label == "Calculator", &win31::DEFAULT, win31::small());
    }
    line("desktop-icons", compare("desktop-icons", "35-minimized-icon-calculator-selected.png", &fb, (75, 404)), 525 * 76);
    std::fs::write(out_dir().join("report.txt"), report).unwrap();
}

/// The 3.1 Reference PC's groups as its Setup made them (captures 02, 14, 19).
fn reference_groups() -> Vec<(String, Vec<bevel_core::progman::Item>)> {
    use bevel_core::progman::Item;
    let item = |name: &str, pic: &str| Item::new(name, name, bevel_core::win31::program_picture(&format!("program/{pic}")));
    vec![
        (
            "Main".into(),
            vec![
                item("File Manager", "winfile"),
                item("Control Panel", "control"),
                item("Print Manager", "printman"),
                item("Clipboard Viewer", "clipbrd"),
                item("MS-DOS Prompt", "msdos"),
                item("Windows Setup", "setup"),
                item("PIF Editor", "pifedit"),
                item("Read Me", "write"),
            ],
        ),
        (
            "Accessories".into(),
            vec![
                item("Write", "write"),
                item("Paintbrush", "pbrush"),
                item("Terminal", "terminal"),
                item("Notepad", "notepad"),
                item("Recorder", "recorder"),
                item("Cardfile", "cardfile"),
                item("Calendar", "calendar"),
                item("Calculator", "calc"),
                item("Clock", "clock"),
                item("Object Packager", "packager"),
                item("Character Map", "charmap"),
                item("Media Player", "mplayer"),
                item("Sound Recorder", "soundrec"),
            ],
        ),
        ("Games".into(), vec![item("Solitaire", "sol"), item("Minesweeper", "winmine")]),
        ("StartUp".into(), Vec::new()),
    ]
}

/// Program Manager's window painted as the core paints it.
fn progman_picture(w: &bevel_core::progman::window::ProgmanWindow) -> Framebuffer {
    use bevel_core::kit::Form;
    let regular = bevel_core::text::stored("MS Sans Serif", 11, false).unwrap();
    let bold = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &regular, bold: &bold };
    let theme = bevel_core::theme::theme_in(bevel_core::theme::Era::Win95, bevel_core::theme::Depth::Sixteen);
    let (ww, wh) = w.size();
    let mut fb = Framebuffer::new(ww, wh, 0);
    w.paint(&mut fb, theme, &fonts);
    fb
}

/// Program Manager, its groups, menus and dialogs against the captures (ignored: private).
#[test]
#[ignore = "compares with the private captures of the 3.1 Reference PC"]
fn win31_progman_matches_the_reference_pc() {
    use bevel_core::fb::Rect;
    use bevel_core::kit::Form;
    use bevel_core::progman::{self, window::ProgmanWindow};
    use bevel_core::win31;
    let mut report = String::new();
    let mut line = |case: &str, n: usize, total: i32| {
        let l = format!("{case}: {n} of {total} pixels differ\n");
        print!("{l}");
        report.push_str(&l);
    };
    let first = || {
        let mut w = ProgmanWindow::new(progman::first_desk(reference_groups()), (progman::FIRST_PLACE.w, progman::FIRST_PLACE.h));
        w.loaded = true;
        w
    };
    let at = (progman::FIRST_PLACE.x, progman::FIRST_PLACE.y);
    for c in ['C', 'M', 'B', 'H'] {
        let f = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
        println!("measure bold {c}: advance {} overhang {}", f.glyph(c).advance, f.overhang);
    }

    // Capture 02: the first start.
    let w = first();
    let fb = progman_picture(&w);
    line("progman-first-start", compare("progman-first-start", "02-progman-first-start.png", &fb, at), fb.width * fb.height);

    // Captures 03 to 06: each menu open over the first start, its first entry chosen.
    // "-as-3.1": the entries Bevel95 grays (version 1 is read-only, no Help book) drawn as the PC had
    // them, to prove the menu's geometry; the plain case is Bevel95's menu as it is.
    let cases = [(0, "03-progman-menu-file.png", false), (0, "03-progman-menu-file.png", true), (1, "04-progman-menu-options.png", false), (2, "05-progman-menu-window.png", false), (3, "06-progman-menu-help.png", false), (3, "06-progman-menu-help.png", true)];
    for (title, capture, as_31) in cases {
        let mut w = first();
        w.show_menu(Some(title));
        let mut fb = progman_picture(&w);
        let tr = w.title_rect(title).unwrap();
        let mut entries: Vec<win31::menu::Entry> = progman::menus::entries(&w.desk, title).into_iter().map(|(e, _)| e).collect();
        if as_31 {
            for e in &mut entries {
                if let win31::menu::Entry::Item { grayed, .. } = e {
                    *grayed = false;
                }
            }
        }
        let (mw, mh) = win31::menu::size(win31::system(), &entries);
        // Beyond the window (the Help menu reaches no further; the screen's silver under the shadow).
        let mut menu = Framebuffer::new(mw + 1, mh + 1, win31::DEFAULT.desktop);
        menu.blit_part(&fb, Rect::new(tr.x, tr.bottom(), mw + 1, mh + 1), 0, 0);
        win31::menu::paint(&mut menu, 0, 0, &win31::DEFAULT, win31::system(), &entries, Some(0));
        fb.blit(&menu, tr.x, tr.bottom());
        let case = format!("progman-menu-{title}{}", if as_31 { "-as-3.1" } else { "" });
        line(&case, compare(&case, capture, &fb, at), fb.width * fb.height);
    }

    // Capture 14: Games opened over Main (restored from its icon by a double-click).
    // (Accessories was opened first, capture 13; StartUp's icon kept its place there: Bevel95 lines
    // the icons up.)
    let mut w = first();
    let acc = w.desk.by_name("Accessories").unwrap();
    w.desk.restore(acc);
    let games = w.desk.by_name("Games").unwrap();
    w.desk.restore(games);
    let fb = progman_picture(&w);
    line("progman-games-open", compare("progman-games-open", "14-group-games-open.png", &fb, at), fb.width * fb.height);

    // Capture 16: the four groups tiled.
    let mut w = first();
    for name in ["Accessories", "Games", "StartUp"] {
        let g = w.desk.by_name(name).unwrap();
        w.desk.restore(g);
    }
    let s = w.desk.by_name("StartUp").unwrap();
    w.desk.z = vec![s, w.desk.by_name("Games").unwrap(), w.desk.by_name("Accessories").unwrap(), w.desk.by_name("Main").unwrap()];
    w.command(progman::menus::Command::Tile);
    let fb = progman_picture(&w);
    line("progman-tiled", compare("progman-tiled", "16-groups-tiled.png", &fb, at), fb.width * fb.height);

    // Capture 17: cascaded.
    w.command(progman::menus::Command::Cascade);
    let fb = progman_picture(&w);
    line("progman-cascaded", compare("progman-cascaded", "17-groups-cascaded.png", &fb, at), fb.width * fb.height);

    // Capture 19: Program Manager maximized, Accessories maximized inside.
    let mut w = first();
    let acc = w.desk.by_name("Accessories").unwrap();
    w.desk.maximize(acc);
    w.set_size((648, 488), true);
    let full = progman_picture(&w);
    // The frame is off the screen: the screen's 640 x 480 of it.
    let mut fb = Framebuffer::new(640, 480, 0);
    fb.blit_part(&full, Rect::new(4, 4, 640, 480), 0, 0);
    line("progman-maximized", compare("progman-maximized", "19-progman-maximized-accessories-maximized.png", &fb, (0, 0)), fb.width * fb.height);

    // Capture 11: the Run dialog.
    let r = win31::run::RunDialog::new();
    let (rw, rh) = r.size();
    let mut fb = Framebuffer::new(rw, rh, 0);
    let regular = bevel_core::text::stored("MS Sans Serif", 11, false).unwrap();
    let bold = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &regular, bold: &bold };
    let theme = bevel_core::theme::theme_in(bevel_core::theme::Era::Win95, bevel_core::theme::Depth::Sixteen);
    r.paint(&mut fb, theme, &fonts);
    line("run", compare("run", "11-dialog-run.png", &fb, win31::run::REFERENCE_PLACE), rw * rh);
    // Capture 30b: "clock" typed, Run Minimized ticked and with the keyboard.
    let mut r = win31::run::RunDialog::new();
    r.set_text("clock");
    r.minimized = true;
    r.set_focus(win31::run::Part::RunMinimized);
    let mut fb = Framebuffer::new(rw, rh, 0);
    r.paint(&mut fb, theme, &fonts);
    line("run-clock-minimized", compare("run-clock-minimized", "30b-dialog-run-with-run-minimized-ticked.png", &fb, win31::run::REFERENCE_PLACE), rw * rh);

    // Minimized windows: one (capture 30a), three (29) and the bottom row of fourteen (31). The
    // Clock's icon on the PC is its live clock face; Bevel95 draws CLOCK.EXE's picture.
    let row_of = |names: &[(&str, &str)], selected: Option<usize>| {
        let mut fb = Framebuffer::new(640, 76, win31::DEFAULT.desktop);
        for (k, (pic, label)) in names.iter().enumerate() {
            let (x, y) = win31::desktop::picture_at(k, 640, 480);
            let icon = win31::program_picture(pic).unwrap();
            win31::desktop::paint_icon(&mut fb, x, y - 404, &icon, label, selected == Some(k), &win31::DEFAULT, win31::small());
        }
        fb
    };
    let all = [
        ("program/clock", "Clock - 6/15"),
        ("program/write", "Write - (Untitled)"),
        ("program/notepad", "Notepad - (Untitled)"),
        ("program/winfile", "File Manager"),
        ("program/control", "Control Panel"),
        ("program/calc", "Calculator"),
        ("program/cardfile", "Cardfile - (Untitled)"),
        ("program/calendar", "Calendar - (Untitled)"),
    ];
    for (case, capture, n) in [("icons-one", "30a-one-program-minimized-clock-progman-active.png", 1), ("icons-three", "29-three-programs-minimized.png", 3), ("icons-fourteen-bottom-row", "31-fourteen-programs-minimized-two-rows-behind-progman.png", 8)] {
        let fb = row_of(&all[..n], None);
        line(case, compare(case, capture, &fb, (0, 404)), fb.width * fb.height);
    }

    // The system menu of a minimized Calculator over the desktop (capture 34), found in the capture by
    // its top black line; its first entry chosen.
    let entries = win31::menu::system_menu(false, true, false, false);
    let (mw, mh) = win31::menu::size(win31::system(), &entries);
    let theirs = read_capture("34-minimized-icon-calculator-clicked-system-menu.png");
    let found = (150..440).find_map(|y| (200..600 - mw).find(|&x| (x..x + mw).all(|i| theirs.get(i, y) & 0xFF_FFFF == 0) && theirs.get(x - 1, y) & 0xFF_FFFF != 0).map(|x| (x, y)));
    if let Some((mx, my)) = found {
        let mut fb = Framebuffer::new(mw + 1, mh + 1, win31::DEFAULT.desktop);
        win31::menu::paint(&mut fb, 0, 0, &win31::DEFAULT, win31::system(), &entries, Some(0));
        println!("  system-menu-over-desktop: the PC's menu at {mx},{my}");
        line("system-menu-over-desktop", compare("system-menu-over-desktop", "34-minimized-icon-calculator-clicked-system-menu.png", &fb, (mx, my)), (mw + 1) * (mh + 1));
    } else {
        println!("system-menu-over-desktop: the menu was not found in the capture");
    }

    std::fs::write(out_dir().join("report-progman.txt"), report).unwrap();
}

/// Preview pictures for the main session (`private/probes/win31-pc/preview/`, size 1, 640x480): the
/// desktop with three minimized programs, the Task List over it, Program Manager's File menu, the
/// Exit Windows box. Drawn by the real painters, nothing shown on the screen.
#[test]
#[ignore = "writes private preview pictures"]
fn write_win31_previews() {
    use bevel_core::kit::Form;
    use bevel_core::win31;
    let dir = private_dir().join("probes/win31-pc/preview");
    std::fs::create_dir_all(&dir).unwrap();
    let regular = bevel_core::text::stored("MS Sans Serif", 11, false).unwrap();
    let bold = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &regular, bold: &bold };
    let theme = bevel_core::theme::theme_in(bevel_core::theme::Era::Win95, bevel_core::theme::Depth::Sixteen);
    let desktop = || {
        let mut fb = Framebuffer::new(640, 480, win31::DEFAULT.desktop);
        for (i, (pic, label)) in [("program/write", "Write - (Untitled)"), ("program/notepad", "Notepad - (Untitled)"), ("program/calc", "Calculator")].iter().enumerate() {
            let (x, y) = win31::desktop::picture_at(i, 640, 480);
            win31::desktop::paint_icon(&mut fb, x, y, &win31::program_picture(pic).unwrap(), label, i == 2, &win31::DEFAULT, win31::small());
        }
        fb
    };
    write_png(&dir.join("desktop-three-minimized.png"), &desktop());
    let mut fb = desktop();
    let t = win31::task_list::TaskList::new(["Calculator", "Write - (Untitled)", "Notepad - (Untitled)"].iter().map(|s| s.to_string()).collect());
    let mut w = Framebuffer::new(t.size().0, t.size().1, 0);
    t.paint(&mut w, theme, &fonts);
    fb.blit(&w, 175, 138);
    write_png(&dir.join("task-list.png"), &fb);
    use win31::menu::Entry;
    let entries = vec![
        Entry::item("&New...", ""),
        Entry::item("&Open", "Enter"),
        Entry::item("&Move...", "F7"),
        Entry::item("&Copy...", "F8"),
        Entry::item("&Delete", "Del"),
        Entry::item("&Properties...", "Alt+Enter"),
        Entry::Separator,
        Entry::item("&Run...", ""),
        Entry::Separator,
        Entry::item("E&xit Windows...", ""),
    ];
    let mut fb = Framebuffer::new(260, 200, win31::DEFAULT.desktop);
    win31::menu::paint(&mut fb, 10, 10, &win31::DEFAULT, win31::system(), &entries, Some(0));
    write_png(&dir.join("progman-file-menu.png"), &fb);
    let m = win31::msgbox::MessageBox::exit_windows("This will end your Windows session.");
    let mut w = Framebuffer::new(m.size().0, m.size().1, 0);
    m.paint(&mut w, theme, &fonts);
    write_png(&dir.join("exit-windows.png"), &w);
}

/// Preview pictures of Program Manager, Run, Quick Search in 3.1's dress and the About box
/// (`private/probes/win31-pc/preview/`, size 1, 640x480 or the window's size): drawn by the real
/// painters from the 3.1 PC's groups, nothing shown on the screen.
#[test]
#[ignore = "writes private preview pictures"]
fn write_progman_previews() {
    use bevel_core::fb::Rect;
    use bevel_core::kit::Form;
    use bevel_core::progman::{self, menus::Command, window::ProgmanWindow};
    use bevel_core::win31;
    let dir = private_dir().join("probes/win31-pc/preview");
    std::fs::create_dir_all(&dir).unwrap();
    let regular = bevel_core::text::stored("MS Sans Serif", 11, false).unwrap();
    let bold = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &regular, bold: &bold };
    let theme = bevel_core::theme::theme_in(bevel_core::theme::Era::Win95, bevel_core::theme::Depth::Sixteen);
    let place = progman::FIRST_PLACE;
    let window = |setup: &dyn Fn(&mut ProgmanWindow)| {
        let mut w = ProgmanWindow::new(progman::first_desk(reference_groups()), (place.w, place.h));
        w.loaded = true;
        setup(&mut w);
        progman_picture(&w)
    };
    // The desktop: three minimized programs along the bottom, Program Manager over it.
    let desktop = |pm: &Framebuffer| {
        let mut fb = Framebuffer::new(640, 480, win31::DEFAULT.desktop);
        for (i, (pic, label)) in [("program/clock", "Clock - 6/15"), ("program/write", "Write - (Untitled)"), ("program/notepad", "Notepad - (Untitled)")].iter().enumerate() {
            let (x, y) = win31::desktop::picture_at(i, 640, 480);
            win31::desktop::paint_icon(&mut fb, x, y, &win31::program_picture(pic).unwrap(), label, false, &win31::DEFAULT, win31::small());
        }
        fb.blit(pm, place.x, place.y);
        fb
    };
    let first = window(&|_| {});
    write_png(&dir.join("progman-desktop.png"), &desktop(&first));
    // Two groups open, tiled.
    let tiled = window(&|w| {
        let acc = w.desk.by_name("Accessories").unwrap();
        w.desk.restore(acc);
        w.command(Command::Tile);
    });
    write_png(&dir.join("progman-two-groups-tiled.png"), &desktop(&tiled));
    // A group maximized inside.
    let maximized = window(&|w| {
        let acc = w.desk.by_name("Accessories").unwrap();
        w.desk.maximize(acc);
    });
    write_png(&dir.join("progman-group-maximized.png"), &desktop(&maximized));
    // Run over Program Manager, "notepad" typed.
    let mut fb = desktop(&first);
    let mut r = win31::run::RunDialog::new();
    r.set_text("notepad");
    let mut run = Framebuffer::new(r.size().0, r.size().1, 0);
    r.paint(&mut run, theme, &fonts);
    fb.blit(&run, place.x + win31::run::FROM_OWNER.0, place.y + win31::run::FROM_OWNER.1);
    write_png(&dir.join("progman-run.png"), &fb);
    // Quick Search in 3.1's dress, "calc" typed, in the middle of the screen.
    let programs: Vec<bevel_core::find::Program> = ["Calculator", "Calendar", "Character Map", "Paintbrush", "Notepad"]
        .iter()
        .map(|n| bevel_core::find::Program { name: n.to_string(), folder: "Programs\\Accessories".into(), target: format!("{n}.lnk"), own: false, command: None, words: &[], kind: bevel_core::find::Target::Program })
        .collect();
    let mut q = bevel_core::find::FindWindow::new(bevel_core::theme::Era::Win95, programs, true);
    q.set_win31(true);
    for ch in "ca".chars() {
        q.typed(ch);
    }
    q.layout(&fonts);
    let (qw, qh) = q.size();
    let mut quick = Framebuffer::new(qw, qh, 0);
    q.paint(&mut quick, theme, &fonts);
    let mut fb = desktop(&first);
    fb.blit(&quick, (640 - qw) / 2, (480 - qh) / 2);
    write_png(&dir.join("quick-search-31.png"), &fb);
    // About Program Manager (PROVISIONAL).
    let about = win31::msgbox::MessageBox::new("About Program Manager", &progman::source::about_text("0.1.14", Some(50432)), win31::msgbox::Icon::Information, &["OK"], Some(0));
    let (aw, ah) = about.size();
    let mut a = Framebuffer::new(aw, ah, 0);
    about.paint(&mut a, theme, &fonts);
    let mut fb = desktop(&first);
    fb.blit(&a, (640 - aw) / 2, (480 - ah) / 2);
    write_png(&dir.join("progman-about.png"), &fb);
    let _ = Rect::new(0, 0, 0, 0);
}

/// A preview of the Notification Area group (2026-12-10; `progman::notify`) open in front, with
/// made-up icons (16 x 16 drawings brought to 32 x 32 in 3.1's 16 colours as the real ones are), into
/// `private/probes/win31-pc/preview/notification-area-group.png`. Nothing of anyone's is in it.
#[test]
#[ignore = "writes a private preview picture"]
fn write_notification_area_preview() {
    use bevel_core::fb::{Icon, Rect};
    use bevel_core::progman::{self, notify, window::ProgmanWindow};
    let dir = private_dir().join("probes/win31-pc/preview");
    std::fs::create_dir_all(&dir).unwrap();
    // A made-up 16 x 16 picture: a filled circle of `color` with a darker ring.
    let disc = |color: u32| {
        let mut pixels = vec![0u32; 256];
        for y in 0..16 {
            for x in 0..16 {
                let d = (x * 2 - 15) * (x * 2 - 15) + (y * 2 - 15) * (y * 2 - 15);
                if d <= 196 {
                    pixels[(y * 16 + x) as usize] = if d >= 144 { 0xFF20_2020 } else { color };
                }
            }
        }
        Icon { width: 16, height: 16, pixels }
    };
    let sources: Vec<notify::Source> = [("Backup Helper - up to date", 0xFF20_A040), ("Chat\nNo new messages", 0xFF3060E0), ("", 0xFFE0A020), ("Printer Monitor", 0xFFD03030)]
        .iter()
        .enumerate()
        .map(|(i, (tip, color))| notify::Source {
            hwnd: 0x100 + i as u64,
            uid: 1,
            hidden: false,
            volume: false,
            tip: tip.to_string(),
            program: "C:\\Programs\\Cloud Drive\\clouddrive.exe".into(),
            picture: Some(disc(*color)),
        })
        .collect();
    let entries = notify::listed(&sources);
    let place = progman::FIRST_PLACE;
    let desk = notify::with_group(&progman::first_desk(reference_groups()), Some(&entries), None);
    let mut w = ProgmanWindow::new(desk, (place.w, place.h));
    w.loaded = true;
    let g = w.desk.by_name(notify::GROUP).unwrap();
    w.desk.restore(g);
    w.desk.all[g].rect = Rect::new(40, 36, 380, 130);
    w.desk.all[g].arrange();
    let pm = progman_picture(&w);
    let mut fb = Framebuffer::new(640, 480, bevel_core::win31::DEFAULT.desktop);
    fb.blit(&pm, place.x, place.y);
    write_png(&dir.join("notification-area-group.png"), &fb);
}

/// Made-up 256 x 256 test pictures of five well-known kinds (nothing of anyone's): a white glyph on
/// see-through, a dark glyph, a round logo of several colours, a photo-like picture, a flat square in
/// today's accent blue. Soft (anti-aliased) edges, as today's icons have.
fn made_up_pictures() -> Vec<(&'static str, bevel_core::fb::Icon)> {
    use bevel_core::fb::Icon;
    let n = 256;
    let make = |f: &dyn Fn(f32, f32) -> (u32, f32)| {
        let mut pixels = Vec::with_capacity((n * n) as usize);
        for y in 0..n {
            for x in 0..n {
                // 4 x 4 samples a pixel: the soft edge.
                let (mut a, mut c) = (0.0f32, [0.0f32; 3]);
                for sy in 0..4 {
                    for sx in 0..4 {
                        let (u, v) = ((x as f32 + (sx as f32 + 0.5) / 4.0) / n as f32, (y as f32 + (sy as f32 + 0.5) / 4.0) / n as f32);
                        let (rgb, alpha) = f(u, v);
                        a += alpha / 16.0;
                        for (k, s) in [16, 8, 0].iter().enumerate() {
                            c[k] += ((rgb >> s) & 0xFF) as f32 * alpha / 16.0;
                        }
                    }
                }
                let ch = |k: usize| if a > 0.0 { (c[k] / a).round().clamp(0.0, 255.0) as u32 } else { 0 };
                pixels.push((((a * 255.0).round() as u32) << 24) | (ch(0) << 16) | (ch(1) << 8) | ch(2));
            }
        }
        Icon { width: n, height: n, pixels }
    };
    let disc = |u: f32, v: f32, r: f32| ((u - 0.5) * (u - 0.5) + (v - 0.5) * (v - 0.5)).sqrt() < r;
    // A glyph: a ring and a bar (a "power" sign), white or dark.
    let glyph = |u: f32, v: f32| {
        let d = ((u - 0.5) * (u - 0.5) + (v - 0.55) * (v - 0.55)).sqrt();
        let ring = (0.26..0.36).contains(&d) && !(v < 0.45 && (u - 0.5).abs() < 0.12);
        let bar = (u - 0.5).abs() < 0.05 && (0.12..0.55).contains(&v);
        ring || bar
    };
    vec![
        ("white glyph", make(&|u, v| (0xFFFFFF, if glyph(u, v) { 1.0 } else { 0.0 }))),
        ("dark glyph", make(&|u, v| (0x202428, if glyph(u, v) { 1.0 } else { 0.0 }))),
        (
            "round logo",
            make(&|u, v| {
                if !disc(u, v, 0.46) {
                    return (0, 0.0);
                }
                if disc(u, v, 0.17) {
                    return (0x4285F4, 1.0);
                }
                if disc(u, v, 0.21) {
                    return (0xFFFFFF, 1.0);
                }
                let angle = (v - 0.5).atan2(u - 0.5);
                (if angle < -1.0 { 0xDB4437 } else if angle < 1.1 { 0xF4B400 } else { 0x0F9D58 }, 1.0)
            }),
        ),
        (
            "photo",
            make(&|u, v| {
                let sky = v < 0.55;
                let r = if sky { 90.0 + 120.0 * v } else { 60.0 + 80.0 * u };
                let g = if sky { 150.0 + 90.0 * v } else { 120.0 + 60.0 * (1.0 - v) };
                let b = if sky { 230.0 - 40.0 * v } else { 50.0 + 30.0 * u };
                let sun = disc(u + 0.2, v + 0.2, 0.1);
                let rgb = if sun { 0xFFF2A0 } else { ((r as u32) << 16) | ((g as u32) << 8) | b as u32 };
                (rgb, if (0.06..0.94).contains(&u) && (0.06..0.94).contains(&v) { 1.0 } else { 0.0 })
            }),
        ),
        ("flat square", make(&|u, v| (0x0078D4, if (0.1..0.9).contains(&u) && (0.1..0.9).contains(&v) { 1.0 } else { 0.0 }))),
    ]
}

/// Before and after of the 3.1 look's reduction of today's pictures (2026-12-10), for five made-up
/// kinds (`made_up_pictures`), into `private/probes/win31-pc/icons/reduction-before-after.png`: each
/// column one kind; the rows: the picture at 32 x 32 in true colour over the silver desktop, the
/// old reduction (each pixel's nearest of the 16, half see-through cut away), the new one
/// (`win31::reduce`). Drawn 4 times larger, pixel for pixel.
#[test]
#[ignore = "writes a private preview picture"]
fn write_reduction_before_after() {
    use bevel_core::win31;
    let dir = private_dir().join("probes/win31-pc/icons");
    std::fs::create_dir_all(&dir).unwrap();
    let kinds = made_up_pictures();
    let (cell, zoom) = (40, 4);
    let mut fb = Framebuffer::new(cell * kinds.len() as i32, cell * 3 + 18, win31::DEFAULT.desktop);
    for (k, (name, big)) in kinds.iter().enumerate() {
        let small = big.downscaled(32);
        let rows = [small.clone(), win31::desktop::nearest_sixteen(&small), win31::reduce::reduce(big, 32)];
        for (r, icon) in rows.iter().enumerate() {
            fb.draw_icon(icon, k as i32 * cell + 4, r as i32 * cell + 4);
        }
        let _ = name;
    }
    let mut big = Framebuffer::new(fb.width * zoom, fb.height * zoom, 0);
    for y in 0..big.height {
        for x in 0..big.width {
            big.set(x, y, fb.get(x / zoom, y / zoom));
        }
    }
    // The kinds' names under the columns, at 1x size in the enlarged picture.
    for (k, (name, _)) in kinds.iter().enumerate() {
        win31::small().draw(&mut big, k as i32 * cell * zoom + 8, cell * 3 * zoom + 8, name, 0xFF00_0000);
    }
    write_png(&dir.join("reduction-before-after.png"), &big);
}

/// A made-up window title of every kind for the previews (nothing of anyone's).
fn made_up_titles() -> Vec<String> {
    let base = [
        "quarterly_report_final_version_2.txt - Notepad",
        "Untitled - Notepad",
        "C:\\Projects\\SomeVeryLongFolderName\\Subfolder - File Explorer",
        "Calculator",
        "AVeryLongWindowTitleWithoutAnySpacesAtAllThatGoesOnAndOn",
        "Program Manager - [Aaaa Bbbb Cccc Dddd Eeee Ffff ]",
        "meeting-notes-2026-12-10-draft.md - Notepad",
        "Command Prompt",
        "x",
        "Photos and pictures from the holiday trip to the mountains",
        "image_0001_edited_final_really_final.png - Paint",
    ];
    (0..30).map(|i| base[i % base.len()].to_string()).collect()
}

/// The previews of many minimized windows with long titles (2026-12-10): at size 1 on a 1920 x
/// 1080 screen and at size 2 (its 960 x 540 pixels drawn twice as large), and a selected icon with a
/// long label, into `private/probes/win31-pc/preview/`. Made-up titles and pictures only.
#[test]
#[ignore = "writes private preview pictures"]
fn write_minimized_previews() {
    use bevel_core::fb::{Icon, Rect};
    use bevel_core::win31;
    let dir = private_dir().join("probes/win31-pc/preview");
    std::fs::create_dir_all(&dir).unwrap();
    let pictures: Vec<Icon> = {
        let mut p: Vec<Icon> = ["program/notepad", "program/winfile", "program/calc", "program/msdos", "program/pbrush"].iter().map(|n| win31::program_picture(n).unwrap()).collect();
        p.extend(made_up_pictures().into_iter().map(|(_, i)| win31::reduce::reduce(&i, 32)));
        p
    };
    let titles = made_up_titles();
    let screen = |w: i32, h: i32, count: usize, selected: Option<usize>| {
        let mut fb = Framebuffer::new(w, h, win31::DEFAULT.desktop);
        let icons: Vec<(&Icon, &str)> = (0..count).map(|i| (&pictures[i % pictures.len()], titles[i % titles.len()].as_str())).collect();
        win31::desktop::paint_screen(&mut fb, Rect::new(0, 0, w, h), &icons, selected, &win31::DEFAULT, win31::small());
        fb
    };
    let twice = |fb: &Framebuffer| {
        let mut big = Framebuffer::new(fb.width * 2, fb.height * 2, 0);
        for y in 0..big.height {
            for x in 0..big.width {
                big.set(x, y, fb.get(x / 2, y / 2));
            }
        }
        big
    };
    // The bottom 300 rows of each (the icons lie there).
    let bottom = |fb: &Framebuffer, rows: i32| {
        let mut part = Framebuffer::new(fb.width, rows, 0);
        part.blit(fb, 0, rows - fb.height);
        part
    };
    write_png(&dir.join("minimized-many-size1.png"), &bottom(&screen(1920, 1080, 30, None), 300));
    write_png(&dir.join("minimized-many-size2.png"), &bottom(&twice(&screen(960, 540, 30, Some(17))), 600));
    write_png(&dir.join("minimized-selected-long.png"), &screen(640, 480, 15, Some(13)));
}

#[test]
#[ignore = "a measuring aid over the private captures"]
fn dump_region() {
    let name = std::env::var("W31_CAPTURE").unwrap();
    let r: Vec<i32> = std::env::var("W31_REGION").unwrap().split(',').map(|s| s.trim().parse().unwrap()).collect();
    // `compare/<case>-ours.png` and the like: a comparison's own pictures.
    let fb = match name.strip_prefix("compare/") {
        Some(file) => {
            let path = out_dir().join(file);
            let file = BufReader::new(File::open(&path).unwrap());
            let mut decoder = png::Decoder::new(file);
            decoder.set_transformations(png::Transformations::EXPAND);
            let mut reader = decoder.read_info().unwrap();
            let mut buf = vec![0; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut buf).unwrap();
            let pixels = buf[..info.line_size * info.height as usize]
                .chunks(3)
                .map(|c| 0xFF00_0000 | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]))
                .collect();
            Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
        }
        None => read_capture(&name),
    };
    let mut out = String::new();
    // W31_RLE=1: each row as runs (letter, first x, length), for measuring.
    let rle = std::env::var("W31_RLE").is_ok();
    for y in r[1]..r[1] + r[3] {
        out.push_str(&format!("{y:4} "));
        if rle {
            let mut x = r[0];
            while x < r[0] + r[2] {
                let l = letter(fb.get(x, y));
                let start = x;
                while x < r[0] + r[2] && letter(fb.get(x, y)) == l {
                    x += 1;
                }
                out.push_str(&format!("{l}{start}+{} ", x - start));
            }
            out.push('\n');
            continue;
        }
        for x in r[0]..r[0] + r[2] {
            out.push(letter(fb.get(x, y)));
        }
        out.push('\n');
    }
    std::fs::write(private_dir().join("scratch/w31-dump.txt"), out).unwrap();
}
