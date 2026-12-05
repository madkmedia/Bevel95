//! Add/Remove Programs against the Reference PCs' own (2026-12-05; captures
//! `private/reference/refs/vm/win9x-truecolor-appwiz-*`, taken by `private/probes/appwiz/a.ps1`).
//! Ignored: it needs the private captures. Prints each case's compared and differing pixels; the
//! parts Bevel95 shows otherwise on purpose are left out and named (the Windows Setup page's list,
//! values and description, its Have Disk..., Startup Disk's grayed Create Disk...).
//!
//!     cargo test -p bevel-core --test appwiz_pc -- --ignored --nocapture

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::appwiz::sheet::{AddRemoveSheet, Part};
use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::kit::{Form, Key, Mods};
use bevel_core::theme::Era;

fn private() -> PathBuf {
    if let Ok(p) = std::env::var("BEVEL95_PRIVATE") {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|a| a.join("private")).find(|d| d.join("reference").exists()).expect("the private folder")
}

fn capture(name: &str) -> Framebuffer {
    let path = private().join("reference").join("refs").join("vm").join(format!("{name}.png"));
    let file = BufReader::new(File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let pixels = buf[..info.line_size * info.height as usize].chunks(step).map(|p| 0xFF00_0000 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn paint(s: &mut AddRemoveSheet) -> Framebuffer {
    let r = bevel_core::text::stored("MS Sans Serif", 11, false).unwrap();
    let b = bevel_core::text::stored("MS Sans Serif", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &r, bold: &b };
    s.layout(&fonts);
    let (w, h) = s.size();
    let mut fb = Framebuffer::new(w, h, 0);
    let theme = if s.era == Era::Win95 { bevel_core::theme::WIN95 } else { bevel_core::theme::WIN98 };
    s.paint(&mut fb, &theme, &fonts);
    fb
}

/// (compared, differing), the first differences printed.
fn compare(name: &str, ours: &Framebuffer, theirs: &Framebuffer, at: (i32, i32), skip: &[Rect]) -> (usize, usize) {
    let (mut n, mut bad, mut shown) = (0, 0, 0);
    for y in 0..ours.height {
        for x in 0..ours.width {
            if skip.iter().any(|r| r.contains(x, y)) {
                continue;
            }
            n += 1;
            let (a, b) = (ours.get(x, y) & 0xFF_FFFF, theirs.get(x + at.0, y + at.1) & 0xFF_FFFF);
            if a != b {
                bad += 1;
                if shown < 8 {
                    println!("  {name}: ({x},{y}) ours {a:06X} theirs {b:06X}");
                    shown += 1;
                }
            }
        }
    }
    println!("{name}: {bad} of {n} pixels differ");
    (n, bad)
}

fn rect_of(s: &AddRemoveSheet, part: Part) -> Rect {
    s.rect(part).unwrap()
}

#[test]
#[ignore = "needs the private captures of the Reference PCs (private/reference/refs/vm)"]
fn add_remove_programs_matches_the_reference_pcs() {
    let mut total = 0;
    for (era, pc, at) in [(Era::Win98, "win98", (0, 0)), (Era::Win95, "win95", (44, 44))] {
        let names: Vec<String> = if era == Era::Win98 { vec!["RealPlayer 4.0".into()] } else { Vec::new() };
        // Install/Uninstall as it opens.
        let mut s = AddRemoveSheet::new(era, names.clone());
        let fb = paint(&mut s);
        total += compare(&format!("{pc} install"), &fb, &capture(&format!("{pc}-truecolor-appwiz-install")), at, &[]).1;
        if era == Era::Win98 {
            // Tab to the list, Down: the program selected.
            let mut s = AddRemoveSheet::new(era, names.clone());
            s.set_focus(Part::List);
            s.key(Key::Down, Mods::default());
            let fb = paint(&mut s);
            total += compare("win98 selected", &fb, &capture("win98-truecolor-appwiz-selected"), at, &[]).1;
        }
        // Windows Setup: the list, its values, the description and the two buttons are Bevel95's on
        // purpose (the module's notes); the rest is compared.
        let mut s = AddRemoveSheet::new(era, names.clone());
        s.show_page(1);
        s.set_focus(Part::Components);
        let fb = paint(&mut s);
        let group = if era == Era::Win95 { Rect::new(13, 252, 341, 100) } else { Rect::new(13, 268, 341, 100) };
        let values = Rect::new(230, 225, 120, 45);
        let skip = [Rect::new(20, 120, 330, 100), group, values, rect_of(&s, Part::HaveDisk), rect_of(&s, Part::Details)];
        total += compare(&format!("{pc} setup (list, values, description, buttons left out)"), &fb, &capture(&format!("{pc}-truecolor-appwiz-setup-list")), at, &skip).1;
        // Startup Disk: Create Disk... grayed on purpose.
        let mut s = AddRemoveSheet::new(era, names);
        s.show_page(2);
        // (the capture: Create Disk... had the focus, which ours, grayed, cannot take)
        s.set_focus(Part::CreateDisk);
        let fb = paint(&mut s);
        // With Create Disk... grayed, OK is the framed button (the capture framed Create Disk...).
        let skip = [rect_of(&s, Part::CreateDisk).inset(-1, -1, -1, -1), rect_of(&s, Part::Ok)];
        total += compare(&format!("{pc} startup disk (Create Disk... and OK's frame left out)"), &fb, &capture(&format!("{pc}-truecolor-appwiz-startup-disk")), at, &skip).1;
    }
    assert_eq!(total, 0, "Add/Remove Programs differs from the captures");
}
