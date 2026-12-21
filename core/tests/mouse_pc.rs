//! Mouse Properties with a fixed sample, without consulting Windows' settings.
//! Write only these pictures with
//! cargo test -p bevel-core --test mouse_pc -- --ignored write_mouse_goldens

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::kit::{Controller, Form, Key, Mods};
use bevel_core::luna;
use bevel_core::mouse::{MouseWindow, Page, Part, system::Values};
use bevel_core::scale::Scale;
use bevel_core::system_pointers::{Set, default_scheme};
use bevel_core::text::{Fonts, stored};
use bevel_core::theme::{Theme, WIN95, WIN98, WIN2000, WINXP_DIALOGS};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

// Screen positions matter to the dotted focus rectangle.
const LOOKS: [(Set, &Theme, (i32, i32)); 4] = [
    (Set::Win95, &WIN95, (44, 44)),
    (Set::Win98, &WIN98, (0, 0)),
    (Set::Win2000, &WIN2000, (110, 110)),
    (Set::WinXp, &WINXP_DIALOGS, (44, 58)),
];

fn dy(set: Set) -> i32 {
    if set == Set::WinXp { luna::TALLER } else { 0 }
}

fn sample(set: Set, page: Page, origin: (i32, i32), fonts: &Fonts) -> MouseWindow {
    let mut window = MouseWindow::new(set, Values::default(), default_scheme(set), fonts);
    window.set_screen(origin.0, origin.1 + dy(set));
    window.select(page);
    window.show_keys();
    window.layout(fonts);
    window
}

/// Match the kit host, including XP's taller frame and its artwork above 1x.
fn picture(window: &MouseWindow, theme: &Theme, fonts: &Fonts, scale: Scale) -> Framebuffer {
    let (w, h) = window.size();
    let mut client = Framebuffer::new(w, h, 0);
    if !theme.colors.luna {
        window.paint(&mut client, theme, fonts);
        return scale.enlarge(&client);
    }
    let factor = scale.whole_number().unwrap_or(1);
    let ((((), records), icons), parts) = luna::parts(scale.quarters() > 4, || {
        luna::with_icons(factor, || luna::record(|| window.paint(&mut client, theme, fonts)))
    });
    let frame = luna::window_frame(records, (w, h)).expect("XP dialog");
    let offset = frame.taller();
    let mut framed = Framebuffer::new(w, h + offset, 0);
    framed.blit(&client, 0, offset);
    let mut ops: Vec<_> = parts.into_iter().map(|op| op.moved(0, offset)).collect();
    let (border, caption) = luna::with_icons(factor, || luna::paint(&mut framed, &frame, None, fonts.regular));
    ops.extend(border);
    let mut out = scale.enlarge(&framed);
    luna::lay_masters(&mut out, &framed, &ops, scale);
    luna::lay_icons(&mut out, &icons, factor, (0, offset));
    luna::lay_icons(&mut out, &caption, factor, (0, 0));
    out
}

fn scenes(mut visit: impl FnMut(&Path, &Framebuffer)) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let pages = [(Page::Buttons, "buttons"), (Page::Pointers, "pointers"), (Page::Motion, "motion")];
    for (set, theme, origin) in LOOKS {
        let regular = stored(theme.font_face, theme.font_px, false).unwrap();
        let bold = stored(theme.font_face, theme.font_px, true).unwrap();
        let fonts = Fonts { regular: &regular, bold: &bold };
        for (page, name) in pages {
            let at = if set == Set::Win98 && page == Page::Motion { (22, 22) } else { origin };
            let window = sample(set, page, at, &fonts);
            let name = if set == Set::WinXp && page == Page::Motion { "pointer-options" } else { name };
            for q in [4, 6, 8] {
                let path = root.join(format!("{}-mouse-{name}-{}.png", theme.slug, q * 25));
                visit(&path, &picture(&window, theme, &fonts, Scale::from_quarters(q)));
            }
        }
    }
}

fn rgb(image: &Framebuffer) -> Vec<u8> {
    image.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect()
}

fn read(path: &Path) -> (i32, i32, Vec<u8>) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    let pixels = match info.color_type {
        png::ColorType::Rgb => pixels,
        png::ColorType::Rgba => pixels.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect(),
        _ => panic!("{}: expected RGB or RGBA", path.display()),
    };
    (info.width as i32, info.height as i32, pixels)
}

#[test]
fn mouse_properties_matches_its_goldens() {
    scenes(|path, image| {
        let (w, h, pixels) = read(path);
        assert_eq!((w, h), (image.width, image.height), "{}", path.display());
        let actual = rgb(image);
        let different = pixels.as_chunks::<3>().0.iter().zip(actual.as_chunks::<3>().0.iter()).filter(|(a, b)| a != b).count();
        assert_eq!(different, 0, "pixels differing in {}", path.display());
    });
}

#[test]
#[ignore = "writes only the Mouse Properties golden pictures"]
fn write_mouse_goldens() {
    scenes(|path, image| {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, image.width as u32, image.height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&rgb(image)).unwrap();
        writer.finish().unwrap();
        std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    });
}

/// Open the list through the keyboard and compose it over the page like the kit host.
#[test]
#[ignore = "needs the Reference PCs' captures under BEVEL95_PRIVATE"]
fn compare_mouse_scheme_lists() {
    let Some(root) = std::env::var_os("BEVEL95_PRIVATE") else {
        eprintln!("Set BEVEL95_PRIVATE to the folder containing refs/vm.");
        return;
    };
    for (set, theme, (x, y)) in LOOKS {
        let (file, rows) = match set {
            Set::Win95 => ("scheme.png", 3),
            Set::Win98 => ("scheme-active.png", 12),
            Set::Win2000 => ("scheme.png", 18),
            Set::WinXp => ("scheme.png", 20),
            _ => unreachable!(),
        };
        let path = Path::new(&root).join("refs/vm").join(theme.slug).join("mouse-20261221").join(file);
        let (cw, ch, capture) = read(&path);
        let regular = stored(theme.font_face, theme.font_px, false).unwrap();
        let bold = stored(theme.font_face, theme.font_px, true).unwrap();
        let fonts = Fonts { regular: &regular, bold: &bold };
        let mut form = sample(set, Page::Pointers, (x, y), &fonts);
        form.set_focus(Part::Scheme);
        Controller::default().key(&mut form, Key::F4, Mods::default());
        let drop = form.drop_rect().expect("F4 opens the scheme list");
        assert_eq!(drop, Rect::new(33, 106, 248, 13 * rows + 2), "{set:?}");
        let mut frame = picture(&form, theme, &fonts, Scale::ONE);
        let (w, h) = (frame.width, frame.height);
        assert!(x + w <= cw && y + h <= ch);
        let mut list = Framebuffer::new(drop.w, drop.h, 0);
        form.paint_drop(&mut list, theme, &fonts);
        frame.blit(&list, drop.x, drop.y + dy(set));
        let (mut overall, mut inside) = (0, 0);
        for (idx, pixel) in rgb(&frame).as_chunks::<3>().0.iter().enumerate() {
            let (i, j) = (idx as i32 % w, idx as i32 / w);
            let pos = 3 * ((y + j) * cw + x + i) as usize;
            if pixel != &capture[pos..pos + 3] {
                overall += 1;
                if drop.contains(i, j - dy(set)) {
                    inside += 1;
                }
            }
        }
        println!("{set:?}: {inside} of {} list pixels differ, {overall} of {} in all", drop.w * drop.h, w * h);
        assert_eq!(inside, 0, "{set:?} scheme list");
    }
}
