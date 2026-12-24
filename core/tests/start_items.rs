//! The right-click menu on an item of the Start menu (GitHub issue 95; `bevel_core::start_item`): each
//! look's menu over its own open Start menu at sizes 1 and 2, and the Rename window. The golden
//! pictures are `tests/golden/start-item-*.png`, written only by the ignored `write_start_item_goldens`;
//! the comparison with the owner's Reference PCs is ignored too: it needs the private captures.
//!
//!     cargo test -p bevel-core --test start_items -- --ignored --nocapture the_menus_match_the_owners_pcs

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::kit::Form;
use bevel_core::paint::{self, Long, Menu, MenuEntry, MenuStyle};
use bevel_core::scale::Scale;
use bevel_core::seven::Dpi;
use bevel_core::seven4::bar::Letters;
use bevel_core::start_item::rename::RenameItem;
use bevel_core::start_item::{self, Kind, Look, Works};
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{Era, Theme, VISTA_DIALOGS, WIN2000, WIN7, WIN7_DIALOGS, WIN98, WINVISTA, WINXP, WINXP_DIALOGS};
use bevel_core::{icons, seven, seven_start, seven4, start, vista4, xp_start, xp4};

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

fn theme(look: Look) -> (&'static Theme, Era) {
    match look {
        Look::Win98 => (&WIN98, Era::Win98),
        Look::Win2000 => (&WIN2000, Era::Win2000),
        Look::Xp => (&WINXP, Era::Win2000),
        Look::Vista => (&WINVISTA, Era::Win2000),
        Look::Seven => (&WIN7, Era::Win2000),
    }
}

/// The look's letters as the bar takes them.
fn faces(look: Look) -> (Font, Font) {
    let t = theme(look).0;
    let face = |bold| bevel_core::text::stored(t.font_face, t.font_px, bold).unwrap().with_period_glyphs();
    (face(false), face(true))
}

/// The item menu `menu` as the bar draws it in `look` at `scale` (`popup::render`, `popup_from_masters`).
fn drawn(look: Look, menu: &Menu, scale: Scale) -> Framebuffer {
    let (regular, bold) = faces(look);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let (theme, era) = theme(look);
    if matches!(look, Look::Vista | Look::Seven) {
        let menu = Menu { vista: look == Look::Vista, seven_dpi: Some(Dpi::P100), ..menu.clone() };
        let layout = seven::popup::layout(&menu, Dpi::P100);
        let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
        let ((), rec) = seven4::popup::record(|| seven::popup::paint(&mut fb, &menu, &layout, Dpi::P100));
        if scale == Scale::ONE {
            return fb;
        }
        return seven4::popup::upscale(&rec.unwrap(), scale, Letters::Smooth, &[]).0;
    }
    let screen = Rect::new(0, 0, 1024, 768);
    let theme = theme.for_menu(MenuStyle::Popup);
    let layout = start::layout_root(theme, &fonts, era, menu, MenuStyle::Popup, Long::Columns { own_widths: false }, 0, Scale::ONE, screen);
    let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
    paint::paint_menu(&mut fb, theme, &fonts, menu, MenuStyle::Popup, &layout);
    scale.enlarge(&fb)
}

fn picture(color: u32) -> Icon {
    let edge = |x: i32, y: i32| x == 0 || y == 0 || x == 15 || y == 15;
    Icon { width: 16, height: 16, pixels: (0..256).map(|k| if edge(k % 16, k / 16) { 0xFF00_0000 } else { color }).collect() }
}

fn large(color: u32) -> Icon {
    let edge = |x: i32, y: i32| x == 0 || y == 0 || x == 31 || y == 31;
    Icon { width: 32, height: 32, pixels: (0..1024).map(|k| if edge(k % 32, k / 32) { 0xFF00_0000 } else { color }).collect() }
}

const DESKTOP: u32 = 0xFF3A_6EA5;
const PROGRAMS: [(&str, u32); 4] =
    [("Address Book", 0xFFFF_C040), ("Letters", 0xFF60_C060), ("Notes & Lists", 0xFF80_C0FF), ("Picture Viewer", 0xFFE0_8080)];

/// The look's open Start menu (98, 2000: its Programs menu) with an item lit, and that item's box in
/// screen pixels: `folder`, a folder of it (Vista, 7: All Programs opened in place).
fn under(look: Look, folder: bool, scale: Scale) -> (Framebuffer, Rect) {
    let (regular, bold) = faces(look);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let (theme, era) = theme(look);
    let large_rows: Vec<(String, Option<Icon>)> = PROGRAMS.iter().map(|(n, c)| (n.to_string(), Some(large(*c)))).collect();
    let list = || {
        use seven::menu::{List, ListRow};
        let row = |name: &str, icon: Icon, folder: bool, at: usize| ListRow {
            name: name.into(),
            icon: Some(icon),
            depth: 0,
            folder,
            path: if folder { vec![at] } else { Vec::new() },
            item: (!folder).then_some(at),
        };
        let mut rows: Vec<ListRow> = PROGRAMS.iter().enumerate().map(|(i, (n, c))| row(n, picture(*c), false, i)).collect();
        rows.extend(["Accessories", "Games"].iter().enumerate().map(|(i, n)| row(n, seven4::icons::programs_folder(16), true, i)));
        List { rows, top: 0, open: Vec::new() }
    };
    match look {
        Look::Win98 | Look::Win2000 => {
            let mut entries: Vec<MenuEntry> = ["Accessories", "Games"].iter().map(|n| MenuEntry::submenu(n, Some(icons::program_group(era)))).collect();
            entries.extend(PROGRAMS.iter().map(|(n, c)| MenuEntry::item(&n.replace('&', "&&"), Some(picture(*c)))));
            let mut menu = Menu::new(entries);
            let i = if folder { 1 } else { 3 };
            menu.hover = Some(i);
            let long = start::long_rule(era, start::LongKind::Programs, false);
            let layout = paint::layout_long_menu(theme, &fonts, &menu, MenuStyle::Cascade, 768, long, 0);
            let mut fb = Framebuffer::new(layout.width, layout.height, DESKTOP);
            paint::paint_menu(&mut fb, theme, &fonts, &menu, MenuStyle::Cascade, &layout);
            (scale.enlarge(&fb), scale.rect(layout.rects[i]))
        }
        Look::Xp => {
            let mut menu = xp_start::menu("User", &large_rows[..1], &large_rows[1..]);
            let i = (0..menu.entries.len())
                .find(|&i| xp_start::item_at(&menu, i) == Some(if folder { xp_start::Item::Right(xp_start::Right::MyDocuments) } else { xp_start::Item::Often(1) }))
                .unwrap();
            menu.hover = Some(i);
            let layout = xp_start::layout(&menu);
            let back = Framebuffer::new(layout.width, layout.height, DESKTOP);
            let mut fb = back.clone();
            let ((), ops) = xp4::record(|| xp_start::paint(&mut fb, &fonts, &menu, &layout));
            (if scale == Scale::ONE { fb } else { xp4::upscale_on(&fb, &back, &ops, scale) }, scale.rect(layout.rects[i]))
        }
        Look::Vista | Look::Seven => {
            let mut menu = if look == Look::Vista { seven_start::vista_menu("User", &large_rows, 569, false) } else { seven_start::menu("User", &large_rows, 560, Dpi::P100) };
            let i = if folder {
                seven_start::open_list(&mut menu, list());
                5
            } else {
                1
            };
            menu.hover = Some(i);
            let layout = seven_start::layout(&menu);
            let size = (layout.width, layout.height);
            let mut fb = Framebuffer::new(size.0, size.1, DESKTOP);
            let paint = |fb: &mut Framebuffer| paint::paint_menu(fb, theme, &fonts, &menu, MenuStyle::SevenStart, &layout);
            if scale == Scale::ONE {
                paint(&mut fb);
                return (fb, layout.rects[i]);
            }
            let (big, shares) = if look == Look::Vista {
                let ((), rec) = vista4::menu::record(|| paint(&mut fb));
                vista4::menu::upscale(&rec.unwrap(), scale, Letters::Smooth, size, &[])
            } else {
                let ((), rec) = seven4::menu::record(|| paint(&mut fb));
                seven4::menu::upscale(&rec.unwrap(), scale, Letters::Smooth, size, &[], None)
            };
            (bevel_core::kit_corners::over(&big, &shares, DESKTOP), scale.rect(layout.rects[i]))
        }
    }
}

/// What works on a program of the person's own Start Menu folder; on a folder there.
fn works(folder: bool) -> Works {
    Works {
        file: true,
        copy: true,
        own_folder: true,
        deletable: true,
        renamable: true,
        admin: true,
        location: true,
        pinned: (!folder).then_some(false),
        yours: true,
        all_users: false,
        properties: true,
    }
}

/// The item's menu over the open Start menu, its corner at a pointer on the item, its first entry lit.
fn scene(look: Look, folder: bool, size: i32) -> Framebuffer {
    let scale = Scale::whole(size);
    let (base, item) = under(look, folder, scale);
    let kind = match (look, folder) {
        (Look::Xp, true) => Kind::Documents,
        (_, true) => Kind::Folder { open: false },
        (Look::Win98 | Look::Win2000, false) => Kind::Program,
        (_, false) => Kind::Often,
    };
    let mut menu = start_item::menu(look, kind, &works(folder));
    menu.hover = Some(0);
    menu.show_keys = look == Look::Win98;
    let on = drawn(look, &menu, scale);
    let (x, y) = (item.x + 60 * size, item.y + item.h / 2);
    let mut out = Framebuffer::new(base.width.max(x + on.width + 10), base.height.max(y + on.height + 10), DESKTOP);
    out.blit(&base, 0, 0);
    out.blit(&on, x, y);
    out
}

/// The Rename window in `look` at size 1, its access keys underlined.
fn rename_scene(look: Look) -> Framebuffer {
    use bevel_core::aero_controls::{Glass, dressed};
    use bevel_core::luna;
    use bevel_core::seven::framed::SevenFramed;
    let vista = look == Look::Vista;
    let glass = matches!(look, Look::Vista | Look::Seven).then(|| Glass {
        glass: Framebuffer::new(1, 1, 0xFF6F_8DB4),
        at: (100, 100),
        screen: (1920, 1080),
        basic: vista,
        active: true,
        vista,
    });
    let theme: &Theme = match look {
        Look::Xp => &WINXP_DIALOGS,
        Look::Vista => &VISTA_DIALOGS,
        Look::Seven => &WIN7_DIALOGS,
        _ => &WIN2000,
    };
    let (regular, bold) = if glass.is_some() {
        (bevel_core::text::tahoma_cleartype(false).clone(), bevel_core::text::tahoma_cleartype(true).clone())
    } else {
        faces(look)
    };
    let fonts = Fonts { regular: &regular, bold: &bold };
    let mut w = SevenFramed::new(RenameItem::new("Internet Explorer", true), glass);
    w.layout(&fonts);
    w.blink(false);
    let (width, height) = w.size();
    let mut fb = Framebuffer::new(width, height, 0xFF00_0000);
    if look != Look::Xp {
        dressed(vista, || w.paint(&mut fb, theme, &fonts));
        return fb;
    }
    let ((), records) = luna::record(|| w.paint(&mut fb, theme, &fonts));
    let rec = luna::window_frame(records, (width, height)).unwrap();
    let mut out = Framebuffer::new(width, height + rec.taller(), 0xFF00_0000);
    out.blit(&fb, 0, rec.taller());
    luna::paint(&mut out, &rec, None, &regular);
    out
}

fn slug(look: Look) -> &'static str {
    match look {
        Look::Win98 => "win98",
        Look::Win2000 => "win2000",
        Look::Xp => "winxp",
        Look::Vista => "vista",
        Look::Seven => "win7",
    }
}

fn goldens() -> Vec<(String, Framebuffer)> {
    let mut out = Vec::new();
    for look in Look::ALL {
        for size in [1, 2] {
            out.push((format!("start-item-{}-{size}", slug(look)), scene(look, false, size)));
            out.push((format!("start-item-{}-folder-{size}", slug(look)), scene(look, true, size)));
        }
        if look != Look::Win98 {
            out.push((format!("start-item-{}-rename", slug(look)), rename_scene(look)));
        }
    }
    out
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(format!("{name}.png"))
}

#[test]
fn start_item_golden_images_match() {
    for (name, image) in goldens() {
        let path = golden_path(&name);
        assert!(path.exists(), "{name} missing; `cargo test -p bevel-core --test start_items -- --ignored write_start_item_goldens` writes it");
        let expected = read_png(&path);
        let differ = expected.pixels.iter().zip(&image.pixels).filter(|(a, b)| (*a ^ *b) & 0xFF_FFFF != 0).count();
        if (expected.width, expected.height) != (image.width, image.height) || differ > 0 {
            write_png(&path.with_extension("actual.png"), &image);
            panic!("{name}: {differ} pixels differ");
        }
    }
}

#[test]
#[ignore = "writes tests/golden/start-item-*.png (only these); run it on request"]
fn write_start_item_goldens() {
    for (name, image) in goldens() {
        write_png(&golden_path(&name), &image);
        println!("wrote {}", golden_path(&name).display());
    }
}

/// Where the menu goes: for a key, by the item (the 2000 and XP PCs), never off the room.
#[test]
fn the_menu_opens_by_the_item_for_a_key() {
    let room = Rect::new(0, 0, 800, 570);
    let menu = Rect::new(251, 338, 135, 85);
    let entry = Rect::new(253, 341, 131, 20);
    assert_eq!(start_item::place_by_key(menu, entry, false, true, (124, 160), Scale::ONE, room), (255, 361));
    let program = Rect::new(253, 381, 131, 20);
    assert_eq!(start_item::place_by_key(menu, program, false, false, (120, 194), Scale::ONE, room), (385, 207));
    for (w, h) in [(120, 194), (300, 560), (780, 569)] {
        for row in [false, true] {
            for folder in [false, true] {
                let (x, y) = start_item::place_by_key(menu, Rect::new(700, 500, 90, 20), row, folder, (w, h), Scale::whole(2), room);
                assert!(x >= 0 && y >= 0 && x + w <= room.right() && y + h <= room.bottom(), "{w}x{h} at {x},{y}");
            }
        }
    }
}

// ---- against the owner's Reference PCs ----

/// `ours` laid on `theirs` where the fewest pixels differ, looked for up to `reach` round `at`: (place,
/// pixels compared, pixels differing), `masks` (in `ours`) left out.
fn best(ours: &Framebuffer, theirs: &Framebuffer, at: (i32, i32), reach: i32, masks: &[Rect]) -> ((i32, i32), u32, u32) {
    let count = |x: i32, y: i32| {
        let mut c = (0, 0);
        for v in 0..ours.height {
            for u in 0..ours.width {
                if !masks.iter().any(|m| m.contains(u, v)) {
                    c.0 += 1;
                    c.1 += u32::from((ours.get(u, v) ^ theirs.get(x + u, y + v)) & 0xFF_FFFF != 0);
                }
            }
        }
        c
    };
    let mut best = ((0, 0), 0, u32::MAX);
    for y in at.1 - reach..=at.1 + reach {
        for x in at.0 - reach..=at.0 + reach {
            if x >= 0 && y >= 0 && x + ours.width <= theirs.width && y + ours.height <= theirs.height {
                let (n, d) = count(x, y);
                if d < best.2 {
                    best = ((x, y), n, d);
                }
            }
        }
    }
    best
}

/// A menu of a PC's own words: "-" a line, a "»" at the end a submenu, a "*" at the front the bold
/// default.
fn theirs(words: &[&str], keys: bool) -> Menu {
    let entry = |w: &&str| match *w {
        "-" => MenuEntry::separator(),
        w if w.ends_with('»') => MenuEntry::submenu(w.trim_end_matches('»'), None),
        w => MenuEntry { bold: w.starts_with('*'), ..MenuEntry::item(w.trim_start_matches('*'), None) },
    };
    Menu { explorer_bold: true, show_keys: keys, ..Menu::new(words.iter().map(entry).collect()) }
}

/// Each PC's own menus, by their own words, in Bevel95's dress of that look, and the Rename windows of
/// 2000 and XP. The pointer is masked, and in Vista's and 7's menus the picture beside an entry (the
/// shield: Bevel95 draws none).
#[test]
#[ignore = "needs the private captures of the owner's Reference PCs"]
fn the_menus_match_the_owners_pcs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../private");
    let old = |name: &str| read_png(&root.join("reference/refs/vm").join(format!("{name}.png")));
    let new = |pc: &str, name: &str| read_png(&root.join("refs/vm").join(pc).join("start-item-menu-20261224").join(format!("{name}.png")));
    let program_98 = ["*&Open", "&Quick View", "-", "Send &To»", "-", "Cu&t", "&Copy", "-", "Create &Shortcut", "&Delete", "-", "P&roperties"];
    let folder_98 = ["*&Open", "&Explore", "&Find...", "-", "Send &To»", "-", "Cu&t", "&Copy", "-", "Create &Shortcut", "&Delete", "-", "P&roperties"];
    let program_2000 =
        ["*&Open", "-", "Se&nd To»", "-", "Cu&t", "&Copy", "-", "Create &Shortcut", "&Delete", "Rena&me", "-", "Sort &by Name", "P&roperties"];
    let both_2000 =
        ["*&Open", "O&pen All Users", "&Explore", "E&xplore All Users", "-", "&Delete", "Rena&me", "-", "Sort &by Name", "P&roperties"];
    let program_xp = [
        "*&Open", "Run &as...", "P&in to Start menu", "-", "Se&nd To»", "-", "Cu&t", "&Copy", "-", "Create &Shortcut", "&Delete", "Rena&me", "-",
        "Sort &by Name", "P&roperties",
    ];
    let often_xp =
        ["*&Open", "Run &as...", "P&in to Start menu", "-", "Se&nd To»", "-", "&Copy", "-", "Remove &from This List", "Rena&me", "-", "P&roperties"];
    let program_vista = [
        "*Open", "Run as administrator", "Open file location", "Pin to Start Menu", "Add to Quick Launch", "-", "Send To»", "-", "Cut", "Copy", "-",
        "Delete", "Rename", "-", "Properties",
    ];
    let folder_vista =
        ["*Expand", "-", "Open", "Open All Users", "Explore", "Explore All Users", "-", "Delete", "Rename", "-", "Properties"];
    let often_7 =
        ["*Open", "Run as administrator", "-", "Pin to Taskbar", "Pin to Start Menu", "-", "Remove from this list", "-", "Properties"];
    let program_7 = [
        "*Open", "Run as administrator", "Open file location", "Unpin from Taskbar", "Pin to Start Menu", "-", "Restore previous versions", "-",
        "Send to»", "-", "Cut", "Copy", "-", "Delete", "Rename", "-", "Properties",
    ];
    let folder_7 = ["*Expand", "-", "Open", "Open all users", "Explore", "Explore all users", "-", "Delete", "Rename", "-", "Properties"];
    // (the pointer at the menu's corner; for a menu flipped upward at its foot)
    let corner = Rect::new(0, 0, 20, 30);
    let foot = |menu: &Framebuffer| Rect::new(0, menu.height - 4, 14, 4);
    let gutter = |menu: &Framebuffer| Rect::new(3, 3, 27, menu.height - 6);
    type Case<'a> = (&'a str, Look, Menu, Framebuffer, (i32, i32), bool);
    let cases: Vec<Case> = vec![
        ("98 a program", Look::Win98, theirs(&program_98, true), old("win98-truecolor-startdrag-800x600-accessories-notepad-right-click-menu"), (341, 286), true),
        ("98 a folder", Look::Win98, theirs(&folder_98, true), old("win98-truecolor-startdrag-800x600-programs-startup-folder-right-click-menu"), (230, 365), false),
        ("2000 a program", Look::Win2000, theirs(&program_2000, false), old("win2000-truecolor-startdrag-640x480-programs-internetexplorer-right-click-menu"), (330, 275), false),
        ("2000 a folder in both, by key", Look::Win2000, theirs(&both_2000, true), new("win2000", "folder-startup-keyboard"), (253, 381), false),
        ("XP a program", Look::Xp, theirs(&program_xp, false), new("winxp", "all-internetexplorer"), (215, 147), true),
        ("XP a program, by key", Look::Xp, theirs(&program_xp, true), new("winxp", "all-mediaplayer-keyboard"), (362, 249), false),
        ("XP a folder", Look::Xp, theirs(&["*Open", "Explore", "-", "Delete", "Rename", "-", "Sort by Name", "Properties"], false), new("winxp", "all-folder-games"), (205, 330), false),
        ("XP often used", Look::Xp, theirs(&often_xp, false), new("winxp", "often-mediaplayer"), (80, 311), false),
        ("Vista a program", Look::Vista, theirs(&program_vista, false), new("vista", "all-mediaplayer"), (100, 193), false),
        ("Vista a folder in both", Look::Vista, theirs(&folder_vista, false), new("vista", "all-folder-startup"), (70, 364), false),
        ("7 often used", Look::Seven, theirs(&often_7, false), new("win7", "recent-calculator"), (90, 356), false),
        ("7 a program", Look::Seven, theirs(&program_7, false), new("win7", "all-internetexplorer"), (90, 310), false),
        ("7 a folder in both", Look::Seven, theirs(&folder_7, false), new("win7", "all-folder-startup"), (70, 519), false),
    ];
    let mut wrong = Vec::new();
    for (name, look, menu, shot, at, flipped) in cases {
        let ours = drawn(look, &menu, Scale::ONE);
        let mut masks = vec![if flipped { foot(&ours) } else { corner }];
        if name.contains("by key") {
            masks.clear();
        }
        let mut letters = Vec::new();
        if matches!(look, Look::Vista | Look::Seven) {
            masks.push(gutter(&ours));
            // (the stored letters are Windows 7's under a white ground: their shades on the menu's F0
            // face are known to differ by up to 52 levels; Vista's bold is a little wider)
            let l = seven::popup::layout(&Menu { vista: look == Look::Vista, ..menu.clone() }, Dpi::P100);
            letters.extend(l.rects.iter().filter(|r| r.h > 8).map(|r| Rect::new(34, r.y, r.right() - 34 - 22, r.h)));
            masks.extend(letters.iter().copied());
        }
        let (place, compared, differ) = best(&ours, &shot, at, 6, &masks);
        println!("{name}: {}x{} at {place:?}, {differ} of {compared} pixels differ", ours.width, ours.height);
        if !letters.is_empty() {
            let in_letters = |u: i32, v: i32| letters.iter().any(|m| m.contains(u, v));
            let (n, d) = (0..ours.height)
                .flat_map(|v| (0..ours.width).map(move |u| (u, v)))
                .filter(|&(u, v)| in_letters(u, v))
                .fold((0, 0), |c, (u, v)| (c.0 + 1, c.1 + u32::from((ours.get(u, v) ^ shot.get(place.0 + u, place.1 + v)) & 0xFF_FFFF != 0)));
            println!("   its letters: {d} of {n} pixels differ (ClearType's shades; reported, as `seven_pc` does)");
        }
        differences(&ours, &shot, place, &masks);
        if differ > 0 {
            wrong.push(name);
            let dir = root.join("probes/start-item-menu");
            write_png(&dir.join(format!("ours-{}.png", name.replace([' ', ','], "-"))), &ours);
        }
    }
    for (name, look, shot, at) in [
        ("2000's Rename", Look::Win2000, new("win2000", "internetexplorer-rename"), (268, 454)),
        ("XP's Rename", Look::Xp, new("winxp", "all-internetexplorer-rename"), (230, 441)),
    ] {
        let ours = rename_scene(look);
        // (XP's round corners show what is behind)
        let corners = if look == Look::Xp { vec![Rect::new(0, 0, 8, 8), Rect::new(ours.width - 8, 0, 8, 8)] } else { Vec::new() };
        let (place, compared, differ) = best(&ours, &shot, at, 3, &corners);
        println!("{name}: {}x{} at {place:?}, {differ} of {compared} pixels differ", ours.width, ours.height);
        // (XP's caption letters, the shared frame's: one level in a few pixels, as in every XP window)
        if differences(&ours, &shot, place, &corners) > u32::from(look == Look::Xp) {
            wrong.push(name);
            write_png(&root.join("probes/start-item-menu").join(format!("ours-rename-{}.png", slug(look))), &ours);
        }
    }
    assert!(wrong.is_empty(), "with differences: {wrong:?}");
}

/// Prints where `ours` at `place` differs from `theirs`: each row's first and last column, how many
/// pixels, by how much at most. Returns the largest difference.
fn differences(ours: &Framebuffer, theirs: &Framebuffer, place: (i32, i32), masks: &[Rect]) -> u32 {
    let mut largest = 0;
    for v in 0..ours.height {
        let (mut span, mut n, mut most) = (None, 0, 0);
        for u in (0..ours.width).filter(|&u| !masks.iter().any(|m| m.contains(u, v))) {
            let (p, q) = (ours.get(u, v), theirs.get(place.0 + u, place.1 + v));
            let d = [16, 8, 0].iter().map(|&k| (((p >> k) & 0xFF) as i32 - ((q >> k) & 0xFF) as i32).unsigned_abs()).max().unwrap();
            if d > 0 {
                span = Some((span.map_or(u, |s: (i32, i32)| s.0), u));
                (n, most) = (n + 1, most.max(d));
            }
        }
        if let Some((first, last)) = span {
            println!("   row {v}: columns {first} to {last}, {n} pixels, by {most} at most");
        }
        largest = largest.max(most);
    }
    largest
}
