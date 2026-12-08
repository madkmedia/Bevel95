//! Windows XP's folder window (XP folder windows: `bevel_core::folder::xp_bar`, the 2000 folder
//! window under XP's bar style, framed by `luna`): its golden pictures (`tests/golden/winxp-folder-*.png`,
//! written only by the ignored `write_xp_folder_goldens`), and the comparison with the owner's XP
//! Reference PC (ignored: it needs the private captures `private/probes/xp-folders/whole/*.png`):
//!
//!     cargo test -p bevel-core --test xp_folder -- --ignored --nocapture xp_folder_matches

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::folder::{FolderWindow, Part, Scroll};
use bevel_core::folder::explorer::Tool;
use bevel_core::desktop_icons::{Item, Picture, ViewMode};
use bevel_core::file_kinds::Kind;
use bevel_core::folder::art::DriveKind;
use bevel_core::folder::menus::Nav;
use bevel_core::folder::web::{Kind as WebKind, WebFonts};
use bevel_core::folder::xp_tasks::{Hit, Parent, Section, Task};
use bevel_core::folder::tabs::{CloseAt, Place, Row, Tab};
use bevel_core::kit::Form;
use bevel_core::luna;
use bevel_core::text::Fonts;
use bevel_core::theme::{Era, WINXP};

fn read_png(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| 0xFF00_0000 | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]))
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn write_png(path: &Path, fb: &Framebuffer) {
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

fn fonts() -> (bevel_core::text::Font, bevel_core::text::Font) {
    (bevel_core::text::stored("Tahoma", 11, false).unwrap(), bevel_core::text::stored("Tahoma", 11, true).unwrap())
}

fn my_computer() -> Icon {
    bevel_core::xp4::menu_icon(4, 16)
}

/// XP's My Computer window `w` x `h` (XP's window: the classic picture is `TALLER` rows shorter),
/// empty, Back and Forward grayed, after `change`; framed by XP's frame.
fn window(w: i32, h: i32, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let icon = my_computer();
    let mut form = FolderWindow::new(Era::Win2000, "My Computer", icon.clone(), false, (w, h - luna::TALLER));
    form.set_xp(true);
    form.layout(&f);
    form.show_place("My Computer", icon.clone(), false, "My Computer", icon.clone());
    form.set_nav(Nav { up: true, at_my_computer: true, ..Nav::default() });
    change(&mut form);
    form.layout(&f);
    LAID.with(|l| *l.borrow_mut() = [4, 6].iter().map(|&i| (form.view.cell(i), form.view.icon_rect(i))).filter(|_| form.view.items.len() > 6).collect());
    let (cw, chh) = form.size_now();
    let mut classic = Framebuffer::new(cw, chh, 0);
    let ((), recs) = luna::record(|| form.paint(&mut classic, &WINXP, &f));
    let rec = luna::window_frame(recs, (cw, chh)).expect("the frame was recorded");
    let mut out = Framebuffer::new(cw, chh + rec.taller(), 0);
    out.blit(&classic, 0, rec.taller());
    luna::paint(&mut out, &rec, None, &regular);
    out
}

thread_local! {
    /// The last window's items 4 and 6 (the survey's bitmap and unknown file): their cells and
    /// pictures as laid out, for the comparison's masks.
    static LAID: std::cell::RefCell<Vec<(Rect, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn file(id: &str, folder: bool) -> Item {
    let name = id.rsplit('\\').next().unwrap().to_string();
    Item {
        id: id.into(),
        name,
        picture: if folder { Picture::Folder } else { Picture::Kind(Kind::Ending) },
        shortcut: false,
        folder,
        type_name: if folder { "File Folder".into() } else { "Text Document".into() },
        size: if folder { 0 } else { 2048 },
        modified: 0,
    }
}

/// A folder of two folders and three files in `mode`, the second file selected; `active`: the
/// window in front.
fn files(mode: ViewMode, active: bool) -> Framebuffer {
    window(520, 260, |w| {
        w.files = true;
        w.set_items(vec![
            file("C:\\T\\Letters", true),
            file("C:\\T\\Pictures", true),
            file("C:\\T\\Notes.txt", false),
            file("C:\\T\\Plan.txt", false),
            file("C:\\T\\Setup.exe", false),
        ]);
        w.set_view_mode(mode);
        w.view.select_only(Some(3));
        w.set_active(active);
    })
}

/// The survey's "Test Folder" (notes.md, opening lines): two folders, four text files' kinds, a
/// bitmap, a file of no known kind; names as XP showed them.
fn survey_items() -> Vec<Item> {
    let f = |name: &str, ext: &str, type_name: &str, size: u64| Item {
        id: format!("E:\\Test Folder\\{name}{ext}"),
        name: name.into(),
        picture: if ext.is_empty() { Picture::Folder } else { Picture::Kind(Kind::Ending) },
        shortcut: false,
        folder: ext.is_empty(),
        type_name: type_name.into(),
        size,
        modified: bevel_core::desktop_icons::local_filetime(2026, 11, 29, 19, 53),
    };
    vec![
        f("Another Folder", "", "File Folder", 0),
        f("Sub Folder", "", "File Folder", 0),
        f("A file with a rather long name for wrapping", ".txt", "Text Document", 60),
        f("Notes", ".txt", "Text Document", 3000),
        f("Picture", ".bmp", "Bitmap Image", 6966),
        f("Readme", ".txt", "Text Document", 200),
        f("Report", ".dat", "DAT File", 100),
    ]
}

/// The survey's My Computer: Shared Documents and the user's documents, two hard disks, a floppy
/// and a CD drive, in the order the folder program gives them (drives by letter, then the folders).
fn survey_computer() -> Vec<Item> {
    let drive = |id: &str, name: &str, kind: DriveKind| Item {
        id: id.into(),
        name: name.into(),
        picture: Picture::Art(bevel_core::desktop_art::Art::Drive(kind)),
        shortcut: false,
        folder: false,
        type_name: String::new(),
        size: 0,
        modified: 0,
    };
    let folder = |id: &str, name: &str| Item { picture: Picture::Folder, folder: true, ..drive(id, name, DriveKind::Fixed) };
    vec![
        drive("A:\\", "3\u{bd} Floppy (A:)", DriveKind::Floppy),
        drive("C:\\", "Local Disk (C:)", DriveKind::Fixed),
        drive("D:\\", "CD Drive (D:)", DriveKind::CdRom),
        drive("E:\\", "QEMU VVFAT (E:)", DriveKind::Fixed),
        folder("C:\\Users\\Public\\Documents", "Shared Documents"),
        folder("C:\\Users\\User\\Documents", "User's Documents"),
    ]
}

/// XP's My Computer `w` x `h` in Tiles, grouped, with the task pane.
fn computer_tiles(w: i32, h: i32, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    window(w, h, |f| {
        with_pane(f, WebKind::MyComputer);
        f.set_items(survey_computer());
        f.view.set_details(bevel_core::desktop_icons::Columns::MyComputer);
        f.set_view_mode(ViewMode::Tiles);
        change(f);
    })
}

/// The survey's Test Folder in `mode` with the task pane, after `change`.
fn survey_folder(w: i32, h: i32, mode: ViewMode, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    test_folder(w, h, |f| {
        f.set_items(survey_items());
        f.set_view_mode(mode);
        change(f);
    })
}

/// Three tabs (My Computer, a drive, a folder) in `place`, the second in front; the X on the tab or
/// at the row's end; `close_look`: the X plain, under the pointer or held.
fn tabbed(place: Place, close_at: CloseAt, close_look: u8) -> Framebuffer {
    window(520, 240, |w| {
        let tab = |id: u64, title: &str, tip: &str| Tab { id, title: title.into(), tip: tip.into() };
        let tabs = vec![tab(1, "My Computer", "My Computer"), tab(2, "Local Disk (C:)", "C:\\"), tab(3, "Projects", "C:\\Projects")];
        w.set_tabs(place, Row { tabs, front: 1, close_at, close_look, xp: false });
    })
}
/// The survey's Folders tree (`folder-test-folders-pane`): the Desktop's rows, My Computer open with
/// its drives, Control Panel and the two document folders, E: open down to Test Folder (open, its
/// two folders), Test Folder selected; Test Folder in Icons beside it. `focused`: the tree has the
/// keyboard.
fn survey_tree(w: &mut FolderWindow, focused: bool) {
    use bevel_core::folder::pane::{NodeKind as K, NodeSpec};
    let spec = |id: &str, name: &str, kind: K, has_rows: bool| NodeSpec { id: id.into(), name: name.into(), kind, has_rows, hidden: false };
    w.show_place("Test Folder", my_computer(), true, "E:\\Test Folder", my_computer());
    w.status_bar = false;
    w.set_items(survey_items());
    w.set_view_mode(ViewMode::Large);
    w.show_tree(true);
    let t = &mut w.tree;
    t.set_rows(
        "::desktop",
        vec![
            spec("::my-documents", "My Documents", K::MyDocuments, true),
            spec("::my-computer", "My Computer", K::MyComputer, true),
            spec("::network-places", "My Network Places", K::NetworkPlaces, true),
            spec("::recycle-bin", "Recycle Bin", K::RecycleBin, false),
        ],
    );
    t.set_rows(
        "::my-computer",
        vec![
            spec("A:\\", "3\u{bd} Floppy (A:)", K::Drive(DriveKind::Floppy), true),
            spec("C:\\", "Local Disk (C:)", K::Drive(DriveKind::Fixed), true),
            spec("D:\\", "CD Drive (D:)", K::Drive(DriveKind::CdRom), true),
            spec("E:\\", "QEMU VVFAT (E:)", K::Drive(DriveKind::Fixed), true),
            spec("::control-panel", "Control Panel", K::ControlPanel, true),
            spec("C:\\Shared", "Shared Documents", K::PlaceFolder, true),
            spec("C:\\User", "User's Documents", K::PlaceFolder, true),
        ],
    );
    t.set_rows("E:\\", vec![spec("E:\\Test Folder", "Test Folder", K::Folder, true)]);
    t.set_rows("E:\\Test Folder", vec![spec("E:\\Test Folder\\Another Folder", "Another Folder", K::Folder, false), spec("E:\\Test Folder\\Sub Folder", "Sub Folder", K::Folder, false)]);
    for id in ["::my-computer", "E:\\", "E:\\Test Folder"] {
        let i = t.find(id).unwrap();
        t.nodes[i].open = true;
    }
    t.sel = t.find("E:\\Test Folder").unwrap();
    w.tree_focus = focused;
}

/// The survey's Windows Explorer (`explorer-start`): My Documents open and selected with My Music
/// and My Pictures (plain folders in Bevel95: their own pictures are left out of the comparison).
fn explorer_tree(w: &mut FolderWindow) {
    use bevel_core::folder::pane::{NodeKind as K, NodeSpec};
    let spec = |id: &str, name: &str, kind: K, has_rows: bool| NodeSpec { id: id.into(), name: name.into(), kind, has_rows, hidden: false };
    let docs = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::MyDocuments);
    w.show_place("My Documents", docs.clone(), true, "My Documents", docs);
    w.status_bar = false;
    w.set_items(vec![file("C:\\D\\My Music", true), file("C:\\D\\My Pictures", true)]);
    w.set_view_mode(ViewMode::Tiles);
    w.show_tree(true);
    let t = &mut w.tree;
    t.set_rows(
        "::desktop",
        vec![
            spec("::my-documents", "My Documents", K::MyDocuments, true),
            spec("::my-computer", "My Computer", K::MyComputer, true),
            spec("::network-places", "My Network Places", K::NetworkPlaces, true),
            spec("::recycle-bin", "Recycle Bin", K::RecycleBin, false),
        ],
    );
    t.set_rows("::my-documents", vec![spec("C:\\D\\My Music", "My Music", K::Folder, false), spec("C:\\D\\My Pictures", "My Pictures", K::Folder, false)]);
    let i = t.find("::my-documents").unwrap();
    t.nodes[i].open = true;
    t.sel = i;
}

/// The survey's Folders tree in an 800 x 600 window (the scenes' size) or a smaller one for the
/// golden pictures, at whole `size` as the window host draws it (upscaled: smooth XP pictures).
fn tree_at(w: i32, h: i32, size: i32, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    // As the folder program at its start: its caption's XP picture smooth above size 1.
    luna::use_folder_masters();
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let folder = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::Folder);
    let mut form = FolderWindow::new(Era::Win2000, "Test Folder", folder.clone(), true, (w, h - luna::TALLER));
    form.set_xp(true);
    form.layout(&f);
    form.set_nav(Nav { back: true, up: true, ..Nav::default() });
    change(&mut form);
    form.layout(&f);
    let (cw, chh) = form.size_now();
    let mut classic = Framebuffer::new(cw, chh, 0);
    let (((), recs), notes) = luna::with_icons(size, || luna::record(|| form.paint(&mut classic, &WINXP, &f)));
    let rec = luna::window_frame(recs, (cw, chh)).expect("the frame was recorded");
    let mut out = Framebuffer::new(cw, chh + rec.taller(), 0);
    out.blit(&classic, 0, rec.taller());
    // The caption's icon noted as the window host notes it.
    let (_, caption) = luna::with_icons(size, || luna::paint(&mut out, &rec, None, &regular));
    if size == 1 {
        return out;
    }
    let mut big = bevel_core::scale::Scale::whole(size).enlarge(&out);
    luna::lay_icons(&mut big, &notes, size, (0, rec.taller()));
    luna::lay_icons(&mut big, &caption, size, (0, 0));
    big
}

/// Files of the kinds the 2000 look draws by a fixed picture, a program, a shortcut and a picture
/// file, in `mode`, with two tabs (My Computer, a folder); XP's own picture for each kind.
fn kinds(w: &mut FolderWindow, mode: ViewMode) {
    let folder = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::Folder);
    w.show_place("Kinds", folder.clone(), true, "C:\\Kinds", folder);
    w.status_bar = false;
    let mut items: Vec<Item> = ["Notes.txt", "Setup.ini", "Driver.dll", "Start.bat", "Guide.hlp", "Photo.bmp", "Old.fon", "Page.htm", "Tool.exe", "Script.cmd"]
        .iter()
        .map(|n| {
            let mut i = file(&format!("C:\\Kinds\\{n}"), false);
            if n.ends_with(".exe") {
                i.picture = Picture::Kind(Kind::Program);
            }
            i
        })
        .collect();
    // A shortcut whose picture is its target's kind (a text file): XP's arrow over it.
    let mut link = file("C:\\Kinds\\Readme.txt", false);
    link.name = "Shortcut to Readme".into();
    link.shortcut = true;
    items.push(link);
    w.set_items(items);
    w.set_view_mode(mode);
    let tab = |id: u64, title: &str, tip: &str| Tab { id, title: title.into(), tip: tip.into() };
    w.set_tabs(Place::OverFiles, Row { tabs: vec![tab(1, "My Computer", "My Computer"), tab(2, "Kinds", "C:\\Kinds")], front: 1, close_at: CloseAt::Tab, close_look: 0, xp: false });
}

/// A disc of `n` square in `color` with a white ring, see-through around it (a made-up picture of
/// the person's own: which size of it shows is told by its colour).
fn disc(n: i32, color: u32) -> Icon {
    let c = (n as f32 - 1.0) / 2.0;
    let pixels = (0..n * n)
        .map(|k| {
            let d = (((k % n) as f32 - c).powi(2) + ((k / n) as f32 - c).powi(2)).sqrt();
            if d > c { 0 } else if d > c * 0.8 { 0xFFFF_FFFF } else { 0xFF00_0000 | color }
        })
        .collect();
    Icon { width: n, height: n, pixels }
}

/// Two of the person's own files in Tiles, the second a shortcut: Windows' 32×32 (red), its 48×48
/// for the tile (green) and its largest averaged to the box at size 2 (blue).
fn own_tiles(w: &mut FolderWindow) {
    let folder = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::Folder);
    w.show_place("Own", folder.clone(), true, "C:\\Own", folder);
    w.status_bar = false;
    let shell = std::sync::Arc::new(bevel_core::desktop_icons::ShellPicture {
        large: Some(disc(32, 0xC00000)),
        small: Some(disc(16, 0xC00000)),
        tile: Some(disc(48, 0x00A000)),
        tile_big: Some(disc(96, 0x0000C0)),
    });
    let mut a = file("C:\\Own\\Paper.xyz", false);
    a.picture = Picture::Shell(shell.clone());
    let mut b = file("C:\\Own\\Paper link.xyz", false);
    b.picture = Picture::Shell(shell);
    b.shortcut = true;
    w.set_items(vec![a, b]);
    w.set_view_mode(ViewMode::Tiles);
    w.view.select_only(Some(1));
}

/// XP's My Computer with every kind of drive.
fn every_drive(w: &mut FolderWindow) {
    let drive = |id: &str, name: &str, kind: DriveKind| Item {
        id: id.into(),
        name: name.into(),
        picture: Picture::Art(bevel_core::desktop_art::Art::Drive(kind)),
        shortcut: false,
        folder: false,
        type_name: String::new(),
        size: 0,
        modified: 0,
    };
    w.status_bar = false;
    w.set_items(vec![
        drive("A:\\", "3\u{bd} Floppy (A:)", DriveKind::Floppy),
        drive("B:\\", "5\u{bc} Floppy (B:)", DriveKind::Floppy525),
        drive("C:\\", "Local Disk (C:)", DriveKind::Fixed),
        drive("D:\\", "CD Drive (D:)", DriveKind::CdRom),
        drive("F:\\", "Removable Disk (F:)", DriveKind::Removable),
        drive("Z:\\", "Share on Server (Z:)", DriveKind::Network),
    ]);
    w.view.set_details(bevel_core::desktop_icons::Columns::MyComputer);
    w.set_view_mode(ViewMode::Tiles);
}

/// The Folders pane against the owner's XP (x 4..207: the pane and the bar beside it, rows 116..595).
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_tree_matches_the_owners_xp() {
    let pane = Rect::new(4, 116, 204, 480);
    let scenes: Vec<(&str, Framebuffer, Vec<Rect>)> = vec![
        ("folder-test-folders-pane", tree_at(800, 600, 1, |w| survey_tree(w, true)), vec![]),
        ("folder-tree-selection-unfocused", tree_at(800, 600, 1, |w| survey_tree(w, false)), vec![]),
        (
            "folder-tree-close-hot",
            tree_at(800, 600, 1, |w| {
                survey_tree(w, true);
                w.close_look = 1;
            }),
            // XP's pointer over the X.
            vec![Rect::new(188, 124, 12, 16)],
        ),
        // My Music's and My Pictures' own pictures (not in Bevel95), and XP's pointer at My Documents.
        ("explorer-start", tree_at(800, 600, 1, explorer_tree), vec![Rect::new(45, 174, 17, 34), Rect::new(50, 170, 14, 20)]),
    ];
    let mut out = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("private").join("probes").join("xp-folders").join("ours");
    let _ = std::fs::create_dir_all(&out);
    for (scene, ours, masks) in scenes {
        let Some(xp) = whole(scene) else {
            println!("{scene}: no capture");
            continue;
        };
        out.push(format!("tree-{scene}.png"));
        write_png(&out, &ours);
        out.pop();
        // Ours, XP's and where they differ (red: more than 2 levels), side by side, twice as large.
        let r = Rect::new(0, 112, 212, 300);
        let mut side = Framebuffer::new((r.w * 3 + 8) * 2, r.h * 2, 0xFFFF_FFFF);
        for y in 0..r.h {
            for x in 0..r.w {
                let (p, q) = (ours.get(r.x + x, r.y + y), xp.get(r.x + x, r.y + y));
                let d = [16, 8, 0].iter().map(|&k| (((p >> k) & 0xFF) as i32 - ((q >> k) & 0xFF) as i32).abs()).max().unwrap();
                let e = if d == 0 { 0xFFFF_FFFF } else if d <= 2 { 0xFFFF_C8C8 } else { 0xFFFF_0000 };
                for (k, c) in [p | 0xFF00_0000, q | 0xFF00_0000, e].into_iter().enumerate() {
                    side.fill(Rect::new(((r.w + 4) * k as i32 + x) * 2, y * 2, 2, 2), c);
                }
            }
        }
        out.push(format!("tree-side-{scene}.png"));
        write_png(&out, &side);
        out.pop();
        let (n, d, m) = count(&ours, &xp, pane, &masks);
        let (hn, hd, hm) = count(&ours, &xp, Rect::new(4, 116, 204, 23), &masks);
        println!("{scene}: Folders pane: {d} of {n} differ, at most {m}; its header {hd} of {hn}, at most {hm}");
    }
}

/// A folder full of plain folders (two hidden, one selected), shown as the folder program shows a
/// place (`show_place` after `set_xp`), in `mode`; framed, at whole `size` as the window host draws
/// it (`luna::with_icons`, `Scale::enlarge`, `luna::lay_icons`; `xp_drawn = upscaled`).
fn folders_at(mode: ViewMode, size: i32) -> Framebuffer {
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let folder = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::Folder);
    let mut form = FolderWindow::new(Era::Win2000, "Windows", folder.clone(), true, (360, 220 - luna::TALLER));
    form.set_xp(true);
    form.layout(&f);
    form.show_place("Windows", folder.clone(), true, "C:\\Windows", folder);
    form.set_items((0..9).map(|k| file(&format!("C:\\Windows\\Folder {k}"), true)).collect());
    form.view.set_hidden(["C:\\Windows\\Folder 2".to_string(), "C:\\Windows\\Folder 5".to_string()]);
    form.set_view_mode(mode);
    form.view.select_only(Some(4));
    form.layout(&f);
    let (cw, chh) = form.size_now();
    let mut classic = Framebuffer::new(cw, chh, 0);
    let (((), recs), notes) = luna::with_icons(size, || luna::record(|| form.paint(&mut classic, &WINXP, &f)));
    let rec = luna::window_frame(recs, (cw, chh)).expect("the frame was recorded");
    let mut out = Framebuffer::new(cw, chh + rec.taller(), 0);
    out.blit(&classic, 0, rec.taller());
    luna::paint(&mut out, &rec, None, &regular);
    if size == 1 {
        return out;
    }
    let mut big = bevel_core::scale::Scale::whole(size).enlarge(&out);
    luna::lay_icons(&mut big, &notes, size, (0, rec.taller()));
    big
}

/// A folder of 30 text files in Details (the header, both of the file area's scroll bars and the
/// task pane), 520 x 300, with three tabs, framed and drawn at `quarters` as the window host draws it
/// in the upscaled way (`luna::parts`, `with_icons`, `Scale::enlarge`, `lay_masters`, `lay_icons`),
/// the window's shape cut (`luna::corner_insets`: nothing outside it).
fn masters_at(quarters: i32) -> Framebuffer {
    luna::set_upscaled(true);
    luna::use_folder_masters();
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let folder = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::Folder);
    let mut form = FolderWindow::new(Era::Win2000, "Test Folder", folder.clone(), true, (560, 320 - luna::TALLER));
    form.set_xp(true);
    form.layout(&f);
    form.show_place("Test Folder", folder.clone(), true, "E:\\Test Folder", folder);
    form.set_items((0..30).map(|k| file(&format!("E:\\Test Folder\\File {k}.txt"), false)).collect());
    form.set_view_mode(ViewMode::Details);
    form.view.select_only(Some(2));
    let tab = |id: u64, title: &str, tip: &str| Tab { id, title: title.into(), tip: tip.into() };
    let tabs = vec![tab(1, "My Computer", "My Computer"), tab(2, "Test Folder", "E:\\Test Folder")];
    form.set_tabs(Place::OverFiles, Row { tabs, front: 1, close_at: CloseAt::Tab, close_look: 0, xp: false });
    form.layout(&f);
    upscaled(&mut form, &f, quarters).0
}

/// `form` (laid out) framed and drawn at `quarters` as the window host draws it in the upscaled way,
/// the window's shape cut; also the rows XP's frame adds above the classic picture.
fn upscaled(form: &mut FolderWindow, f: &Fonts, quarters: i32) -> (Framebuffer, i32) {
    let regular = f.regular;
    let scale = bevel_core::scale::Scale::from_quarters(quarters);
    let (cw, chh) = form.size_now();
    let whole = if quarters % 4 == 0 { quarters / 4 } else { 1 };
    let mut classic = Framebuffer::new(cw, chh, 0);
    let ((((), recs), notes), form_ops) = luna::parts(true, || luna::with_icons(whole, || luna::record(|| form.paint(&mut classic, &WINXP, f))));
    let rec = luna::window_frame(recs, (cw, chh)).expect("the frame was recorded");
    let taller = rec.taller();
    let mut out = Framebuffer::new(cw, chh + taller, 0);
    out.blit(&classic, 0, taller);
    let mut ops: Vec<luna::Op> = form_ops.into_iter().map(|op| op.moved(0, taller)).collect();
    ops.extend(luna::paint(&mut out, &rec, None, regular));
    let mut big = scale.enlarge(&out);
    luna::lay_masters(&mut big, &out, &ops, scale);
    if whole > 1 {
        luna::lay_icons(&mut big, &notes, whole, (0, taller));
    }
    for (y, (l, r)) in luna::corner_insets(scale).into_iter().enumerate() {
        for x in (0..l).chain(big.width - r..big.width) {
            big.set(x, y as i32, 0);
        }
    }
    (big, taller)
}

/// The Standard Buttons band of a 560-wide XP folder window at `quarters`, drawn as the window host
/// draws it in the upscaled way (`upscaled`), cut out with a row above and below: Back and Forward
/// as `change` leaves them (grayed without a history), Up, Search, Folders and Views.
fn toolbar_at(quarters: i32, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    luna::set_upscaled(true);
    luna::use_folder_masters();
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let folder = bevel_core::folder::art::small_in(Era::Win2000, true, bevel_core::folder::art::Small::Folder);
    let mut form = FolderWindow::new(Era::Win2000, "Test Folder", folder.clone(), true, (560, 240 - luna::TALLER));
    form.set_xp(true);
    form.layout(&f);
    form.show_place("Test Folder", folder.clone(), true, "E:\\Test Folder", folder);
    form.set_nav(Nav { up: true, ..Nav::default() });
    change(&mut form);
    form.layout(&f);
    let band = form.chrome().tool_band;
    let (big, taller) = upscaled(&mut form, &f, quarters);
    let scale = bevel_core::scale::Scale::from_quarters(quarters);
    let (y0, y1) = (scale.at(band.y + taller - 1), scale.at(band.bottom() + taller + 1));
    let mut out = Framebuffer::new(scale.at(band.right()), y1 - y0, 0);
    out.blit_part(&big, Rect::new(0, y0, out.width, out.height), 0, 0);
    out
}

/// The masters' way changes nothing at size 1: the picture is the 1x painting itself, its corners
/// XP's own cut.
#[test]
fn masters_leave_size_1_alone() {
    let one = masters_at(4);
    let scale = bevel_core::scale::Scale::whole(1);
    let mut same = one.clone();
    luna::lay_masters(&mut same, &one, &[], scale);
    assert_eq!(same.pixels, one.pixels);
    assert!(luna::corner_insets(scale).iter().map(|r| r.0).eq([5, 3, 2, 1, 1]));
}

#[test]
#[ignore = "writes tests/golden/winxp-folder-masters-*.png and winxp-folder-toolbar-*.png (only these); run it on request"]
fn write_xp_masters_goldens() {
    for (name, image) in goldens().into_iter().filter(|(n, _)| n.starts_with("winxp-folder-masters") || n.starts_with("winxp-folder-toolbar")) {
        write_png(&golden_path(name), &image);
        println!("wrote {}", golden_path(name).display());
    }
}

/// Pictures for the owner (not golden pictures: written into `private`): the Standard Buttons band
/// at size 2 upscaled as the build draws it, plain and with Search under the pointer
/// (`BEVEL95_PICTURE_PREFIX` begins the files' names, default `new`: `new-200.png`,
/// `new-search-hot-200.png`).
#[test]
#[ignore = "writes the owner's pictures into private/"]
fn write_owners_toolbar_pictures() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("private").join("probes").join("xp-toolbar-20261208");
    std::fs::create_dir_all(&dir).unwrap();
    let prefix = std::env::var("BEVEL95_PICTURE_PREFIX").unwrap_or_else(|_| "new".into());
    write_png(&dir.join(format!("{prefix}-200.png")), &toolbar_at(8, |_| {}));
    write_png(&dir.join(format!("{prefix}-search-hot-200.png")), &toolbar_at(8, |w| w.bar.hot_tool = Some((Tool::Search, false))));
}

/// Under XP's style a folder window's folders are XP's own (shell32 4), never the 2000 look's: the
/// owner's windows showed the 2000 look's folder (the view's XP switch was lost at every place
/// shown), and its caption and address bar the 2000 look's small folder.
#[test]
fn xp_folders_are_xps_own() {
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    for mode in [ViewMode::Large, ViewMode::Small, ViewMode::List, ViewMode::Details, ViewMode::Tiles] {
        let mut form = FolderWindow::new(Era::Win2000, "Windows", my_computer(), true, (360, 220));
        form.set_xp(true);
        form.layout(&f);
        form.show_place("Windows", my_computer(), true, "C:\\Windows", my_computer());
        assert!(form.view.xp_window, "{mode:?}: the view keeps XP's pictures after a place is shown");
        form.set_items(vec![file("C:\\Windows\\Folder", true)]);
        form.set_view_mode(mode);
        form.layout(&f);
        let mut fb = Framebuffer::new(form.size_now().0, form.size_now().1, 0);
        form.paint(&mut fb, &WINXP, &f);
        let r = form.view.icon_rect(0);
        let n = r.w;
        let xp = bevel_core::xp_icons::icon(bevel_core::xp_icons::XpIcon::Folder, n);
        // Details' sorted column (Name) is tinted, as XP's.
        let mut want = Framebuffer::new(n, n, if mode == ViewMode::Details { 0xFFF7_F7F7 } else { 0xFFFF_FFFF });
        want.draw_icon(&xp, 0, 0);
        let mut got = Framebuffer::new(n, n, 0);
        got.blit_part(&fb, r, 0, 0);
        assert_eq!(got.pixels, want.pixels, "{mode:?}: the folder at {r:?} is XP's own ({n})");
    }
    use bevel_core::folder::art::{Small, small, small_in, listed_in};
    for s in [Small::Folder, Small::ClosedFolder, Small::MyComputer, Small::MyDocuments, Small::Drive(bevel_core::folder::art::DriveKind::Fixed)] {
        assert_ne!(small_in(Era::Win2000, true, s).pixels, small(Era::Win2000, s).pixels, "{s:?}: XP's own in the caption");
        assert_eq!(listed_in(Era::Win2000, true, s).pixels, small_in(Era::Win2000, true, s).pixels, "{s:?}: the address bar's too");
    }
}

fn goldens() -> Vec<(&'static str, Framebuffer)> {
    let s = |change: fn(&mut FolderWindow)| window(520, 200, change);
    vec![
        ("winxp-folder-rebar", s(|_| {})),
        ("winxp-folder-menu-hot", s(|w| w.bar.hot_title = Some(0))),
        ("winxp-folder-up-hot", s(|w| w.bar.hot_tool = Some((Tool::Up, false)))),
        ("winxp-folder-search-hot", s(|w| w.bar.hot_tool = Some((Tool::Search, false)))),
        ("winxp-folder-folders-checked", s(|w| w.bar.checked = vec![Tool::Folders])),
        ("winxp-folder-views-open", s(|w| w.bar.open_list = Some(Tool::Views))),
        (
            "winxp-folder-back-hot",
            s(|w| {
                w.set_nav(Nav { back: true, forward: true, up: true, ..Nav::default() });
                w.bar.hot_tool = Some((Tool::Back, false));
            }),
        ),
        ("winxp-folder-go-hot", s(|w| w.bar.hot_go = true)),
        ("winxp-folder-tabs-over-files", tabbed(Place::OverFiles, CloseAt::Tab, 0)),
        ("winxp-folder-tabs-under-address", tabbed(Place::UnderAddress, CloseAt::Tab, 1)),
        ("winxp-folder-tabs-under-menu", tabbed(Place::UnderMenu, CloseAt::End, 0)),
        ("winxp-folder-tabs-above-menu", tabbed(Place::AboveMenu, CloseAt::End, 2)),        ("winxp-folder-files-icons", files(ViewMode::Large, true)),
        ("winxp-folder-files-list", files(ViewMode::List, true)),
        ("winxp-folder-files-details", files(ViewMode::Details, true)),
        ("winxp-folder-files-details-behind", files(ViewMode::Details, false)),
        ("winxp-folder-tasks-mycomputer", window(520, 480, |w| with_pane(w, WebKind::MyComputer))),
        ("winxp-folder-tasks-folder", test_folder(520, 480, |_| {})),
        // XP SP3's Recycle Bin holding one file (2026-12-07): Recycle Bin Tasks, its Other Places.
        ("winxp-folder-tasks-recycle-bin", window(520, 480, |w| {
            let bin = bevel_core::xp_icons::icon(bevel_core::xp_icons::XpIcon::RecycleFull, 16);
            w.show_place("Recycle Bin", bin.clone(), false, "Recycle Bin", bin);
            with_pane(w, WebKind::RecycleBin);
            w.set_bin(true);
            let mut gone = file(r"C:\$Recycle.Bin\$R4Q2W7X.txt", false);
            (gone.name, gone.size) = ("New Text Document".into(), 0);
            w.set_items(vec![gone]);
            w.set_view_mode(ViewMode::Tiles);
        })),
        ("winxp-folder-tasks-file", test_folder(520, 480, |w| {
            let mut notes = file("E:\\Test Folder\\Notes.txt", false);
            notes.modified = bevel_core::desktop_icons::local_filetime(2026, 11, 29, 19, 53);
            w.set_items(vec![file("E:\\Test Folder\\Sub Folder", true), notes]);
            w.view.select_only(Some(1));
            w.toggle_task_box(Section::Details);
            w.tasks.hot = Some(Hit::Task(Task::Copy));
        })),
        ("winxp-folder-tasks-several-hot-header", test_folder(520, 480, |w| {
            w.set_items(vec![file("E:\\Test Folder\\Sub Folder", true), file("E:\\Test Folder\\Notes.txt", false)]);
            w.view.select_only(Some(0));
            w.view.key(bevel_core::desktop_icons::Key::SelectAll);
            w.tasks.hot = Some(Hit::Header(Section::Places));
            w.toggle_task_box(Section::Files);
        })),
        ("winxp-folder-tasks-scrolled", test_folder(520, 300, |w| {
            w.set_items(vec![file("E:\\Test Folder\\Notes.txt", false)]);
            w.view.select_only(Some(0));
            w.toggle_task_box(Section::Details);
        })),
        ("winxp-folder-folders-icons", folders_at(ViewMode::Large, 1)),
        ("winxp-folder-folders-icons-200", folders_at(ViewMode::Large, 2)),
        ("winxp-folder-folders-list-200", folders_at(ViewMode::List, 2)),
        ("winxp-folder-files-scrolled", window(360, 240, |w| {
            w.set_items((0..30).map(|k| file(&format!("C:\\T\\File {k}.txt"), false)).collect());
            w.set_view_mode(ViewMode::Details);
        })),
        ("winxp-folder-tiles-mycomputer", computer_tiles(620, 420, |_| {})),
        ("winxp-folder-tiles-mycomputer-selected", computer_tiles(620, 420, |w| w.view.select_only(Some(1)))),
        ("winxp-folder-tiles", survey_folder(620, 420, ViewMode::Tiles, |w| w.view.select_only(Some(3)))),
        ("winxp-folder-tiles-behind", survey_folder(620, 420, ViewMode::Tiles, |w| {
            w.view.select_only(Some(3));
            w.set_active(false);
        })),
        ("winxp-folder-icons", survey_folder(620, 420, ViewMode::Large, |w| w.view.select_only(Some(3)))),
        ("winxp-folder-list", survey_folder(620, 420, ViewMode::List, |w| w.view.select_only(Some(3)))),
        ("winxp-folder-details", survey_folder(620, 420, ViewMode::Details, |w| w.view.select_only(Some(3)))),
        // Hot states (fourth round): Size's header under the pointer; the down arrow and the thumb of
        // a scrolled list; the task pane's thumb held; a tab behind under the pointer.
        ("winxp-folder-header-hot", survey_folder(620, 420, ViewMode::Details, |w| w.xp_hot = Some(Part::Header(1)))),
        ("winxp-folder-scroll-arrow-hot", window(360, 240, |w| {
            w.set_items((0..30).map(|k| file(&format!("C:\\T\\File {k}.txt"), false)).collect());
            w.set_view_mode(ViewMode::Details);
            w.xp_hot = Some(Part::Scroll(Scroll::Down));
        })),
        ("winxp-folder-scroll-thumb-hot", window(360, 240, |w| {
            w.set_items((0..30).map(|k| file(&format!("C:\\T\\File {k}.txt"), false)).collect());
            w.set_view_mode(ViewMode::Details);
            w.xp_hot = Some(Part::VThumb);
        })),
        ("winxp-folder-tab-hot", window(520, 240, |w| {
            let tab = |id: u64, title: &str, tip: &str| Tab { id, title: title.into(), tip: tip.into() };
            let tabs = vec![tab(1, "My Computer", "My Computer"), tab(2, "Local Disk (C:)", "C:\\"), tab(3, "Projects", "C:\\Projects")];
            w.set_tabs(Place::OverFiles, Row { tabs, front: 1, close_at: CloseAt::Tab, close_look: 0, xp: false });
            w.xp_hot = Some(Part::Tab(3));
        })),
        ("winxp-folder-tree", tree_at(560, 400, 1, |w| survey_tree(w, true))),
        ("winxp-folder-tree-behind", tree_at(560, 400, 1, |w| survey_tree(w, false))),
        ("winxp-folder-tree-close-hot", tree_at(560, 400, 1, |w| {
            survey_tree(w, true);
            w.close_look = 1;
        })),
        ("winxp-folder-tree-scrolled", tree_at(420, 260, 1, |w| survey_tree(w, true))),
        ("winxp-folder-tree-explorer", tree_at(560, 400, 1, explorer_tree)),
        // XP's status bar (fourth round): the survey's folder; two items selected; a menu's help.
        ("winxp-folder-status", status_scene(640, 320, |_| {})),
        ("winxp-folder-status-selected", status_scene(640, 320, |w| {
            w.view.select_only(Some(3));
            w.view.key(bevel_core::desktop_icons::Key::SelectAll);
        })),
        ("winxp-folder-status-help", status_scene(640, 320, |w| w.help = Some("Opens Help.".into()))),
        ("winxp-folder-tree-200", tree_at(420, 260, 2, |w| survey_tree(w, true))),
        ("winxp-folder-kinds-icons", tree_at(560, 360, 1, |w| kinds(w, ViewMode::Large))),
        ("winxp-folder-kinds-list-200", tree_at(420, 260, 2, |w| kinds(w, ViewMode::List))),
        ("winxp-folder-kinds-tiles", tree_at(620, 420, 1, |w| kinds(w, ViewMode::Tiles))),
        ("winxp-folder-every-drive", tree_at(620, 360, 1, every_drive)),
        ("winxp-folder-own-tiles", tree_at(520, 240, 1, own_tiles)),
        ("winxp-folder-own-tiles-200", tree_at(520, 240, 2, own_tiles)),
        ("winxp-folder-masters-150", masters_at(6)),
        ("winxp-folder-masters-200", masters_at(8)),
        ("winxp-folder-masters-300", masters_at(12)),
        // The Standard Buttons at size 2 upscaled: Search from XP's own larger picture (plain, under
        // the pointer, pushed in), the other pictures enlarged; Back and Forward grayed and lit.
        ("winxp-folder-toolbar-200", toolbar_at(8, |_| {})),
        ("winxp-folder-toolbar-search-hot-200", toolbar_at(8, |w| w.bar.hot_tool = Some((Tool::Search, false)))),
        ("winxp-folder-toolbar-search-checked-200", toolbar_at(8, |w| w.bar.checked = vec![Tool::Search])),
        (
            "winxp-folder-toolbar-back-hot-200",
            toolbar_at(8, |w| {
                w.set_nav(Nav { back: true, forward: true, up: true, ..Nav::default() });
                w.bar.hot_tool = Some((Tool::Back, false));
            }),
        ),
    ]
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(format!("{name}.png"))
}

#[test]
fn xp_folder_golden_images_match() {
    for (name, image) in goldens() {
        let path = golden_path(name);
        assert!(path.exists(), "{name} missing; `cargo test -p bevel-core --test xp_folder -- --ignored write_xp_folder_goldens` writes it");
        let expected = read_png(&path);
        let differ = expected.pixels.iter().zip(&image.pixels).filter(|(a, b)| (*a ^ *b) & 0xFF_FFFF != 0).count();
        if (expected.width, expected.height) != (image.width, image.height) || differ > 0 {
            write_png(&path.with_extension("actual.png"), &image);
            panic!("{name}: {differ} pixels differ");
        }
    }
}

#[test]
#[ignore = "writes tests/golden/winxp-folder-*.png (only these); run it on request"]
fn write_xp_folder_goldens() {
    for (name, image) in goldens() {
        write_png(&golden_path(name), &image);
        println!("wrote {}", golden_path(name).display());
    }
}

/// XP's measured places in an 800-wide window (the owner's XP): the bands' rows, the buttons, the
/// address box and Go, the file area's top.
#[test]
fn xp_folder_geometry() {
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let mut form = FolderWindow::new(Era::Win2000, "My Computer", my_computer(), false, (800, 593));
    form.set_xp(true);
    form.layout(&f);
    let t = luna::TALLER;
    let ch = form.chrome();
    assert_eq!((ch.rebar.y + t, ch.rebar.bottom() + t), (30, 116));
    assert_eq!((ch.tool_band.y + t, ch.tool_band.h, ch.address_band.y + t), (54, 38, 94));
    let at = |tool: Tool| ch.buttons.iter().find(|b| b.tool == tool).unwrap().main;
    assert_eq!((at(Tool::Up).x, at(Tool::Up).w), (134, 32));
    assert_eq!((at(Tool::Search).x, at(Tool::Search).w), (172, 72));
    assert_eq!((at(Tool::Folders).x, at(Tool::Folders).w), (244, 74));
    assert_eq!((at(Tool::Views).x, at(Tool::Views).w), (324, 39));
    assert_eq!(ch.combo, Rect::new(53, 94 - t, 686, 22));
    assert_eq!(ch.go, Some(Rect::new(741, 94 - t, 51, 22)));
    assert_eq!(ch.titles[0], Rect::new(6, 31 - t, 32, 19));
    assert_eq!(ch.list_top() + t, 116);
}

fn whole(scene: &str) -> Option<Framebuffer> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|a| a.join("private").join("probes").join("xp-folders").join("whole")).find(|d| d.exists())?;
    Some(read_png(&dir.join(format!("{scene}.png"))))
}

/// (compared, differing, largest difference) inside `r`, leaving out `masks`.
fn count(a: &Framebuffer, b: &Framebuffer, r: Rect, masks: &[Rect]) -> (u32, u32, u32) {
    let mut c = (0, 0, 0);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if masks.iter().any(|m| m.contains(x, y)) || x >= a.width.min(b.width) || y >= a.height.min(b.height) {
                continue;
            }
            let (p, q) = (a.get(x, y), b.get(x, y));
            let d = [16, 8, 0].iter().map(|&k| (((p >> k) & 0xFF) as i32 - ((q >> k) & 0xFF) as i32).unsigned_abs()).max().unwrap();
            c.0 += 1;
            if d > 0 {
                c.1 += 1;
                c.2 = c.2.max(d);
            }
        }
    }
    c
}

/// The task pane switched on (the web view on, its fonts given) for a place of `kind`.
fn with_pane(w: &mut FolderWindow, kind: WebKind) {
    let (regular, bold) = fonts();
    w.web.fonts = Some(std::sync::Arc::new(WebFonts { body: regular, bold: bold.clone(), title: bold }));
    w.web.kind = kind;
    // XP's status bar is off by default (the survey, section 7).
    w.status_bar = false;
    w.set_web(true);
}

/// A plain folder ("Test Folder" on the drive E:, as the survey's) with the task pane, after `change`.
fn test_folder(w: i32, h: i32, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    window(w, h, |f| {
        f.show_place("Test Folder", my_computer(), true, "E:\\Test Folder", my_computer());
        f.tasks.parent = Some(("QEMU VVFAT (E:)".into(), Parent::Drive(DriveKind::Fixed)));
        f.tasks.printable = Some(|n| n.to_lowercase().ends_with(".txt"));
        with_pane(f, WebKind::Folder);
        change(f);
    })
}

/// The survey's Test Folder in Icons with XP's status bar on (`folder-test-icons-statusbar`: "7
/// objects", "9.19 KB", My Computer): the folder's size set to XP's (9,411 bytes on its PC).
fn status_scene(w: i32, h: i32, change: impl FnOnce(&mut FolderWindow)) -> Framebuffer {
    survey_folder(w, h, ViewMode::Large, |f| {
        f.status_bar = true;
        f.total_size = 9411;
        let size = f.size_now();
        f.resize(size, false);
        change(f);
    })
}

/// XP's status bar against the owner's XP: the 23 rows above the bottom frame (x 4..795).
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_status_bar_matches_the_owners_xp() {
    let Some(xp) = whole("folder-test-icons-statusbar") else {
        println!("no capture");
        return;
    };
    let ours = status_scene(800, 600, |_| {});
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("private").join("probes").join("xp-folders").join("ours").join("folder-test-icons-statusbar.png");
    write_png(&out, &ours);
    let (n, d, m) = count(&ours, &xp, Rect::new(4, 573, 792, 23), &[]);
    println!("status bar: {d} of {n} differ, at most {m}");
    for (name, r) in [("text part", Rect::new(4, 573, 555, 23)), ("size part", Rect::new(559, 573, 81, 23)), ("zone and grip", Rect::new(640, 573, 156, 23))] {
        let (n, d, m) = count(&ours, &xp, r, &[]);
        println!("  {name}: {d} of {n} differ, at most {m}");
    }
}

/// The task pane against the owner's XP: My Computer's, a plain folder's (nothing selected; a
/// box folded; a header and a link under the pointer). Each scene's pane, x 4..213 from row 116.
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_task_pane_matches_the_owners_xp() {
    let pane = Rect::new(4, 116, 210, 480);
    let scenes: Vec<(&str, Framebuffer, Vec<Rect>)> = vec![
        ("folder-mycomputer", window(800, 600, |w| with_pane(w, WebKind::MyComputer)), vec![]),
        ("folder-test-tiles", test_folder(800, 600, |_| {}), vec![]),
        (
            "folder-test-tiles-file-selected",
            test_folder(800, 600, |w| {
                let mut notes = file("E:\\Test Folder\\Notes.txt", false);
                notes.name = "Notes".into();
                notes.size = 3113;
                notes.modified = bevel_core::desktop_icons::local_filetime(2026, 11, 29, 19, 53);
                w.set_items(vec![notes]);
                w.view.select_only(Some(0));
                w.toggle_task_box(Section::Details);
            }),
            // Publish is greyed in Bevel95 (blue in XP): left out.
            vec![Rect::new(26, 222, 160, 30)],
        ),
        (
            "folder-taskpane-link-hot",
            window(800, 600, |w| {
                with_pane(w, WebKind::MyComputer);
                w.tasks.hot = Some(Hit::Task(Task::SystemInformation));
            }),
            vec![Rect::new(124, 168, 90, 50)],
        ),
        (
            "folder-taskpane-header-hot",
            window(800, 600, |w| {
                with_pane(w, WebKind::MyComputer);
                w.tasks.hot = Some(Hit::Header(Section::System));
            }),
            vec![],
        ),
        (
            "folder-taskpane-collapsed",
            window(800, 600, |w| {
                with_pane(w, WebKind::MyComputer);
                w.toggle_task_box(Section::System);
            }),
            vec![],
        ),
    ];
    let mut out = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("private").join("probes").join("xp-folders").join("ours");
    let _ = std::fs::create_dir_all(&out);
    for (scene, ours, masks) in scenes {
        let Some(xp) = whole(scene) else {
            println!("{scene}: no capture");
            continue;
        };
        out.push(format!("pane-{scene}.png"));
        write_png(&out, &ours);
        out.pop();
        let (n, d, m) = count(&ours, &xp, pane, &masks);
        println!("{scene}: task pane: {d} of {n} differ, at most {m}");
    }
}

/// The file area against the owner's XP (x 214..795, rows 116..595): My Computer in Tiles with its
/// groups, the survey's Test Folder in each view. The bitmap's and the unknown file's pictures are
/// left out (XP's own for those kinds are not in Bevel95 yet), and in Tiles the bitmap's whole tile
/// (XP wrote its dimensions, "48 x 48", where Bevel95 writes its size).
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_views_match_the_owners_xp() {
    let area = Rect::new(214, 116, 582, 480);
    type Change = fn(&mut FolderWindow);
    let scenes: [(&str, Option<ViewMode>, Change); 8] = [
        ("folder-mycomputer", None, |_| {}),
        ("folder-mycomputer-drive-selected", None, |w| w.view.select_only(Some(1))),
        ("folder-test-tiles", Some(ViewMode::Tiles), |_| {}),
        ("folder-test-tiles-file-selected", Some(ViewMode::Tiles), |w| w.view.select_only(Some(3))),
        ("folder-test-tiles-selected-inactive", Some(ViewMode::Tiles), |w| {
            w.view.select_only(Some(3));
            w.set_active(false);
        }),
        ("folder-test-icons-selected", Some(ViewMode::Large), |w| w.view.select_only(Some(3))),
        ("folder-test-list-selected", Some(ViewMode::List), |w| w.view.select_only(Some(3))),
        ("folder-test-details-selected", Some(ViewMode::Details), |w| w.view.select_only(Some(3))),
    ];
    let mut out = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("private").join("probes").join("xp-folders").join("ours");
    let _ = std::fs::create_dir_all(&out);
    for (scene, mode, change) in scenes {
        let Some(xp) = whole(scene) else {
            println!("{scene}: no capture");
            continue;
        };
        let ours = match mode {
            None => computer_tiles(800, 600, change),
            Some(m) => survey_folder(800, 600, m, change),
        };
        let masks: Vec<Rect> = LAID.with(|l| {
            l.borrow()
                .iter()
                .enumerate()
                .map(|(k, &(cell, icon))| {
                    // The bitmap's tile whole in Tiles, else only the pictures (and in Details the
                    // bitmap's row: its date is the file's own on the survey's PC).
                    let r = match mode {
                        Some(ViewMode::Tiles) if k == 0 => cell,
                        Some(ViewMode::Details) if k == 0 => Rect::new(cell.x, cell.y, 600, cell.h),
                        _ => icon,
                    };
                    Rect::new(r.x, r.y + luna::TALLER, r.w, r.h)
                })
                .collect()
        });
        out.push(format!("views-{scene}.png"));
        write_png(&out, &ours);
        out.pop();
        let (n, d, m) = count(&ours, &xp, area, &masks);
        println!("{scene}: file area: {d} of {n} differ, at most {m}");
    }
}

/// Against the owner's XP, band by band (the captures' file area shows XP's task pane and Tiles,
/// not compared here). A hot capture has XP's pointer drawn in: reported apart.
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_folder_matches_the_owners_xp() {
    type Scene<'a> = (&'a str, fn(&mut FolderWindow), Option<Rect>);
    let scenes: [Scene; 8] = [
        ("folder-mycomputer", |_| {}, None),
        ("folder-menubar-hot-file", |w| w.bar.hot_title = Some(0), Some(Rect::new(20, 40, 14, 24))),
        ("folder-toolbar-hot-up", |w| w.bar.hot_tool = Some((Tool::Up, false)), Some(Rect::new(150, 70, 30, 46))),
        ("folder-toolbar-hot-search", |w| w.bar.hot_tool = Some((Tool::Search, false)), Some(Rect::new(180, 70, 40, 46))),
        ("folder-toolbar-hot-folders", |w| w.bar.hot_tool = Some((Tool::Folders, false)), Some(Rect::new(250, 70, 40, 46))),
        ("folder-toolbar-hot-views", |w| w.bar.hot_tool = Some((Tool::Views, false)), Some(Rect::new(330, 70, 60, 46))),
        ("folder-toolbar-pressed-folders", |w| w.bar.pressed_tool = Some(Tool::Folders), Some(Rect::new(250, 70, 40, 46))),
        ("folder-toolbar-hot-go", |w| w.bar.hot_go = true, Some(Rect::new(745, 98, 50, 18))),
    ];
    let mut out = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("private").join("probes").join("xp-folders").join("ours");
    let _ = std::fs::create_dir_all(&out);
    for (scene, change, pointer) in scenes {
        let Some(xp) = whole(scene) else {
            println!("{scene}: no capture");
            continue;
        };
        let ours = window(800, 600, change);
        out.push(format!("{scene}.png"));
        write_png(&out, &ours);
        out.pop();
        let masks: Vec<Rect> = pointer.into_iter().collect();
        let bands = [
            ("menu band", Rect::new(4, 30, 792, 22)),
            ("lines", Rect::new(4, 52, 792, 2)),
            ("toolbar", Rect::new(4, 54, 792, 38)),
            ("lines", Rect::new(4, 92, 792, 2)),
            ("address band", Rect::new(4, 94, 792, 22)),
        ];
        for (name, r) in bands {
            let (n, d, m) = count(&ours, &xp, r, &masks);
            println!("{scene}: {name}: {d} of {n} differ, at most {m}");
        }
        if let Some(p) = pointer {
            let (n, d, m) = count(&ours, &xp, p, &[]);
            println!("{scene}: under the pointer: {d} of {n} differ, at most {m}");
        }
    }
}

/// GitHub issue 15: a tile's dotted focus frame (after a key, the selection gone or still there)
/// never runs through the label's first column of letters: its left line stands one column left
/// of the first letter, its top and bottom lines alone cross the letters' columns.
#[test]
fn a_tiles_focus_frame_keeps_clear_of_the_letters() {
    use bevel_core::desktop_icons::Key;
    for (what, plain, focused) in [
        (
            "My Computer, focused only",
            computer_tiles(800, 600, |_| {}),
            computer_tiles(800, 600, |w| {
                w.view.select_only(Some(1));
                w.view.key(Key::Escape);
                w.view.select_only(None);
            }),
        ),
        (
            "a folder, focused only",
            survey_folder(800, 600, ViewMode::Tiles, |_| {}),
            survey_folder(800, 600, ViewMode::Tiles, |w| {
                w.view.select_only(Some(1));
                w.view.key(Key::Escape);
                w.view.select_only(None);
            }),
        ),
        (
            "a folder, focused and selected",
            survey_folder(800, 600, ViewMode::Tiles, |w| w.view.select_only(Some(1))),
            survey_folder(800, 600, ViewMode::Tiles, |w| {
                w.view.select_only(Some(1));
                w.view.key(Key::Escape);
            }),
        ),
    ] {
        let mut dots = Vec::new();
        for y in 0..plain.height {
            for x in 0..plain.width {
                if plain.get(x, y) != focused.get(x, y) {
                    dots.push((x, y));
                }
            }
        }
        assert!(!dots.is_empty(), "{what}: no focus frame");
        let (left, right) = (dots.iter().map(|d| d.0).min().unwrap(), dots.iter().map(|d| d.0).max().unwrap());
        let (top, bottom) = (dots.iter().map(|d| d.1).min().unwrap(), dots.iter().map(|d| d.1).max().unwrap());
        // The first column of letters (or of the selected box, which starts at the letters' pen as
        // XP's did): the leftmost pixel inside the frame that is not white.
        let ground = |x: i32, y: i32| plain.get(x, y) & 0xFF_FFFF == 0xFF_FFFF;
        let first = (left..=right).find(|&x| (top + 1..bottom).any(|y| !ground(x, y))).expect("letters inside the frame");
        assert_eq!(first, left + 1, "{what}: the frame's left line one column left of the letters");
        if what.ends_with("focused only") {
            let last = (left..=right).rev().find(|&x| (top + 1..bottom).any(|y| !ground(x, y))).unwrap();
            assert_eq!(last, right - 1, "{what}: one free column on the right too");
        }
        for &(x, y) in &dots {
            assert!(y == top || y == bottom || x == left || x == right, "{what}: a dot inside the frame at {x},{y}");
        }
    }
}
