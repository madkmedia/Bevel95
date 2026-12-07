//! The Properties window of files and folders against the Reference PCs' own (captures
//! `private/reference/refs/vm/properties-{95,98,2000}`, taken 2026-12-06). Ignored: it needs the
//! private captures. Each case is the same test file's sheet as the PC showed it; the lines whose
//! values are this PC's own (the dates, a folder's counted size) are left out and named. The
//! window is found in the capture by its frame (the PC placed it where Explorer cascaded it).
//!
//!     cargo test -p bevel-core --test file_props_pc -- --ignored --nocapture

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::file_props::{Bit, Facts, FileProps, Part, Several, Stamp, Subject, Version};
use bevel_core::kit::{Form, Key, Mods};
use bevel_core::theme::Era;

fn private() -> PathBuf {
    if let Ok(p) = std::env::var("BEVEL95_PRIVATE") {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|a| a.join("private")).find(|d| d.join("reference").exists()).expect("the private folder")
}

fn capture(pc: &str, name: &str) -> Framebuffer {
    let short = pc.trim_start_matches("win");
    load(&private().join("reference").join("refs").join("vm").join(format!("properties-{short}")).join(format!("{pc}-{name}.png")))
}

fn load(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let pixels = buf[..info.line_size * info.height as usize].chunks(step).map(|p| 0xFF00_0000 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn fonts_of(era: Era) -> (bevel_core::text::Font, bevel_core::text::Font) {
    let face = if era == Era::Win2000 { "Tahoma" } else { "MS Sans Serif" };
    (bevel_core::text::stored(face, 11, false).unwrap(), bevel_core::text::stored(face, 11, true).unwrap())
}

fn paint(s: &mut FileProps) -> Framebuffer {
    let (r, b) = fonts_of(s.era);
    let fonts = bevel_core::text::Fonts { regular: &r, bold: &b };
    s.layout(&fonts);
    let (w, h) = s.size();
    let mut fb = Framebuffer::new(w, h, 0);
    let theme = match s.era {
        Era::Win95 => bevel_core::theme::WIN95,
        Era::Win98 => bevel_core::theme::WIN98,
        Era::Win2000 => bevel_core::theme::WIN2000,
    };
    s.paint(&mut fb, &theme, &fonts);
    fb
}

/// Where the window stands in the capture: the place where its first rows (title bar's start,
/// the tab) agree best; None if nowhere is close.
fn find(ours: &Framebuffer, theirs: &Framebuffer) -> Option<(i32, i32)> {
    let probe: Vec<(i32, i32)> = (0..48).flat_map(|y| (0..64).map(move |x| (x, y))).filter(|&(x, y)| !(4..24).contains(&y) || x < 4).collect();
    let mut best = None;
    let mut best_bad = probe.len() / 8;
    for ay in 0..=theirs.height - 48 {
        for ax in 0..=theirs.width - 64 {
            let mut bad = 0;
            for &(x, y) in &probe {
                if ours.get(x, y) & 0xFF_FFFF != theirs.get(ax + x, ay + y) & 0xFF_FFFF {
                    bad += 1;
                    if bad >= best_bad {
                        break;
                    }
                }
            }
            if bad < best_bad {
                best_bad = bad;
                best = Some((ax, ay));
            }
        }
    }
    best
}

/// (compared, differing), the first differences printed. Only what lies on the screen counts (a
/// sheet cut by the screen's edge is compared where it shows).
fn compare(name: &str, ours: &Framebuffer, theirs: &Framebuffer, skip: &[Rect]) -> (usize, usize) {
    let Some(at) = find(ours, theirs) else {
        println!("{name}: the window was not found in the capture");
        return (0, usize::MAX);
    };
    let (mut n, mut bad, mut shown) = (0, 0, 0);
    for y in 0..ours.height {
        for x in 0..ours.width {
            if skip.iter().any(|r| r.contains(x, y)) || x + at.0 >= theirs.width || y + at.1 >= theirs.height {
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
    println!("{name} (at {},{}): {bad} of {n} pixels differ", at.0, at.1);
    if std::env::var("BEVEL95_PROPS_ROWS").is_ok_and(|v| name.starts_with(&v)) {
        // Where the differences are: each row's count and its first and last column.
        for y in 0..ours.height {
            let cols: Vec<i32> = (0..ours.width)
                .filter(|&x| !skip.iter().any(|r| r.contains(x, y)) && x + at.0 < theirs.width && y + at.1 < theirs.height)
                .filter(|&x| (ours.get(x, y) ^ theirs.get(x + at.0, y + at.1)) & 0xFF_FFFF != 0)
                .collect();
            if let (Some(a), Some(b)) = (cols.first(), cols.last()) {
                println!("    row {y}: {} differ, x {a}..{b}", cols.len());
            }
        }
    }
    if let Ok(dir) = std::env::var("BEVEL95_PROPS_DIFF") {
        dump(&Path::new(&dir).join(format!("{}.png", name.split(' ').take(2).collect::<Vec<_>>().join("-"))), ours, theirs, at, skip);
    }
    (n, bad)
}

/// Ours, theirs and the differences (red) side by side, each twice as big, for looking at.
fn dump(path: &Path, ours: &Framebuffer, theirs: &Framebuffer, at: (i32, i32), skip: &[Rect]) {
    let (w, h) = (ours.width, ours.height);
    let z = 2;
    let mut out = vec![0u8; (3 * w * z * h * z * 3) as usize];
    for y in 0..h * z {
        for x in 0..w * z {
            let (sx, sy) = (x / z, y / z);
            let a = ours.get(sx, sy);
            let inside = sx + at.0 < theirs.width && sy + at.1 < theirs.height;
            let b = if inside { theirs.get(sx + at.0, sy + at.1) } else { 0 };
            let d = if skip.iter().any(|r| r.contains(sx, sy)) {
                0x0040_4040
            } else if (a ^ b) & 0xFF_FFFF != 0 {
                0x00FF_0000
            } else {
                a & 0x00FF_FFFF
            };
            for (k, c) in [a, b, d].into_iter().enumerate() {
                let i = ((y * 3 * w * z + k as i32 * w * z + x) * 3) as usize;
                out[i] = (c >> 16) as u8;
                out[i + 1] = (c >> 8) as u8;
                out[i + 2] = c as u8;
            }
        }
    }
    std::fs::create_dir_all(path.parent().unwrap()).ok();
    let file = std::io::BufWriter::new(File::create(path).unwrap());
    let mut enc = png::Encoder::new(file, (3 * w * z) as u32, (h * z) as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&out).unwrap();
}

/// A dialog-unit rectangle of the page (origin 13,51), as the module lays them out.
fn du(x: i32, y: i32, w: i32, h: i32) -> Rect {
    let across = |v: i32| (v * 6 + 2) / 4;
    let down = |v: i32| (v * 13 + 4) / 8;
    Rect::new(13 + across(x), 51 + down(y), across(w), down(h))
}

fn stamp(era: Era) -> Option<Stamp> {
    let _ = era;
    Some(Stamp { date: "Sunday, December 06, 2026".into(), today: Some("Today, December 06, 2026".into()), time: "12:00:00 AM".into() })
}

fn picture(era: Era, name: &str) -> Option<bevel_core::fb::Icon> {
    bevel_core::file_kinds::picture(era, bevel_core::colors16::Depth::TrueColor, bevel_core::file_kinds::Kind::Ending, name, false)
}

fn file(era: Era, shown: &str, file_name: &str, size: u64, attrs: u32) -> Facts {
    let cluster = match era {
        Era::Win95 => 8_192,
        Era::Win98 => 16_384,
        Era::Win2000 => 4_096,
    };
    Facts {
        id: format!("C:\\TEST\\{file_name}"),
        shown: shown.into(),
        type_name: "Text Document".into(),
        parent: "C:\\TEST".into(),
        size,
        on_disk: size.div_ceil(cluster) * cluster,
        short_name: file_name.to_uppercase(),
        created: stamp(era),
        modified: stamp(era),
        accessed: stamp(era),
        attrs,
        icon: picture(era, file_name),
        fat: era != Era::Win2000,
        opens_with: (era == Era::Win2000).then(|| ("Notepad".to_string(), None)),
        ..Facts::default()
    }
}

/// The dates' values (this PC's own times), per look's template.
fn date_values(era: Era, folder: bool) -> Vec<Rect> {
    match (era, folder) {
        (Era::Win2000, false) => vec![du(56, 136, 164, 42)],
        (Era::Win2000, true) => vec![du(56, 128, 164, 10)],
        (_, false) => vec![du(68, 105, 152, 36)],
        (_, true) => vec![du(68, 118, 152, 10)],
    }
}

/// The folder as the 98 window that asked had it: "C:\Test" in the captures taken after Explorer
/// refreshed its window, "C:\TEST" before (98's notes, Location).
fn parent_of(pc: &str, name: &str) -> &'static str {
    const REFRESHED: [&str; 8] =
        ["file-readonly-general", "size-999", "size-1000", "size-1024000", "size-1047552", "size-1048576", "size-1500000", "folder-sample-general"];
    if pc == "win98" && REFRESHED.contains(&name) { "C:\\Test" } else { "C:\\TEST" }
}

/// The opens-with picture (Notepad's, today's: not the PC's) of 2000.
fn opens_picture() -> Rect {
    du(56, 56, 11, 10)
}

#[test]
#[ignore = "needs the private captures of the Reference PCs (private/reference/refs/vm)"]
fn file_and_folder_properties_match_the_reference_pcs() {
    let mut report = Vec::new();
    for (era, pc) in [(Era::Win95, "win95"), (Era::Win98, "win98"), (Era::Win2000, "win2000")] {
        let mut skip = date_values(era, false);
        if era == Era::Win2000 {
            // Notepad's picture (today's, not 2000's) and the Security and Summary tabs (not built).
            skip.push(opens_picture());
            skip.push(Rect::new(62, 29, 110, 20));
        }
        // Readme.txt as it opens.
        let mut s = FileProps::new(era, Subject::One(Box::new(file(era, "Readme", "Readme.txt", 15, 0x20))), true);
        let fb = paint(&mut s);
        report.push((format!("{pc} file-text-general"), compare(&format!("{pc} file-text-general"), &fb, &capture(pc, "file-text-general"), &skip)));
        // Read-only ticked: Apply usable.
        s.access('r');
        let fb = paint(&mut s);
        let mut tskip = skip.clone();
        if era == Era::Win2000 {
            // The PC's mouse pointer lay on the title bar.
            tskip.push(Rect::new(266, 0, 24, 26));
        }
        report.push((format!("{pc} readonly ticked"), compare(&format!("{pc} readonly-ticked"), &fb, &capture(pc, "file-text-readonly-ticked-apply-enabled"), &tskip)));
        // Locked.txt (+r, 11 bytes).
        let mut locked = file(era, "Locked", "Locked.txt", 11, 0x21);
        locked.parent = parent_of(pc, "file-readonly-general").into();
        let mut s = FileProps::new(era, Subject::One(Box::new(locked)), true);
        let fb = paint(&mut s);
        report.push((format!("{pc} file-readonly-general"), compare(&format!("{pc} file-readonly-general"), &fb, &capture(pc, "file-readonly-general"), &skip)));
        // Every size (the size line and the rest; the name and title are the PC's file names).
        let size_cap = if era == Era::Win2000 { "size-b-" } else { "size-" };
        for n in [0u64, 1, 999, 1_000, 1_023, 1_024, 1_536, 10_000, 123_456, 1_024_000, 1_047_552, 1_048_576, 1_263_616, 1_500_000] {
            let mut sized = file(era, "x", "x.txt", n, 0x20);
            sized.parent = parent_of(pc, &format!("size-{n}")).into();
            let mut s = FileProps::new(era, Subject::One(Box::new(sized)), true);
            let fb = paint(&mut s);
            let mut skip = skip.clone();
            skip.push(Rect::new(0, 0, s.size().0, 22));
            skip.push(if era == Era::Win2000 { du(56, 11, 164, 14) } else { du(48, 11, 172, 14) });
            skip.push(if era == Era::Win2000 { du(56, 40, 164, 50) } else { du(68, 92, 152, 10) });
            let name = format!("{pc} {size_cap}{n}");
            report.push((name.clone(), compare(&name, &fb, &capture(pc, &format!("{size_cap}{n}")), &skip)));
        }
        // The folder Sample: "4 Files, 1 Folders" (its size is the PC's).
        let mut sample = file(era, "Sample", "Sample", 0, 0x10);
        sample.folder = true;
        sample.type_name = "File Folder".into();
        sample.short_name = "SAMPLE".into();
        sample.icon = bevel_core::desktop_art::picture(era, bevel_core::desktop_art::Art::Folder, false, 0);
        sample.opens_with = None;
        sample.parent = parent_of(pc, "folder-sample-general").into();
        let mut s = FileProps::new(era, Subject::One(Box::new(sample)), true);
        s.counted = Some(bevel_core::file_props::Counted { files: 4, folders: 1, bytes: 0, on_disk: 0, done: true });
        let fb = paint(&mut s);
        let mut fskip = date_values(era, true);
        fskip.push(if era == Era::Win2000 { du(56, 72, 164, 30) } else { du(48, 66, 172, 10) });
        if era == Era::Win2000 {
            // The Sharing and Security tabs (not built).
            fskip.push(Rect::new(62, 29, 110, 20));
        }
        if era == Era::Win98 {
            // 98's fourth line and "Enable thumbnail view" (left out on purpose).
            fskip.push(du(7, 170, 213, 16));
        }
        report.push((format!("{pc} folder-sample-general"), compare(&format!("{pc} folder-sample-general (size left out)"), &fb, &capture(pc, "folder-sample-general"), &fskip)));
        // Three files of Multi.
        let several = Several {
            items: vec![("C:\\TEST\\Multi\\One.txt".into(), 0x20), ("C:\\TEST\\Multi\\Two.txt".into(), 0x20), ("C:\\TEST\\Multi\\Three.txt".into(), 0x20)],
            first: "One".into(),
            shared_type: Some("Text Document".into()),
            shared_folder: Some("C:\\TEST\\Multi".into()),
            fat: era != Era::Win2000,
            icon: bevel_core::file_props::several_picture(era, bevel_core::colors16::Depth::TrueColor),
        };
        let mut s = FileProps::new(era, Subject::Several(Box::new(several)), true);
        let cluster = match era {
            Era::Win95 => 8_192,
            Era::Win98 => 16_384,
            Era::Win2000 => 4_096,
        };
        s.counted = Some(bevel_core::file_props::Counted { files: 3, folders: 0, bytes: 17, on_disk: 3 * cluster, done: true });
        let fb = paint(&mut s);
        // 2000: the Security and Summary tabs (not built).
        let mskip = if era == Era::Win2000 { vec![Rect::new(62, 29, 110, 20)] } else { Vec::new() };
        report.push((format!("{pc} multi-3-files-general"), compare(&format!("{pc} multi-3-files-general"), &fb, &capture(pc, "multi-3-files-general"), &mskip)));
        // Notepad's Version page.
        let (fv, desc, copy) = match era {
            Era::Win95 => ("4.00.950", "Windows Notepad application file", "Copyright \u{a9} Microsoft Corp. 1991-1995"),
            Era::Win98 => ("4.10.1998", "Windows Notepad application file", "Copyright (C) Microsoft Corp. 1991-1998"),
            Era::Win2000 => ("5.0.2140.1", "Notepad", "\u{a9} Microsoft Corporation. All rights reserved."),
        };
        let mut np = file(era, if era == Era::Win2000 { "NOTEPAD" } else { "Notepad" }, "NOTEPAD.EXE", 53_248, 0x20);
        np.version = Some(Version {
            file_version: fv.into(),
            description: desc.into(),
            copyright: copy.into(),
            items: ["Company Name", "Internal Name", "Language", "Original Filename", "Product Name", "Product Version"].iter().map(|n| (n.to_string(), if *n == "Company Name" { "Microsoft Corporation".into() } else { String::new() })).collect(),
        });
        let mut s = FileProps::new(era, Subject::One(Box::new(np)), true);
        s.key(Key::Tab, Mods { shift: false, ctrl: true });
        let fb = paint(&mut s);
        // The three values and the list's other values are the PC's file's own words.
        let mut vskip = vec![du(54, 10, 150, 50), du(105, 94, 106, 89)];
        if era == Era::Win2000 {
            // The Security and Summary tabs (not built).
            vskip.push(Rect::new(107, 29, 110, 20));
        }
        report.push((format!("{pc} exe-notepad-version"), compare(&format!("{pc} exe-notepad-version (values left out)"), &fb, &capture(pc, "exe-notepad-version"), &vskip)));
        let _ = Part::Ok;
        let _ = Bit::ReadOnly;
    }
    println!("--- summary");
    for (name, (n, bad)) in &report {
        println!("{name}: {bad} of {n}");
    }
    assert!(report.iter().all(|(_, (_, bad))| *bad == 0), "the Properties windows differ from the captures");
}

/// The windows the installed program opened for the scratch test files
/// (`private/probes/properties-build/live.ps1`, photographed alone with PrintWindow) against the
/// captures of the same test files. Left out and named: the dates (this PC's own times), the
/// Location of 98 and 2000 (the scratch folder's whole path), 98's "bytes used" (this disk's
/// clusters), a folder's counted size, 2000's Security and Summary tabs and Notepad's picture.
#[test]
#[ignore = "needs the private captures and the live photographs (private/probes/properties-build/live)"]
fn the_live_windows_match_the_reference_pcs() {
    let dir = private().join("probes").join("properties-build").join("live");
    let mut report = Vec::new();
    for (era, pc) in [(Era::Win95, "win95"), (Era::Win98, "win98"), (Era::Win2000, "win2000")] {
        let location = |folder: bool| match (era, folder) {
            (Era::Win95, _) => Vec::new(),
            (Era::Win98, _) => vec![du(48, 53, 172, 10)],
            (Era::Win2000, false) => vec![du(56, 80, 164, 10)],
            (Era::Win2000, true) => vec![du(56, 56, 164, 10)],
        };
        let size = |folder: bool| match (era, folder) {
            (Era::Win98, _) => vec![du(48, 66, 172, 10)],
            (_, true) => vec![if era == Era::Win2000 { du(56, 72, 164, 30) } else { du(48, 66, 172, 10) }],
            _ => Vec::new(),
        };
        let tabs = if era == Era::Win2000 { vec![Rect::new(62, 29, 110, 20), opens_picture()] } else { Vec::new() };
        for (name, folder, several) in [
            ("file-text-general", false, false),
            ("file-readonly-general", false, false),
            ("size-1500000", false, false),
            ("folder-sample-general", true, false),
            ("multi-3-files-general", false, true),
        ] {
            let path = dir.join(format!("{pc}-{name}.png"));
            if !path.exists() {
                println!("{pc} {name}: no photograph");
                continue;
            }
            let ours = load(&path);
            let mut skip = if several { Vec::new() } else { date_values(era, folder) };
            skip.extend(location(folder));
            if !several {
                skip.extend(size(folder));
            }
            skip.extend(tabs.iter().copied());
            if era == Era::Win98 && folder {
                skip.push(du(7, 170, 213, 16));
            }
            if several && era == Era::Win98 {
                // 98's several items: "bytes used" of this disk's clusters, the folder's whole path.
                skip.push(du(48, 53, 172, 23));
            }
            if several && era == Era::Win2000 {
                skip.push(du(56, 56, 164, 10));
            }
            if name.starts_with("size-") {
                // The PC's file names (title, name box, MS-DOS name) are its own.
                skip.push(Rect::new(0, 0, ours.width, 22));
                skip.push(if era == Era::Win2000 { du(56, 11, 164, 14) } else { du(48, 11, 172, 14) });
                skip.push(if era == Era::Win2000 { du(56, 40, 164, 50) } else { du(68, 92, 152, 10) });
            }
            let cap = if era == Era::Win2000 && name.starts_with("size-") { name.replacen("size-", "size-b-", 1) } else { name.to_string() };
            let r = compare(&format!("{pc} live {name}"), &ours, &capture(pc, &cap), &skip);
            report.push((format!("{pc} live {name}"), r));
        }
    }
    println!("--- summary");
    for (name, (n, bad)) in &report {
        println!("{name}: {bad} of {n}");
    }
    assert!(report.iter().all(|(_, (_, bad))| *bad == 0), "the live windows differ from the captures");
}
