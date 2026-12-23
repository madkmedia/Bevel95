//! The Windows 7 folder dress. Hand-made paths and item records only.
use bevel_core::aero_controls::Glass;
use bevel_core::desktop_icons::{Item, Picture};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::folder::{
    FolderWindow, History, Part, Place, Tool,
    seven::{self, Destination, Hit},
};
use bevel_core::kit::{Form, Key, Mods};
use bevel_core::kit_corners;
use bevel_core::scale::Scale;
use bevel_core::text::{Fonts, segoe};
use bevel_core::theme::{Era, WIN7_DIALOGS};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

#[path = "seven_folder/navigation.rs"]
mod nav_tests;
#[path = "seven_folder/context.rs"]
mod context_tests;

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
        .map(|c| u32::from_be_bytes([c.get(3).copied().unwrap_or(255), c[0], c[1], c[2]]))
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn write_png(path: &Path, fb: &Framebuffer) {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| p.rotate_left(8).to_be_bytes()).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

const DIRECTORY: &str = r"D:\Home\Projects";
fn fonts() -> Fonts<'static> {
    Fonts { regular: segoe(12, false), bold: segoe(12, true) }
}
fn folder(basic: bool) -> FolderWindow {
    let mut glass = Framebuffer::new(800, 320, 0xffb9d1ea);
    for y in 0..320 {
        for x in 0..800 {
            let a = ((x + y) / 13) as u32;
            glass.set(x, y, 0xff5090bd + a * 0x00010100);
        }
    }
    let pic = Icon { width: 16, height: 16, pixels: vec![0; 256] };
    let mut f = FolderWindow::new(Era::Win2000, "Projects", pic.clone(), true, (800, 320));
    f.set_seven(
        Some(Glass { glass, at: (122, 74), screen: (1024, 768), basic, vista: false, active: true }),
        Place::Folder(DIRECTORY.into()),
    );
    f.show_place("Projects", pic.clone(), true, DIRECTORY, pic);
    f.apply_view_state(&f.view_state());
    f.set_history_ends(true, true);
    f.layout(&fonts());
    f.set_items(sample());
    f
}
fn sample() -> Vec<Item> {
    [
        ("Archive", true, "File folder"),
        ("Drawings", true, "File folder"),
        ("Autumn.jpg", false, "JPEG image"),
        ("Notes.txt", false, "Text Document"),
        ("Schedule.txt", false, "Text Document"),
    ]
    .into_iter()
    .map(|(name, folder, kind)| Item {
        id: format!(r"{DIRECTORY}\{name}"),
        name: name.into(),
        picture: if folder { Picture::Folder } else { Picture::Own(None) },
        folder,
        shortcut: false,
        type_name: kind.into(),
        size: 12345,
        modified: 133_180_704_000_000_000,
    })
    .collect()
}

fn paint(f: &FolderWindow, q: i32) -> Framebuffer {
    let scale = Scale::from_quarters(q);
    let (mut out, mut share) =
        kit_corners::sharp(f.size(), scale, true, f.frame_glass().unwrap(), |fb| f.paint(fb, &WIN7_DIALOGS, &fonts()));
    // Use the window's own region at 1x and the layered frame's alpha above
    // it. A solid test backdrop would otherwise be baked into the four tips.
    if q == 4 {
        for (y, left, right) in f.cut_rows() {
            for x in (0..left).chain(right..out.width) {
                share[(y * out.width + x) as usize] = 0;
            }
        }
    }
    for (p, a) in out.pixels.iter_mut().zip(share) {
        let a = u32::from(a);
        let straight = |c: u32| ((c * 255 + a / 2) / a.max(1)).min(255);
        *p = match a {
            0 => 0,
            255 => *p | 0xff00_0000,
            _ => a << 24 | straight((*p >> 16) & 255) << 16 | straight((*p >> 8) & 255) << 8 | straight(*p & 255),
        };
    }
    out
}
fn scenes(write: bool) {
    for basic in [true, false] {
        let mut f = folder(basic);
        f.resize((800, 516), false);
        for q in [4, 6, 8] {
            let name = format!("win7-folder-{}-{}.png", if basic { "basic" } else { "aero" }, 25 * q);
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(&name);
            let fb = paint(&f, q);
            if write {
                write_png(&path, &fb);
            } else {
                let mut expected = read_png(&path);
                // The first six window captures predate sorting. The only
                // addition to those scenes is the measured 7 x 4 mark.
                let heading = f.rect(Part::Header(0)).unwrap();
                let r = Scale::from_quarters(q).rect(Rect::new(heading.x + heading.w / 2 + 3, heading.y + 1, 7, 4));
                let mark = format!("win7-sort-{}.png", 25*q);
                let image = read_png(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(mark));
                assert_eq!((r.w, r.h), (image.width, image.height));
                for y in 0..r.h {
                    for x in 0..r.w { expected.set(r.x+x,r.y+y,image.get(x,y)); }
                }
                assert_eq!((fb.width, fb.height), (expected.width, expected.height));
                let diff = fb.pixels.iter().zip(expected.pixels).filter(|(a, b)| **a != *b).count();
                assert_eq!(diff, 0, "{name}");
            }
        }
    }
}
#[test]
#[ignore = "writes only the six Windows 7 Explorer golden pictures"]
fn write_seven_folders() {
    scenes(true);
}
#[test]
fn seven_folder_goldens() {
    scenes(false);
}

#[test]
fn seven_header_clicks_keep_ids_and_dividers_resize_live() {
    use bevel_core::{desktop_icons::Arrange, kit::Controller};
    let mut f = folder(true);
    let mut c = Controller::<Part>::default();
    f.view.select_only(Some(3));
    let ids = f.selected_ids();
    for (col, order) in [(0, (Arrange::Name,true)), (1,(Arrange::Date,true)), (1,(Arrange::Date,false)),
                         (2,(Arrange::Type,false)), (3,(Arrange::Size,true))] {
        let r = f.rect(Part::Header(col)).unwrap();
        assert_eq!(f.hit(r.x+10,r.y+9), Some(Part::Header(col)));
        c.mouse_down(&mut f,r.x+10,r.y+9);
        assert!(c.mouse_up(&mut f,r.x+10,r.y+9).contains(&Effect::Activate(Part::Header(col))));
        f.header_click(col);
        assert_eq!(f.view.sorted(),order);
        assert_eq!(f.selected_ids(),ids);
    }
    let r=f.rect(Part::Header(0)).unwrap();
    let edge=r.right();
    let divider=Part::Divider(0);
    assert_eq!(f.hit(edge,r.y+10),Some(divider));
    f.press(Some(divider),edge,r.y+10);
    assert!(f.drag(divider,0,0,edge-52,r.y+10));
    assert_eq!(f.view.columns[0],220);
    f.dropped(divider,edge-52,r.y+10);
    assert_eq!(f.view.columns[0],220);
    assert_eq!(f.hit(edge-32,r.y+10),Some(Part::Header(1)));
}

#[test]
fn new_folder_waits_for_its_id_and_opens_the_shared_editor_only_once() {
    let mut f = folder(false);
    let mut items = sample();
    let mut new = items[0].clone();
    new.name = "New folder (2)".into();
    new.id = format!(r"{DIRECTORY}\{}", new.name);
    f.seven_created(new.id.clone());
    f.set_items(items.clone());
    assert!(!f.view.rename_open());
    items.insert(0, new.clone());
    f.set_items(items.clone());
    assert_eq!(f.selected_ids(), [new.id.clone()]);
    assert_eq!(f.view.rename_text(), Some(new.name.clone()));
    let (edit, _) = f.view.rename_box(fonts().regular).unwrap();
    let frame = paint(&f, 4);
    assert_eq!(frame.get(edit.x,edit.y), 0xff000000);
    f.view.rename_paste("Plans");
    assert_eq!(f.view.rename_text().as_deref(), Some("Plans"));
    f.key(Key::Escape, Mods::default());
    f.set_items(items.clone());
    assert!(!f.view.rename_open());
    f.seven_created(new.id);
    f.seven_place(Place::Desktop);
    f.set_items(items);
    assert!(!f.view.rename_open());
}

#[test]
fn window_geometry_tracks_maximize_restore_and_inactive() {
    for basic in [true, false] {
        let mut f = folder(basic);
        assert_eq!(f.rect(Part::Tool(Tool::Back)), Some(Rect::new(10, 32, 27, 27)));
        assert_eq!(f.hit(49, 46), Some(Part::Tool(Tool::Forward)));
        assert_eq!(f.hit(774, 13), Some(Part::Close));
        assert_eq!(f.hit(40, 13), None);
        assert!(f.hit(200, 165) == Some(Part::List));
        f.set_active(false);
        assert!(!f.frame_glass().unwrap().active);
        let inactive = paint(&f, 4);
        f.set_active(true);
        assert_ne!(inactive.get(330, 12), paint(&f, 4).get(330, 12));
        f.resize((1024, 728), true);
        assert!(f.frame_glass().is_none() && f.cut_rows().is_empty());
        assert_eq!(f.hit(12, 35), Some(Part::Tool(Tool::Back)));
        assert_eq!(f.hit(1010, 9), Some(Part::Close));
        // The first paint after a larger resize can precede the glass worker.
        f.resize((1080, 780), false);
        let _ = paint(&f, 4);
        f.resize(seven::MIN, false);
        let _ = paint(&f, 4);
        assert_eq!(f.hit(20, 47), Some(Part::Tool(Tool::Back)));
    }
}

#[test]
fn aero_caption_keeps_the_marks_in_place_as_the_face_changes() {
    let base = paint(&folder(false), 4);
    // The two marks are each 12 columns wide on the Aero reference PC.
    for (part, x, y) in [(Part::Minimize, 699, 10), (Part::Maximize, 726, 5)] {
        let mut f = folder(false);
        let r = f.rect(part).unwrap();
        f.hover(r.x + 10, r.y + 8);
        let hot = paint(&f, 4);
        f.set_pressed(Some(part));
        let pressed = paint(&f, 4);
        for frame in [&base, &hot, &pressed] {
            for i in x + 1..x + 11 {
                assert_eq!(frame.get(i, y), 0xff535666);
            }
            for i in [x, x + 11] {
                assert_eq!(frame.get(i, y + 1), 0xff535666);
            }
        }
        // Even at the join the red button's opaque upper edge stays white.
        assert_eq!(hot.get(746, 1), base.get(746, 1));
        assert_ne!(hot.get(r.x + 5, 7), base.get(r.x + 5, 7));
        assert_ne!(pressed.get(r.x + 5, 7), hot.get(r.x + 5, 7));
    }
    // The face meets Maximize on the first column, with no white inset.
    let join = base.get(745, 6);
    assert!((join >> 16 & 255) > (join & 255));
}

#[test]
fn navigation_preserves_the_translucent_rim_and_recess_at_100_percent() {
    let frame = paint(&folder(true), 4);
    // Basic reference with both directions enabled. The rim of Back and
    // the glass between the buttons use ExplorerFrame's straight alpha.
    for (x, y, rgb) in [(23, 34, 0x4766a1u32), (37, 37, 0xa6bcd2), (37, 46, 0xaec5db), (37, 56, 0xc6d9ed)] {
        let actual = frame.get(x, y);
        for (a, b) in actual.to_le_bytes()[..3].iter().zip(rgb.to_le_bytes()) {
            assert!(a.abs_diff(b) <= 2, "at {x},{y} got {actual:08x}");
        }
    }
}

#[test]
fn address_and_search_keep_the_three_bevel_bands_and_the_gap() {
    let f = folder(true);
    let small = paint(&f, 4);
    let double = paint(&f, 8);
    // Basic at 800 px wide, halfway down the straight sides.
    for (x, rgb) in [(542, 0x6e747b), (543, 0xd7e5f3), (548, 0xd7e5f3), (549, 0x6e747b)] {
        assert_eq!(small.get(x, 45) & 0xffffff, rgb);
    }
    for (fb, scale) in [(&small, 1), (&double, 2)] {
        for x in 544 * scale..548 * scale {
            assert_eq!(fb.get(x, 45 * scale) & 0xffffff, 0xb9d1ea);
        }
        for x in [543, 548] {
            assert_ne!(fb.get(x * scale, 45 * scale) & 0xffffff, 0xb9d1ea);
        }
    }
    for x in [325, 620] {
        for y in 34..37 {
            for offset in 0..2 {
                assert_eq!(double.get(x * 2, y * 2 + offset), small.get(x, y));
            }
        }
    }
}

#[test]
fn explorer_uses_native_letters_in_the_bar_fields_tree_and_columns() {
    use bevel_core::kit_letters;
    let mut f = folder(false);
    f.resize((800, 516), false);
    let mut fb = Framebuffer::new(800, 516, 0);
    let (_, lines) = kit_letters::record(true, || f.paint(&mut fb, &WIN7_DIALOGS, &fonts()));
    for name in [
        "Organize", "Include in library", "Share with", "New folder", "Search Projects", "Projects",
        "Favorites", "Libraries", "Network", "Date modified", "Type", "1/13/2023 8:00 AM", "File folder", "Notes.txt",
    ] {
        let line = lines.iter().find(|op| op.text == name).unwrap_or_else(|| panic!("missing {name}"));
        for q in 4..=16 {
            let (sheet, factor, _) = kit_letters::laid(line, Scale::from_quarters(q));
            assert_eq!(sheet.name.contains("Italic"), name == "Search Projects");
            assert_eq!(sheet.em_pixels(), 3 * q);
            assert_eq!(factor, 1.0, "{name} at {q}/4");
        }
    }
}

/// 2026-12-20 (the person: in the Details list some dates crisp, some soft): every line of letters the
/// Explorer draws (the pane's entries, the command bar, the breadcrumb's parts, the headers, the
/// search prompt, every cell of a list with many dates and sizes) is the sheet of the final size at
/// its own size at 1.25, 1.5, 2 and 3: none made smaller or larger; a cut line ends in "...".
#[test]
fn no_line_of_the_explorer_is_resampled_at_any_size() {
    use bevel_core::kit_letters;
    let mut f = folder(false);
    f.resize((800, 516), false);
    let items: Vec<Item> = (0..30)
        .map(|i| Item {
            id: format!(r"{DIRECTORY}\Report {i:02}.txt"),
            name: format!("Report {i:02}{}.txt", if i % 7 == 3 { " with a name much too long for its column" } else { "" }),
            picture: Picture::Own(None),
            folder: i % 5 == 0,
            shortcut: false,
            type_name: if i % 5 == 0 { "File folder".into() } else { "Text Document".into() },
            size: [0, 17, 999, 1_500, 123_456, 3_456_789, 1_073_741_824][i % 7],
            modified: 133_180_704_000_000_000 + i as u64 * 9_876_543_210_123,
        })
        .collect();
    f.set_items(items);
    f.layout(&fonts());
    let mut fb = Framebuffer::new(800, 516, 0);
    let (_, lines) = kit_letters::record(true, || f.paint(&mut fb, &WIN7_DIALOGS, &fonts()));
    let words: Vec<_> = lines.iter().filter(|op| !op.text.is_empty() && op.field.is_none() && op.picture.is_none() && op.focus.is_none()).collect();
    assert!(words.len() > 60, "{}", words.len());
    let mut cut = 0;
    for q in [5, 6, 8, 12] {
        for op in &words {
            let (sheet, factor, _, shown) = kit_letters::laid_text(op, Scale::from_quarters(q));
            assert_eq!((sheet.em_pixels(), factor), (3 * q, 1.0), "{:?} at {q}/4", op.text);
            if shown != op.text.as_str() {
                assert!(shown.ends_with("..."), "{:?} at {q}/4: {shown:?}", op.text);
                // (the columns are measured at the final sizes: a date or a size is never cut)
                assert!(!(op.text.contains('/') || op.text.ends_with(" KB") || op.text == "Date modified"), "{:?} at {q}/4 cut to {shown:?}", op.text);
                cut += 1;
            }
        }
    }
    assert!(cut > 0, "the long names are cut at the final size");
}

#[test]
fn narrow_windows_clip_the_navigation_row_at_the_frame() {
    for basic in [true, false] {
        let mut f = folder(basic);
        assert_eq!(seven::MIN, (161, 243));
        // Match the half pixel at 150% for odd logical widths as well.
        f.resize((801, 243), false);
        let odd = paint(&f, 6);
        f.resize((800, 243), false);
        let wide = [4, 6, 8].map(|q| paint(&f, q));
        for (w, search) in [(161, None), (300, None), (400, Some(313)), (435, Some(313)), (480, Some(317)), (620, Some(369))] {
            f.resize((w, 243), false);
            assert_eq!(f.rect(Part::Seven(Hit::Search)).map(|r| r.x - 8), search);
            assert_eq!(f.hit(w - 6, 44), None);
            for (q, normal) in [4, 6, 8].into_iter().zip(&wide) {
                let normal = if w % 2 == 1 && q == 6 { &odd } else { normal };
                let b = paint(&f, q);
                // Compare the same scan lines. The frame has a vertical gradient.
                if basic {
                    // At fractional scale the width changes filter rounding by one level.
                    let tolerance = u8::from(q == 6);
                    for y in 34 * q / 4..58 * q / 4 {
                        for dx in 1..=2 * q {
                            let a = b.get(b.width - dx, y);
                            let c = normal.get(normal.width - dx, y);
                            for (a, c) in a.to_le_bytes().into_iter().zip(c.to_le_bytes()) {
                                assert!(a.abs_diff(c) <= tolerance, "width {w}, scale {q}/4 at {dx} from right, y {y}");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn current_folder_search_handles_new_snapshots_and_restores_the_right_ids() {
    let mut f = folder(false);
    f.press(f.hit(592, 45), 592, 45);
    f.typed('T');
    f.typed('x');
    f.typed('T');
    assert_eq!(f.view.items.len(), 2);
    let kept = f.view.items[0].id.clone();
    f.view.select(0, true);
    let mut items = sample();
    items.retain(|i| i.id == kept || i.folder);
    f.set_items(items);
    assert_eq!(f.view.items.len(), 1);
    f.key(Key::Escape, Mods::default());
    assert_eq!(f.view.items.len(), 3);
    assert_eq!(f.view.items[f.view.selection()[0]].id, kept);
    assert!(!f.has_caret());
}
#[test]
fn typed_places_breadcrumb_children_and_history_keep_their_destinations() {
    let mut f = folder(false);
    let home = Place::Folder(r"D:\Home".into());
    let now = Place::Folder(DIRECTORY.into());
    let mut h = History::new(home.clone());
    h.go(now.clone());
    f.press(f.hit(450, 45), 450, 45);
    assert!(f.field.focused);
    f.typed('a');
    f.key(Key::Escape, Mods::default());
    assert!(!f.field.focused);
    assert_eq!(f.field.text, DIRECTORY);
    f.seven_destination(Hit::History, &h);
    assert!(matches!(f.seven_destination(Hit::Row(1), &h), Some(Destination::Back(1))));
    f.seven_destination(Hit::Children(2), &h);
    assert_eq!(f.seven_waiting(), Some(r"D:\Home"));
    f.seven_children("other", vec![]);
    assert_eq!(f.seven_waiting(), Some(r"D:\Home"));
    f.seven_children(r"D:\Home", vec![("Projects".into(), now.clone())]);
    assert!(matches!(f.seven_destination(Hit::Row(0),&h),Some(Destination::Place(p)) if p==now));
    f.seven_typed(home.clone());
    f.seven_destination(Hit::Typed, &h);
    assert!(matches!(f.seven_destination(Hit::Row(0),&h),Some(Destination::Place(p)) if p==home));
}

/// GitHub issue 101: F4 (its list of typed places open or empty), a click on the address or Ctrl+L,
/// a name typed, Enter: the window is asked to go there by the first Enter, the typed name in the field.
#[test]
fn enter_goes_to_the_typed_address_also_with_the_list_open() {
    let h = History::new(Place::Folder(DIRECTORY.into()));
    for earlier in [None, Some(Place::Folder(r"D:\Home".into()))] {
        for how in ["F4", "click", "Ctrl+L"] {
            let mut f = folder(false);
            if let Some(p) = earlier.clone() {
                f.seven_typed(p);
            }
            match how {
                "F4" => {
                    assert_eq!(f.key(Key::F4, Mods::default()), Some(vec![Effect::Activate(Part::Seven(Hit::Typed))]));
                    f.seven_destination(Hit::Typed, &h);
                }
                "click" => {
                    f.press(f.hit(450, 45), 450, 45);
                }
                _ => {
                    f.key(Key::Other(0x4c), Mods { ctrl: true, shift: false });
                }
            }
            for c in "Downloads".chars() {
                f.typed(c);
            }
            assert_eq!(f.field.text, "Downloads", "{how}");
            assert_eq!(f.key(Key::Enter, Mods::default()), Some(vec![Effect::Activate(Part::Go)]), "{how}, earlier places: {earlier:?}");
        }
    }
}

use bevel_core::desktop::DesktopCommand as D;
use bevel_core::folder::{
    Command,
    seven::commands::{Button as B, TITLES, menus as commands, picker},
};
use bevel_core::kit::{Effect, Press};

fn menu_rows(f: &FolderWindow, b: B) -> Vec<commands::Row> {
    f.seven_commands(b, &f.menu_state(false))
}

#[test]
fn command_positions_follow_the_selection_and_overflow_at_small_sizes() {
    let mut f = folder(true);
    assert_eq!(f.command_rect(B::Organize), Some(Rect::new(11, 68, 91, 24)));
    assert_eq!(f.command_rect(B::NewFolder), Some(Rect::new(333, 68, 88, 24)));
    assert_eq!(f.command_rect(B::Help), Some(Rect::new(755, 68, 28, 24)));
    assert_eq!(f.command_rect(B::View), Some(Rect::new(664, 68, 26, 24)));
    assert_eq!(f.hit(690, 75), Some(B::Arrow.part()));
    assert_eq!(f.hit(107, 77), None);
    assert_eq!(f.hit(725, 77), None);
    let new = f.hit(350, 76);
    assert_eq!(f.press(new, 350, 76), Press::Hold(B::NewFolder.part()));
    assert_eq!(B::NewFolder.action(), Some(Command::Shared(D::NewFolder)));
    assert_eq!(
        f.key(Key::Other(0x4e), Mods { ctrl: true, shift: true }),
        Some(vec![Effect::Activate(Part::Command(Command::Shared(D::NewFolder)))])
    );
    f.view.select_only(Some(0));
    assert_eq!(f.hit(110, 76), Some(B::Open.part()));
    assert_eq!(f.command_rect(B::NewFolder).unwrap().x, 412);
    f.view.select_only(Some(3));
    assert_eq!(f.command_rect(B::NewFolder).unwrap().x, 280);
    f.view.select_only(None);
    for w in [161, 224, 300, 400, 480, 540, 800] {
        f.resize((w, 243), false);
        let mut last = 8;
        for b in [B::Organize, B::Include, B::Share, B::NewFolder, B::More, B::View, B::Arrow, B::Preview, B::Help] {
            if let Some(r) = f.command_rect(b) {
                assert!(r.x >= last && r.right() <= w - 8, "{b:?} at {w}");
                last = r.right();
            }
        }
        let rows = menu_rows(&f, B::More);
        let new_in_overflow =
            rows.iter().any(|r| r.action(None) == Some(commands::Action::Run(Command::Shared(D::NewFolder))));
        assert_eq!(new_in_overflow, f.command_rect(B::NewFolder).is_none());
        if w == 161 {
            assert_eq!(f.hit(20, 76), Some(B::More.part()));
            assert!(rows.iter().any(|r| r.action(None) == Some(commands::Action::Views)));
        }
    }
    f.seven_place(Place::MyComputer);
    assert!(f.command_rect(B::NewFolder).is_none());
    assert!(f.command_rect(B::System).is_some());
    f.resize((1024, 728), true);
    assert_eq!(f.command_rect(B::Organize).unwrap().y, 60);
}

#[test]
fn command_buttons_wait_for_release_on_the_same_items_in_the_same_place() {
    let mut f = folder(false);
    let open = B::Open.part();
    f.view.select_only(Some(0));
    assert_eq!(f.press(f.hit(110, 76), 110, 76), Press::Hold(open));
    f.view.select_only(Some(1));
    assert_eq!(f.hit(110, 76), Some(open));
    assert!(f.release(open).is_empty());
    assert_eq!(f.press(Some(open), 110, 76), Press::Hold(open));
    assert_eq!(f.release(open), vec![Effect::Activate(open)]);
    assert!(f.release(open).is_empty());
    let new = B::NewFolder.part();
    assert_eq!(f.press(Some(new), 420, 76), Press::Hold(new));
    f.seven_place(Place::Folder(r"D:\Home".into()));
    assert!(f.release(new).is_empty());
    f.seven_place(Place::RecycleBin);
    let restore = B::Restore.part();
    assert_eq!(f.press(Some(restore), 320, 76), Press::Hold(restore));
    f.view.select_only(Some(0));
    assert!(f.release(restore).is_empty());
}

#[test]
fn alt_temporarily_moves_the_list_and_esc_returns_it() {
    let mut f = folder(false);
    let before = f.view.cell(0);
    f.menu_key();
    assert_eq!(f.view.cell(0).y, before.y + 21);
    assert_eq!(f.hit(19, 77), Some(B::Title(0).part()));
    for (i, ch) in ['f', 'e', 'v', 't', 'h'].into_iter().enumerate() {
        assert_eq!(f.access(ch), vec![Effect::Activate(B::Title(i).part())]);
        assert_eq!(f.view.cell(0).y, before.y + 21);
        assert!(!menu_rows(&f, B::Title(i)).is_empty());
    }
    f.key(Key::Right, Mods::default());
    assert_eq!(f.key(Key::Down, Mods::default()), Some(vec![Effect::Activate(B::Title(0).part())]));
    f.key(Key::Escape, Mods::default());
    assert_eq!(f.view.cell(0), before);
    f.menu_key();
    assert_eq!(f.press(Some(Part::List), before.x + 4, before.y + 3), Press::Done);
    assert!(!f.seven_bar_visible());
    assert!(f.view.selection().is_empty());
    f.seven_pin_menu();
    f.menu_key();
    f.key(Key::Escape, Mods::default());
    assert!(f.seven_menu_pinned());
    assert_eq!(f.view.cell(0).y, before.y + 21);
    f.seven_pin_menu();
    assert_eq!(f.view.cell(0), before);
    f.menu_key();
    f.set_active(false);
    assert!(!f.seven_bar_visible());
}

#[test]
fn menu_actions_use_the_folder_commands_and_require_the_original_items() {
    let mut f = folder(false);
    let rows = menu_rows(&f, B::Organize);
    let small = commands::popup(&rows, false);
    let large = commands::popup(&rows, true);
    assert_eq!(small.entries[0].icon.as_ref().unwrap().width, 16);
    assert_eq!(large.entries[0].icon.as_ref().unwrap().width, 64);
    let popup = |m| bevel_core::seven::popup::layout(m, bevel_core::seven::Dpi::P100);
    assert_eq!(popup(&small), popup(&large));
    let metrics = popup(&large);
    let big = bevel_core::seven4::popup::upscale_popup(
        &large, &metrics, bevel_core::seven::Dpi::P100, Scale::from_quarters(16), Default::default(),
    );
    let mut bare = large.clone();
    for line in &mut bare.entries { line.icon = None; }
    let plain = bevel_core::seven4::popup::upscale_popup(
        &bare, &metrics, bevel_core::seven::Dpi::P100, Scale::from_quarters(16), Default::default(),
    );
    let mut pixels = 0;
    for (i, (a, b)) in big.pixels.iter().zip(&plain.pixels).enumerate() {
        if a != b {
            pixels += 1;
            assert!((i as i32 % big.width) < 4 * 30, "a menu icon touched the label");
        }
    }
    assert!(pixels > 0);
    assert_eq!(rows[0].action(None), None);
    assert_eq!(rows[2].action(None), None);
    assert_eq!(rows[8].action(Some(0)), Some(commands::Action::PinMenu));
    assert_eq!(rows[8].action(Some(2)), None);
    assert_eq!(rows[14].action(None), Some(commands::Action::Run(Command::FolderProperties)));
    f.view.select_only(Some(3));
    let held = f.selected_ids();
    let rows = menu_rows(&f, B::Organize);
    for (i, c) in [(0, D::Cut), (1, D::Copy), (11, D::Delete), (12, D::Rename), (14, D::ItemProperties)] {
        let cmd = Command::Shared(c);
        assert_eq!(rows[i].action(None), Some(commands::Action::Run(cmd)));
        assert!(!cmd.runs_after_menu(|| false));
    }
    let file = menu_rows(&f, B::Title(0));
    assert!(file.iter().any(|r| r.action(Some(0)) == Some(commands::Action::Run(Command::Shared(D::NewFolder)))));
    f.set_items(sample().into_iter().filter(|i| !held.contains(&i.id)).collect());
    assert!(!Command::Shared(D::Delete).runs_after_menu(|| f.view.select_ids(&held)));
    assert!(Command::SelectAll.runs_after_menu(|| false));
    for i in 0..TITLES.len() {
        for row in menu_rows(&f, B::Title(i)) {
            assert_ne!(row.action(None), Some(commands::Action::Run(Command::FolderOptions)));
        }
    }
}

/// The review of 5d7b955 (2026-12-20): while a list of the navigation row is open (the history
/// arrow's), a press on the command bar only closes the list (the 2026-12-16 rule: no button acts
/// while a list is open); the next press acts.
#[test]
fn a_press_on_the_command_bar_while_a_list_is_open_only_closes_it() {
    let mut f = folder(false);
    let mut h = History::new(Place::Folder(r"D:\Home".into()));
    h.go(Place::Folder(DIRECTORY.into()));
    for button in [B::NewFolder, B::Organize] {
        f.seven_destination(Hit::History, &h);
        assert!(f.seven_destination(Hit::Row(1), &h).is_some(), "the list is open");
        f.seven_destination(Hit::History, &h);
        let r = f.command_rect(button).unwrap();
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        assert_eq!(f.hit(x, y), Some(button.part()), "{button:?} not under the open list");
        assert_eq!(f.press(Some(button.part()), x, y), Press::Done, "{button:?}: only the list closes");
        assert!(f.release(button.part()).is_empty() || button.action().is_none(), "{button:?}: nothing armed");
        assert!(f.seven_destination(Hit::Row(1), &h).is_none(), "the list closed");
        let again = f.press(Some(button.part()), x, y);
        assert!(matches!(again, Press::Hold(_) | Press::Act(_)), "{button:?}: the next press acts ({again:?})");
    }
}

/// The review of 5d7b955: with the menu bar's title in focus (Alt released), only a letter's or a
/// digit's key is an access key; F5 (0x74, "t"), F7 (0x76, "v") and the number pad's 5, 6 and 8
/// (0x65 "e", 0x66 "f", 0x68 "h") open nothing.
#[test]
fn only_letters_and_digits_are_access_keys_of_the_menu_bar() {
    let mut f = folder(false);
    f.menu_key();
    assert!(f.seven_bar_visible());
    for vk in [0x74u16, 0x76, 0x65, 0x66, 0x68] {
        assert_eq!(f.key(Key::Other(vk), Mods::default()), Some(Vec::new()), "{vk:#x} opened a menu");
        assert!(f.seven_bar_visible());
    }
    assert_eq!(f.key(Key::Other(0x56), Mods::default()), Some(vec![Effect::Activate(B::Title(2).part())]), "V: View");
}

/// The review of 5d7b955: File's Properties with nothing selected is greyed, as on the Windows 7
/// Reference PC (`private\refs\vm\win7\explorer\command-empty-menu.png`; Organize's Properties is
/// the folder's then); with a selection, the items'.
#[test]
fn files_properties_is_greyed_with_nothing_selected() {
    let mut f = folder(false);
    let run = |c| Some(commands::Action::Run(c));
    let file = menu_rows(&f, B::Title(0));
    assert!(!file.iter().any(|r| r.action(None) == run(Command::FolderProperties) || r.action(None) == run(Command::Shared(D::ItemProperties))));
    f.view.select_only(Some(3));
    let file = menu_rows(&f, B::Title(0));
    assert!(file.iter().any(|r| r.action(None) == run(Command::Shared(D::ItemProperties))));
}

/// The command bar's buttons hot and pressed, the window narrow (the overflow chevron), and the
/// Organize, File and view menus, at sizes 1, 1.25, 1.5, 2 and 3: painted without a panic, every
/// menu inside its picture. With `SEVEN_REVIEW_OUT` set each picture is written there to be looked at
/// (the review of 5d7b955).
#[test]
fn the_command_bar_and_its_menus_paint_at_every_size() {
    use bevel_core::seven::{Dpi, popup};
    let out = std::env::var_os("SEVEN_REVIEW_OUT").map(PathBuf::from);
    let sizes: &[i32] = if out.is_some() { &[4, 5, 6, 8, 12] } else { &[5, 8] };
    for basic in [false, true] {
        let dress = if basic { "basic" } else { "aero" };
        for &q in sizes {
            let s = Scale::from_quarters(q);
            for (tag, width, hot, pressed) in [
                ("bar", 800, Some(B::Organize), None),
                ("pressed", 800, None, Some(B::NewFolder)),
                ("view-hot", 800, Some(B::Arrow), None),
                ("narrow", 300, Some(B::More), None),
            ] {
                let mut f = folder(basic);
                f.resize((width, 320), false);
                f.layout(&fonts());
                if let Some(r) = hot.and_then(|b| f.command_rect(b)) {
                    f.hover(r.x + r.w / 2, r.y + r.h / 2);
                }
                f.set_pressed(pressed.map(B::part));
                let big = paint(&f, q);
                assert!(big.width >= s.len(width) - 1, "{dress} {tag} {q}");
                if let Some(dir) = &out {
                    write_png(&dir.join(format!("cmd-{dress}-{q}-{tag}.png")), &big);
                }
            }
            if basic {
                continue;
            }
            let f = folder(false);
            for (name, b) in [("organize", B::Organize), ("file", B::Title(0)), ("edit", B::Title(1)), ("viewmenu", B::Title(2))] {
                let rows = menu_rows(&f, b);
                let menu = commands::popup(&rows, q > 4);
                let l = popup::layout(&menu, Dpi::P100);
                let pic = if q > 4 {
                    bevel_core::seven4::popup::upscale_popup(&menu, &l, Dpi::P100, s, Default::default())
                } else {
                    let mut fb = Framebuffer::new(l.width, l.height, 0);
                    popup::paint(&mut fb, &menu, &l, Dpi::P100);
                    fb
                };
                assert_eq!((pic.width, pic.height), (s.len(l.width), s.len(l.height)), "{name} {q}");
                if let Some(dir) = &out {
                    write_png(&dir.join(format!("menu-{name}-{q}.png")), &pic);
                }
            }
            let pic = picker::picture(&picker::menu(), &picker::layout(), s);
            if let Some(dir) = &out {
                write_png(&dir.join(format!("menu-picker-{q}.png")), &pic);
            }
        }
    }
}

#[test]
fn seven_large_icons_use_the_grid_for_paint_hit_and_rename() {
    use bevel_core::desktop_icons::ViewMode;
    let mut f = folder(true);
    f.view.select_only(Some(1));
    let ids = f.selected_ids();
    f.set_view_mode(ViewMode::Large);
    let first = f.view.icon_rect(0);
    assert_eq!((first.w,first.h),(96,96));
    assert_eq!(f.view.icon_rect(4).x-first.x,4*122);
    assert_eq!(f.view.hit(segoe(12,false),first.x+10,first.y+22),Some(0));
    assert_eq!(f.view.hit(segoe(12,false),first.x+112,first.y+22),None);
    assert_eq!(f.selected_ids(),ids);
    for q in [4,6,8,16] {
        let pic=paint(&f,q);
        let scale=Scale::from_quarters(q);
        assert_ne!(pic.get(scale.at(first.x+48),scale.at(first.y+48)),0xfffcfcfc);
        if let Some(out)=std::env::var_os("SEVEN_VIEWS_OUT") {
            write_png(&Path::new(&out).join(format!("large-{q}.png")),&pic);
        }
    }
    f.set_view_mode(ViewMode::Details);
    assert_eq!(f.selected_ids(),ids);
}

/// The review of 2026-12-20: a re-sort while a name box is open keeps the box on the same item (by
/// what it is, never by its place in the list); the order keeps the folders together, first while
/// ascending; the selection and focus follow their items.
#[test]
fn a_re_sort_keeps_the_rename_box_selection_and_focus_on_their_items() {
    let mut f = folder(true);
    let id = |f: &FolderWindow, i: usize| f.view.items[i].id.clone();
    let schedule = f.view.items.iter().position(|i| i.name == "Schedule.txt").unwrap();
    f.view.select_only(Some(schedule));
    let focus_id = id(&f, schedule);
    assert!(f.begin_rename(schedule));
    f.header_click(0); // Name, the other way round
    let now = f.view.renaming().expect("the box stays open");
    assert_eq!(id(&f, now), focus_id, "the box is on the same item after the re-sort");
    assert_eq!(f.selected_ids(), vec![focus_id.clone()]);
    f.view.cancel();
    for col in [0, 1, 2, 3] {
        for _ in 0..2 {
            f.header_click(col);
            let folders: Vec<bool> = f.view.items.iter().map(|i| i.folder).collect();
            let first_file = folders.iter().position(|&d| !d).unwrap_or(folders.len());
            let last_folder = folders.iter().rposition(|&d| d).unwrap_or(0);
            assert!(
                folders[..first_file].iter().all(|&d| d) || folders[last_folder + 1..].iter().all(|&d| !d),
                "column {col}: folders kept together: {folders:?}"
            );
            assert_eq!(f.selected_ids(), vec![focus_id.clone()], "column {col}: the selection follows its item");
        }
    }
}

/// The live try of 2026-12-20: Large Icons scrolled so that a row stands half out of the list laid
/// that row's pictures and names at the list picture's own places in the window, over the caption,
/// the command bar and the pane. Scrolled or not, everything outside the list is the same.
#[test]
fn large_icons_scrolled_draw_nothing_outside_the_list() {
    use bevel_core::desktop_icons::ViewMode;
    use bevel_core::kit::Form;
    let mut f = folder(false);
    let more: Vec<Item> = (0..30)
        .map(|i| Item {
            id: format!(r"{DIRECTORY}\Bevel95 test item {i:02}.txt"),
            name: format!("Bevel95 test item {i:02}.txt"),
            picture: Picture::Own(None),
            folder: false,
            shortcut: false,
            type_name: "Text Document".into(),
            size: 1,
            modified: 133_180_704_000_000_000,
        })
        .collect();
    f.set_items(sample().into_iter().chain(more).collect());
    f.set_view_mode(ViewMode::Large);
    for q in [6, 8] {
        let still = paint(&f, q);
        f.wheel(-1);
        let after = paint(&f, q);
        f.wheel(1);
        assert!(still.pixels != after.pixels, "the wheel scrolled the list at {q}/4");
        // Above the list (caption, navigation row, command bar) and left of it (the pane).
        let list = Scale::from_quarters(q).rect(f.rect(Part::List).unwrap());
        let mut outside = 0;
        for y in 0..still.height {
            for x in 0..still.width {
                if (y < list.y || x < list.x) && still.get(x, y) != after.get(x, y) {
                    outside += 1;
                }
            }
        }
        assert_eq!(outside, 0, "pixels above or left of the list changed at {q}/4");
    }
}

fn computer(basic:bool)->FolderWindow {
    use bevel_core::{desktop_art::Art,folder::{art::DriveKind,Space}};
    let mut f=folder(basic);
    let icon=Icon {width:16,height:16,pixels:vec![0;256]};
    f.show_place("Computer",icon.clone(),false,"Computer",icon);
    f.seven_place(Place::MyComputer);
    f.apply_view_state(&f.view_state());
    let mut items=sample();
    items.truncate(3);
    for (item,(letter,kind,name)) in items.iter_mut().zip([
        ('A',DriveKind::Floppy,"Floppy Disk Drive (A:)"),
        ('C',DriveKind::Fixed,"Windows (C:)"),
        ('D',DriveKind::CdRom,"CD Drive (D:)"),
    ]) {
        item.id=format!("{letter}:\\");
        item.name=name.into();
        item.folder=false;
        item.picture=Picture::Art(Art::Drive(kind));
    }
    f.spaces.insert("C:\\".into(),Space {free:17_640*1024*1024,capacity:25_550*1024*1024});
    f.set_items(items);
    f
}

#[test]
fn seven_computer_groups_drives_without_changing_their_targets() {
    use bevel_core::desktop_icons::ViewMode;
    let mut f=computer(true);
    assert_eq!(f.view_mode(),ViewMode::Tiles);
    let c=f.view.cell(1);
    assert_eq!((c.w,c.h),(250,52));
    assert_eq!(f.view.icon_rect(1).w,48);
    assert_eq!(f.view.cell(0).y-c.y,83);
    assert_eq!(f.view.cell(2).x-c.x,254);
    assert_eq!(f.view.hit(segoe(12,false),c.x+189,c.y+20),Some(1));
    f.view.select_only(Some(1));
    for q in [4,6,8,16] {
        let pic=paint(&f,q);
        if q==4 {
            assert_eq!(pic.get(c.x+56,c.y+25),0xff2b9fc3);
            assert_eq!(pic.get(c.x+170,c.y+25),0xfffbfbfb);
        }
        if let Some(out)=std::env::var_os("SEVEN_VIEWS_OUT"){
            write_png(&Path::new(&out).join(format!("computer-{q}.png")),&pic);
        }
    }
    f.set_view_mode(ViewMode::Details);
    f.set_view_mode(ViewMode::Tiles);
    assert_eq!(f.selected_ids(),vec!["C:\\"]);
}

fn view_scenes(write:bool) {
    use bevel_core::desktop_icons::ViewMode;
    let dir=Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    for (basic,dress) in [(true,"basic"),(false,"aero")] {
        let mut files=folder(basic);
        files.set_view_mode(ViewMode::Large);
        files.view.select_only(Some(1));
        let mut drives=computer(basic);
        drives.view.select_only(Some(1));
        for (kind,form) in [("large",&files),("computer",&drives)] {
            for q in [4,6,8] {
                let name=format!("win7-folder-{kind}-{dress}-{}.png",25*q);
                let path=dir.join(&name);
                let pic=paint(form,q);
                if write {
                    write_png(&path,&pic);
                } else {
                    let expected=read_png(&path);
                    assert_eq!((pic.width,pic.height),(expected.width,expected.height));
                    assert!(pic.pixels==expected.pixels,"{name}");
                }
            }
        }
    }
}

#[test]
#[ignore = "writes only the Windows 7 Large Icons and Computer sample windows"]
fn write_seven_view_scenes() {view_scenes(true);}

#[test]
fn seven_view_goldens() {view_scenes(false);}

#[test]
fn seven_requests_only_visible_personal_files_at_the_screen_size() {
    use bevel_core::desktop_icons::ViewMode;
    use bevel_core::folder::seven::pictures::Ready;
    fn ask(owner:usize,side:i32,items:&[(usize,&Item)])->Ready {
        assert_eq!(owner,7);
        assert_eq!(items.len(),1);
        assert_eq!(items[0].1.id,r"D:\Home\Tool.exe");
        let icon=Icon{width:side,height:side,pixels:vec![0xffcc1188;(side*side) as usize]};
        [(items[0].0,std::sync::Arc::new(icon))].into()
    }
    let mut f=folder(true);
    let mut items=sample();
    items[2].name="Tool.exe".into();
    items[3].name="Notes".into();
    items[4].name="Schedule".into();
    items[2].id=r"D:\Home\Tool.exe".into();
    f.set_items(items);
    for q in [6,8,16] {
        let scale=Scale::from_quarters(q);
        f.seven_picture_reader(7,scale,ask);
        for mode in [ViewMode::Details,ViewMode::Large] {
            f.set_view_mode(mode);
            let i=f.view.index_of(r"D:\Home\Tool.exe").unwrap();
            let r=if mode==ViewMode::Large {f.view.icon_rect(i)} else {
                let c=f.view.cell(i);
                Rect::new(c.x+3,c.y+1,16,16)
            };
            let pic=paint(&f,q);
            let box_at=scale.rect(r);
            for x in [box_at.x,box_at.right()-1] {
                assert_eq!(pic.get(x,box_at.y+1),0xffcc1188,"{mode:?} at {q}/4");
            }
        }
    }
}

#[test]
fn the_view_picker_only_offers_layouts_that_have_a_seven_renderer() {
    let m = picker::menu();
    let l = picker::layout();
    assert_eq!((l.width, l.height, m.entries.len()), (172, 265, 8));
    let f = folder(false);
    let view = menu_rows(&f, B::Title(2));
    for (i, e) in m.entries.iter().enumerate() {
        assert_eq!(!e.disabled, matches!(i, picker::LARGE | picker::DETAILS));
        assert_eq!(view[i + 2].action(None), picker::mode(i).map(|m| commands::Action::Run(Command::View(m))));
    }
    assert!(l.rects[picker::DETAILS].contains(17, picker::thumb_y()));
    for q in [4, 6, 8, 13, 16] {
        let s = Scale::from_quarters(q);
        let pic = picker::picture(&m, &l, s);
        assert_eq!((pic.width, pic.height), (s.len(172), s.len(265)));
    }
}
