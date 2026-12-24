//! The bar's own menus under the XP style (GitHub issue 104: they were the 2000 look's grey): XP's
//! white menus (`Theme::for_menu`) and XP's blue list of a grouped button's windows (`xp_list`). Their
//! golden pictures (`tests/golden/winxp-menu-*.png`, written only by the ignored
//! `write_xp_menu_goldens`), and the comparison with the owner's XP Reference PC (ignored: it needs the
//! private captures):
//!
//!     cargo test -p bevel-core --test xp_menus -- --ignored --nocapture xp_menus_match

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::bar_menu::{Arrange, BarMenu};
use bevel_core::desktop::{self, ItemKind, Words};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::paint::{self, Mark, Menu, MenuEntry, MenuLayout, MenuStyle};
use bevel_core::scale::Scale;
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{BarStyle, Era, Theme, WIN2000, WIN7, WIN95, WIN98, WINVISTA, WINXP};
use bevel_core::{bar_menu, quick_launch, start, status, volume, window_menu};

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

fn fonts() -> (Font, Font) {
    // (With the old Windows' own letter shapes, as the bar takes them: without them the tail of every
    // "y" stood a pixel off XP's, and off what the bar draws.)
    let face = |bold| bevel_core::text::stored("Tahoma", 11, bold).unwrap().with_period_glyphs();
    (face(false), face(true))
}

/// A menu as the bar draws it under the look of `theme` (`popup.rs`: the theme by `for_menu`).
fn drawn(theme: &Theme, menu: &Menu, style: MenuStyle) -> (Framebuffer, MenuLayout) {
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let theme = theme.for_menu(style);
    let layout = paint::layout_menu(theme, &f, menu, style, 570);
    let mut fb = Framebuffer::new(layout.width, layout.height, 0xFFFF_00FF);
    paint::paint_menu(&mut fb, theme, &f, menu, style, &layout);
    (fb, layout)
}

fn xp(menu: &Menu, style: MenuStyle) -> Framebuffer {
    drawn(&WINXP, menu, style).0
}

/// `menu` with entry `hover` under the pointer.
fn hot(menu: Menu, hover: usize) -> Menu {
    Menu { hover: Some(hover), ..menu }
}

/// A made-up program's picture.
fn picture(color: u32) -> Icon {
    let edge = |x: i32, y: i32| x == 0 || y == 0 || x == 15 || y == 15;
    Icon { width: 16, height: 16, pixels: (0..256).map(|k| if edge(k % 16, k / 16) { 0xFF00_0000 } else { color }).collect() }
}

/// Entry `index` of `parent` open beside it, as the bar places it (`start::place_cascade`).
fn with_submenu(parent: Menu, index: usize, sub: &Menu) -> Framebuffer {
    let (p, layout) = drawn(&WINXP, &hot(parent, index), MenuStyle::Popup);
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let screen = Rect::new(0, 0, 800, 600);
    let long = paint::Long::Columns { own_widths: false };
    let (l, x, y) = start::place_cascade(
        WINXP.for_menu(MenuStyle::Popup), &f, Era::Win2000, sub, MenuStyle::Popup, long, 0, Scale::ONE, screen,
        Rect::new(0, 0, p.width, p.height), layout.rects[index], false,
    );
    let s = xp(sub, MenuStyle::Popup);
    assert_eq!((s.width, s.height), (l.width, l.height));
    let mut out = Framebuffer::new(p.width.max(x + s.width), p.height.max(y + s.height), 0xFF80_8080);
    out.blit(&p, 0, 0);
    out.blit(&s, x, y);
    out
}

fn goldens() -> Vec<(&'static str, Framebuffer)> {
    let e = Era::Win2000;
    let state = window_menu::WindowState {
        minimized: false,
        maximized: false,
        resizable: true,
        has_minimize_box: true,
        has_maximize_box: true,
        closable: true,
    };
    let windows = Menu::new(vec![
        MenuEntry::item("Letter to the paper - Notepad", Some(picture(0xFF80_C0FF))),
        MenuEntry::item("Untitled - Notepad", Some(picture(0xFF80_C0FF))),
        MenuEntry::item("A list of everything there is to do before the end of the year, and then some - Notepad", Some(picture(0xFF80_C0FF))),
    ]);
    let bar = BarMenu::of(e, BarStyle::Xp);
    let after = BarMenu { undo: Some(Arrange::Stacked), desktop_shown: true, none_open: true, ..bar };
    let names = ["Address book", "Notes & letters"].map(String::from);
    let left_out = quick_launch::list_menu(vec![(names[0].clone(), Some(picture(0xFFFF_C040))), (names[1].clone(), Some(picture(0xFF60_C060)))], &names);
    vec![
        ("winxp-menu-bar", xp(&bar.menu(), MenuStyle::Popup)),
        ("winxp-menu-bar-after", xp(&after.menu(), MenuStyle::Popup)),
        ("winxp-menu-bar-clock-hot", xp(&hot(BarMenu { clock: true, ..bar }.menu(), 0), MenuStyle::Popup)),
        ("winxp-menu-bar-toolbars", with_submenu(bar.menu(), 0, &bar_menu::toolbars_menu_in(true, BarStyle::Xp))),
        ("winxp-menu-window", xp(&window_menu::menu(e, state), MenuStyle::Popup)),
        ("winxp-menu-window-hot", xp(&hot(window_menu::menu(e, state), 1), MenuStyle::Popup)),
        ("winxp-menu-group", xp(&window_menu::group_menu(), MenuStyle::Popup)),
        ("winxp-menu-speaker", xp(&volume::speaker_menu(false), MenuStyle::Popup)),
        ("winxp-menu-network", xp(&status::network_menu(e, false), MenuStyle::Popup)),
        ("winxp-menu-power", xp(&status::power_menu(e, false), MenuStyle::Popup)),
        ("winxp-menu-quick-launch-icon", xp(&quick_launch::icon_menu(true), MenuStyle::Popup)),
        ("winxp-menu-quick-launch-left-out", xp(&hot(left_out, 1), MenuStyle::Cascade)),
        ("winxp-menu-desktop", xp(&desktop::menu(Words::Xp, false), MenuStyle::Popup)),
        ("winxp-menu-desktop-arrange", with_submenu(desktop::menu(Words::Xp, false), 0, &desktop::arrange_menu(Words::Xp, true))),
        ("winxp-menu-desktop-icon", xp(&desktop::desktop_item_menu(e, &[ItemKind::File], false), MenuStyle::Popup)),
        ("winxp-menu-windows", xp(&windows, MenuStyle::XpList)),
        ("winxp-menu-windows-hot", xp(&hot(windows, 1), MenuStyle::XpList)),
    ]
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(format!("{name}.png"))
}

#[test]
fn xp_menu_golden_images_match() {
    for (name, image) in goldens() {
        let path = golden_path(name);
        assert!(path.exists(), "{name} missing; `cargo test -p bevel-core --test xp_menus -- --ignored write_xp_menu_goldens` writes it");
        let expected = read_png(&path);
        let differ = expected.pixels.iter().zip(&image.pixels).filter(|(a, b)| (*a ^ *b) & 0xFF_FFFF != 0).count();
        if (expected.width, expected.height) != (image.width, image.height) || differ > 0 {
            write_png(&path.with_extension("actual.png"), &image);
            panic!("{name}: {differ} pixels differ");
        }
    }
}

#[test]
#[ignore = "writes tests/golden/winxp-menu-*.png (only these); run it on request"]
fn write_xp_menu_goldens() {
    for (name, image) in goldens() {
        write_png(&golden_path(name), &image);
        println!("wrote {}", golden_path(name).display());
    }
}

/// No menu of the bar keeps the 2000 look's grey face under XP, and no other look's menu changes: 95,
/// 98, 2000, 7 and Vista draw with the very theme they had.
#[test]
fn only_xps_menus_change_their_dress() {
    let grey = WIN2000.colors.face;
    // (Two menus side by side show the made-up desktop between them.)
    for (name, image) in goldens().into_iter().filter(|(n, _)| !["winxp-menu-bar-toolbars", "winxp-menu-desktop-arrange"].contains(n)) {
        assert!(!image.pixels.contains(&grey), "{name} still has the 2000 look's face");
        assert_ne!(image.get(0, 0), WIN2000.colors.light, "{name}: no raised edge");
    }
    for theme in [&WIN95, &WIN98, &WIN2000, &WIN7, &WINVISTA] {
        for style in [MenuStyle::Popup, MenuStyle::Cascade, MenuStyle::Start, MenuStyle::SevenPopup] {
            assert!(std::ptr::eq(theme.for_menu(style), theme), "{} keeps its own", theme.slug);
        }
    }
    assert!(std::ptr::eq(WINXP.for_menu(MenuStyle::XpStart), &WINXP) || !WINXP.for_menu(MenuStyle::XpStart).popup.flat, "the Start menu is its own");
}

/// The bar takes every menu's theme by that rule (read in its source: its windows need a desktop):
/// where the classic kinds are laid out and painted, `for_menu` is asked, and a grouped button's list
/// is XP's.
#[test]
fn the_bar_asks_the_rule_for_every_menu() {
    let source = include_str!("../../platform/win/src/popup.rs");
    for call in ["start::layout_root(", "start::place_cascade("] {
        for rest in source.split(call).skip(1) {
            assert!(rest.starts_with("app.theme.for_menu("), "{call}{}", &rest[..40.min(rest.len())]);
        }
    }
    let render = source.split("bevel_core::xp4::record(|| paint::paint_menu(").nth(1).unwrap();
    assert!(render.starts_with("&mut fb, app.theme.for_menu(popup.style),"));
    assert!(source.contains("return MenuStyle::XpList;"));
}

/// (compared, differing, largest difference) of `ours` laid at (x, y) on `theirs`, `masks` left out.
fn count(ours: &Framebuffer, theirs: &Framebuffer, (x, y): (i32, i32), masks: &[Rect]) -> (u32, u32, u32) {
    let mut c = (0, 0, 0);
    for v in 0..ours.height {
        for u in 0..ours.width {
            if masks.iter().any(|m| m.contains(u, v)) {
                continue;
            }
            let (p, q) = (ours.get(u, v), theirs.get(x + u, y + v));
            let d = [16, 8, 0].iter().map(|&k| (((p >> k) & 0xFF) as i32 - ((q >> k) & 0xFF) as i32).unsigned_abs()).max().unwrap();
            c.0 += 1;
            if d > 0 && c.1 < 40 {
                println!("  at {u},{v}: ours {:06X}, XP's {:06X}", p & 0xFF_FFFF, q & 0xFF_FFFF);
            }
            c.1 += u32::from(d > 0);
            c.2 = c.2.max(d);
        }
    }
    c
}

/// XP's own menus, by XP's own words, against the captures: the taskbar's with Toolbars open, the
/// desktop's, and the list of nine windows (its little pictures and the pointer left out).
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_menus_match_the_owners_xp() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../private/reference/refs/vm");
    let capture = |name: &str| read_png(&dir.join(format!("winxp-truecolor-{name}.png")));
    let i = |t: &str| MenuEntry::item(t, None);
    let grey = |t: &str| MenuEntry { disabled: true, ..MenuEntry::item(t, None) };
    let taskbar = || {
        Menu::new(vec![
            MenuEntry::submenu("Toolbars", None),
            MenuEntry::separator(),
            i("Cascade Windows"),
            i("Tile Windows Horizontally"),
            i("Tile Windows Vertically"),
            i("Show the Desktop"),
            MenuEntry::separator(),
            i("Task Manager"),
            MenuEntry::separator(),
            MenuEntry { mark: Some(Mark::Check), ..i("Lock the Taskbar") },
            i("Properties"),
        ])
    };
    let toolbars = Menu::new(vec![i("Links"), i("Desktop"), i("Quick Launch"), MenuEntry::separator(), i("New Toolbar...")]);
    let desktop_menu = Menu::new(vec![
        MenuEntry::submenu("Arrange Icons By", None),
        i("Refresh"),
        MenuEntry::separator(),
        grey("Paste"),
        grey("Paste Shortcut"),
        MenuEntry::separator(),
        MenuEntry::submenu("New", None),
        MenuEntry::separator(),
        i("Properties"),
    ]);
    let nine = || Menu::new((0..9).map(|_| i("Untitled")).collect());
    let pictures: Vec<Rect> = (0..9).map(|k| Rect::new(10, 2 + 26 * k, 16, 22)).collect();
    // XP's pointer and its soft shadow, which falls a pixel above its tip and a few below it.
    let pointer = |x: i32, y: i32| Rect::new(x, y - 1, 20, 30);
    let mut hot_masks = pictures.clone();
    hot_masks.push(pointer(188 - 106, 424 - 336));
    let both = with_submenu(taskbar(), 0, &toolbars);
    // Beside the two menus the desktop and the submenu's soft shadow show, which also falls on five rows
    // of the first menu's own right edge (Bevel95 draws none, as in the folder windows).
    let beside = [Rect::new(165, 83, both.width - 165, both.height - 83), Rect::new(164, 83, 1, 5), pointer(528 - 485, 427 - 416)];
    let cases = [
        ("task-group-list", xp(&nine(), MenuStyle::XpList), (106, 336), pictures),
        ("task-group-list-hot", xp(&hot(nine(), 3), MenuStyle::XpList), (106, 336), hot_masks),
        ("display-desktop-menu", xp(&desktop_menu, MenuStyle::Popup), (300, 200), vec![pointer(-1, -1)]),
        ("taskbar-menu-toolbars", both, (485, 416), beside.to_vec()),
    ];
    let mut wrong = Vec::new();
    for (name, ours, at, masks) in cases {
        let (compared, differing, most) = count(&ours, &capture(name), at, &masks);
        println!("{name}: {}x{}, {differing} of {compared} pixels differ (by {most} at most)", ours.width, ours.height);
        if differing > 0 {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
