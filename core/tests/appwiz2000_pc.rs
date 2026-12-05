//! Windows 2000's Add/Remove Programs against the Reference PC's own (2026-12-05; captures
//! `private/reference/refs/vm/win2000-truecolor-appwiz-*`, taken by `private/probes/appwiz2000/p.ps1`
//! with the disc's Support Tools installed and a made-up entry "Plain" whose uninstall command was
//! Notepad). Ignored: it needs the private captures. Prints each case's compared and differing pixels;
//! what Bevel95 shows otherwise on purpose is left out and named. With `BEVEL95_DIFF` set to a folder,
//! each case's differences are written there as a picture (theirs, differing pixels red).
//!
//!     cargo test -p bevel-core --test appwiz2000_pc -- --ignored --nocapture

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::appwiz::win2000::{AddRemove2000, Buttons, Part, Row};
use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::kit::Form;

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

fn paint(s: &mut AddRemove2000) -> Framebuffer {
    let r = bevel_core::text::stored("Tahoma", 11, false).unwrap();
    let b = bevel_core::text::stored("Tahoma", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &r, bold: &b };
    s.layout(&fonts);
    let (w, h) = s.size();
    let mut fb = Framebuffer::new(w, h, 0);
    s.paint(&mut fb, &bevel_core::theme::WIN2000, &fonts);
    fb
}

fn write_diff(name: &str, ours: &Framebuffer, theirs: &Framebuffer, at: (i32, i32), skip: &[Rect]) {
    let Ok(dir) = std::env::var("BEVEL95_DIFF") else { return };
    let (w, h) = (ours.width as u32, ours.height as u32);
    let mut data = Vec::with_capacity((w * h * 3 * 2) as usize);
    for y in 0..ours.height {
        for x in 0..ours.width * 2 {
            let (ox, left) = if x < ours.width { (x, true) } else { (x - ours.width, false) };
            let t = theirs.get(ox + at.0, y + at.1) & 0xFF_FFFF;
            let o = ours.get(ox, y) & 0xFF_FFFF;
            let p = if left { t } else { o };
            let p = if t != o && !skip.iter().any(|r| r.contains(ox, y)) && x < ours.width { 0xFF0000 } else { p };
            data.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let file = File::create(Path::new(&dir).join(format!("diff-{name}.png"))).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w * 2, h);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().unwrap().write_image_data(&data).unwrap();
    // Each alone, theirs cut to the window.
    for (which, fb, off) in [("ours", ours, (0, 0)), ("theirs", theirs, at)] {
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..ours.height {
            for x in 0..ours.width {
                let p = fb.get(x + off.0, y + off.1);
                data.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]);
            }
        }
        let file = File::create(Path::new(&dir).join(format!("{which}-{name}.png"))).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().unwrap().write_image_data(&data).unwrap();
    }
}

/// (compared, differing), the first differences printed.
fn compare(name: &str, ours: &Framebuffer, theirs: &Framebuffer, at: (i32, i32), skip: &[Rect]) -> usize {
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
                if shown < 6 {
                    println!("  {name}: ({x},{y}) ours {a:06X} theirs {b:06X}");
                    shown += 1;
                }
            }
        }
    }
    write_diff(name, ours, theirs, at, skip);
    println!("{name}: {bad} of {n} pixels differ");
    bad
}

fn tools() -> Row {
    Row { id: "Machine\\{T}".into(), name: "Windows 2000 Support Tools".into(), size_kb: Some(19_600), picture: None, buttons: Buttons::Pair { change: true, remove: true }, support: true }
}

fn plain() -> Row {
    Row { id: "Machine\\Plain".into(), name: "Plain".into(), size_kb: None, picture: None, buttons: Buttons::Single { usable: true }, support: false }
}

/// The title bar's Maximize: grayed in Bevel95's (the window keeps its size), usable on the PC's.
fn maximize(s: &AddRemove2000) -> Rect {
    s.rect(Part::Maximize).unwrap()
}

#[test]
#[ignore = "needs the private captures of the Reference PC (private/reference/refs/vm)"]
fn add_remove_programs_2000_matches_the_reference_pc() {
    let mut total = 0;
    // The list read and empty (the window moved to 132, 6 on the PC).
    let mut s = AddRemove2000::new();
    s.set_rows(Vec::new());
    let fb = paint(&mut s);
    total += compare("empty", &fb, &capture("win2000-truecolor-appwiz-empty-whole"), (132, 6), &[maximize(&s)]);
    // The Sort by list open on it.
    s.set_focus(Part::SortBox);
    s.press(Some(Part::SortBox), 0, 0);
    let fb = paint(&mut s);
    total += compare("sort open", &fb, &capture("win2000-truecolor-appwiz-sort-open"), (132, 6), &[maximize(&s)]);
    // Support Tools, selected with the keyboard in the list (the window at 44, 44).
    let mut s = AddRemove2000::new();
    s.set_rows(vec![tools()]);
    let fb = paint(&mut s);
    total += compare("selected", &fb, &capture("win2000-truecolor-appwiz-selected"), (44, 44), &[maximize(&s)]);
    // The focus on Change: the band in the face color.
    s.set_focus(Part::Change);
    let fb = paint(&mut s);
    total += compare("change focused", &fb, &capture("win2000-truecolor-appwiz-unfocused-change"), (44, 44), &[maximize(&s)]);
    // The plain entry selected above Support Tools (the window at 22, 22).
    let mut s = AddRemove2000::new();
    s.set_rows(vec![tools(), plain()]);
    s.set_focus(Part::List);
    let fb = paint(&mut s);
    total += compare("two rows", &fb, &capture("win2000-truecolor-appwiz-two-rows"), (22, 22), &[maximize(&s)]);
    // Add New Programs (the window at 132, 6); the PC's focus was on the Places button.
    let mut s = AddRemove2000::new();
    s.set_rows(Vec::new());
    s.show_page(bevel_core::appwiz::win2000::Page::AddNew);
    s.set_focus(Part::Place(1));
    let fb = paint(&mut s);
    total += compare("add new programs", &fb, &capture("win2000-truecolor-appwiz-add"), (132, 6), &[maximize(&s)]);
    // The question before Remove (the box at 162, 249 on the PC).
    let r = bevel_core::text::stored("Tahoma", 11, false).unwrap();
    let b = bevel_core::text::stored("Tahoma", 11, true).unwrap();
    let fonts = bevel_core::text::Fonts { regular: &r, bold: &b };
    let mut q = bevel_core::appwiz::question::RemoveQuestion::new("Machine\\{T}", "Windows 2000 Support Tools", 800, &r);
    q.layout(&fonts);
    let (w, h) = q.size();
    let mut fb = Framebuffer::new(w, h, 0);
    q.paint(&mut fb, &bevel_core::theme::WIN2000, &fonts);
    total += compare("remove question", &fb, &capture("win2000-truecolor-appwiz-remove-question"), (162, 249), &[]);
    println!("in all: {total} pixels differ");
    // What is left are single letters where 2000's Tahoma drew a pixel elsewhere than today's
    // stored one (the tails of "y" and "g").
    assert!(total <= 60, "Add/Remove Programs (2000) differs from the captures");
}
