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

#[test]
#[ignore = "a measuring aid over the private captures"]
fn dump_region() {
    let name = std::env::var("W31_CAPTURE").unwrap();
    let r: Vec<i32> = std::env::var("W31_REGION").unwrap().split(',').map(|s| s.trim().parse().unwrap()).collect();
    let fb = read_capture(&name);
    let mut out = String::new();
    for y in r[1]..r[1] + r[3] {
        out.push_str(&format!("{y:4} "));
        for x in r[0]..r[0] + r[2] {
            out.push(letter(fb.get(x, y)));
        }
        out.push('\n');
    }
    std::fs::write(private_dir().join("scratch/w31-dump.txt"), out).unwrap();
}
