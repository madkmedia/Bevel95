//! Pictures of names in Chinese, Japanese, Korean and Thai on Bevel95's surfaces, with the characters
//! fetched from this PC's Windows (decisions.md, "Characters the old fonts do not have"). Ignored: the
//! glyphs are those of the fonts installed here, which another PC (GitHub's check among them) may not
//! have or may have in other versions, so no golden picture is made from them; the core's tests check
//! the same layout with a stand-in source. Run on the maintainers' PC:
//!
//!     cargo test -p bevel-winkit --test cjk_preview -- --ignored
//!
//! It writes `private/probes/cjk/preview/*.png` (each picture at 1x and enlarged twice).

use std::path::PathBuf;

use bevel_core::desktop_icons::{Desktop, Item, Picture, ViewMode, local_filetime};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::folder::art::{self, Small};
use bevel_core::folder::{FolderWindow, ListRow};
use bevel_core::kit::Form;
use bevel_core::paint::{self, Bar, MenuStyle, Task, TaskState};
use bevel_core::programs::{Folder, Item as Program};
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{Depth, Era, Theme, WIN95, WIN2000, WINXP};

/// The made-up names shown (Japanese, Simplified and Traditional Chinese, Korean, Thai, mixed).
const JA_FOLDER: &str = "日本語のフォルダ";
const JA_LONG: &str = "新しいテキスト ドキュメントの名前がとても長い場合.txt";
const JA_TASK: &str = "メモ帳 - 買い物リスト.txt";
const ZH_FOLDER: &str = "中文文件夹";
const ZH_TASK: &str = "我的文档 - 记事本";
const ZHT_FOLDER: &str = "繁體中文資料夾";
const KO_FOLDER: &str = "한국어 폴더";
const TH_FOLDER: &str = "ภาษาไทย";
const MIXED: &str = "Report 2026 報告書.doc";
const DRIVE: &str = "本地磁盘 (C:)";

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../private/probes/cjk/preview");
    std::fs::create_dir_all(&dir).expect("the preview folder");
    dir
}

/// A plain picture: a square of `color` with a dark edge (no Windows picture).
fn square(size: i32, color: u32) -> Icon {
    let pixels = (0..size * size)
        .map(|k| {
            let (x, y) = (k % size, k / size);
            if x == 0 || y == 0 || x == size - 1 || y == size - 1 { 0xFF00_0000 } else { 0xFF00_0000 | color }
        })
        .collect();
    Icon { width: size, height: size, pixels }
}

fn letters(theme: &Theme) -> (Font, Font) {
    (bevel_winkit::font::letters(theme.font_face, theme.font_px, false), bevel_winkit::font::letters(theme.font_face, theme.font_px, true))
}

fn task(title: &str, state: TaskState, color: u32) -> Task {
    Task { title: title.to_string(), icon: Some(square(16, color)), state }
}

fn tasks() -> Vec<Task> {
    vec![
        task(JA_TASK, TaskState::Active, 0xFFFF00),
        task(ZH_TASK, TaskState::Normal, 0x00C000),
        task(ZHT_FOLDER, TaskState::Normal, 0xC0C0C0),
        task(KO_FOLDER, TaskState::Normal, 0x0080FF),
    ]
}

fn bar(theme: &Theme, width: i32) -> Framebuffer {
    let (regular, bold) = letters(theme);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let mut fb = Framebuffer::new(width, theme.bar.height, 0);
    let b = Bar { tasks: tasks(), clock: "3:45 PM".into(), clock_widest: "12:00 AM".into(), ..Bar::default() };
    paint::paint_bar(&mut fb, theme, &fonts, &b);
    fb
}

fn item(id: &str, name: &str, folder: bool, size: u64, day: u64) -> Item {
    Item {
        id: id.to_string(),
        name: name.to_string(),
        picture: if folder { Picture::Folder } else { Picture::Own(Some(square(32, 0xFFFFFF))) },
        shortcut: false,
        folder,
        type_name: if folder { "File Folder".into() } else { "Text Document".into() },
        size,
        modified: local_filetime(2026, 12, day as i64, 9, 30),
    }
}

fn desktop_items() -> Vec<Item> {
    vec![
        item("C:\\D\\ja", JA_FOLDER, true, 0, 1),
        item("C:\\D\\long", JA_LONG, false, 2048, 2),
        item("C:\\D\\zh", ZH_FOLDER, true, 0, 3),
        item("C:\\D\\zht", ZHT_FOLDER, true, 0, 4),
        item("C:\\D\\ko", KO_FOLDER, true, 0, 5),
        item("C:\\D\\th", TH_FOLDER, true, 0, 6),
        item("C:\\D\\mixed", MIXED, false, 31_000, 7),
        // Decomposed, as names from macOS come: 학교 as five Hangul letters, が as か and the mark.
        item("C:\\D\\nfd", "\u{1112}\u{1161}\u{11A8}\u{1100}\u{116D} \u{304B}\u{3099}\u{3063}\u{3053}\u{3046}", true, 0, 8),
    ]
}

/// The classic desktop of `theme` with the names and the bar, the long name selected (shown whole).
fn desktop(theme: &Theme, era: Era, ground: u32) -> Framebuffer {
    let (regular, bold) = letters(theme);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let (w, h) = (640, 480);
    let mut screen = Framebuffer::new(w, h, 0xFF00_0000 | ground);
    let bar = bar(theme, w);
    let mut d = Desktop::new(era, Rect::new(0, 0, w, h - bar.height));
    d.set_files(desktop_items());
    d.active = true;
    d.select_only(d.index_of("C:\\D\\long"));
    d.paint(&mut screen, theme, &fonts, Rect::new(0, 0, w, h - bar.height));
    screen.blit(&bar, 0, h - bar.height);
    screen
}

fn folder_items() -> Vec<Item> {
    vec![
        item("C:\\F\\ja", JA_FOLDER, true, 0, 1),
        item("C:\\F\\zh", ZH_FOLDER, true, 0, 2),
        item("C:\\F\\long", JA_LONG, false, 2048, 3),
        item("C:\\F\\mixed", MIXED, false, 31_000, 4),
        item("C:\\F\\ko", "한국어 문서.txt", false, 489, 5),
        item("C:\\F\\th", "ไฟล์ภาษาไทย.txt", false, 700, 6),
    ]
}

/// A folder window named in Japanese in Details view, a file selected; in 2000 Windows Explorer's
/// tree beside it (`tree`).
fn folder(theme: &Theme, era: Era, tree: bool) -> Framebuffer {
    let (regular, bold) = letters(theme);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let icon16 = art::small(era, Small::Folder);
    let mut w = FolderWindow::new(era, JA_FOLDER, icon16.clone(), true, (560, 300));
    w.layout(&fonts);
    if era != Era::Win95 {
        w.show_place(JA_FOLDER, icon16, true, "C:\\日本語のフォルダ", art::listed(era, Small::Folder));
    }
    w.set_view_mode(ViewMode::Details);
    w.set_items(folder_items());
    w.view.keys_used = true;
    let i = w.view.index_of("C:\\F\\mixed").expect("item");
    w.view.select_only(Some(i));
    if tree {
        let row = |level: i32, small: Small, name: &str| ListRow { level, icon: art::listed(era, small), name: name.to_string() };
        let rows = vec![
            row(0, Small::Desktop, "Desktop"),
            row(1, Small::MyComputer, "My Computer"),
            row(2, Small::Drive(art::DriveKind::Fixed), DRIVE),
            row(3, Small::ClosedFolder, JA_FOLDER),
            row(3, Small::ClosedFolder, ZH_FOLDER),
            row(3, Small::ClosedFolder, KO_FOLDER),
            row(1, Small::RecycleBin, "Recycle Bin"),
        ];
        w.set_list(Some((rows, Some(3))));
    }
    w.set_screen(20, 20);
    w.layout(&fonts);
    let (ww, wh) = w.size_now();
    let mut fb = Framebuffer::new(ww, wh, 0);
    w.paint(&mut fb, theme, &fonts);
    fb
}

/// XP's folder window (XP's frame around the 2000 window: the bold caption in Japanese).
fn folder_xp() -> Framebuffer {
    use bevel_core::luna;
    let (regular, bold) = letters(&WIN2000);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let icon16 = art::small(Era::Win2000, Small::Folder);
    let mut form = FolderWindow::new(Era::Win2000, JA_FOLDER, icon16.clone(), true, (560, 300 - luna::TALLER));
    form.set_xp(true);
    form.layout(&fonts);
    form.show_place(JA_FOLDER, icon16.clone(), true, "C:\\日本語のフォルダ", icon16);
    form.files = true;
    form.set_items(folder_items());
    form.set_view_mode(ViewMode::Details);
    form.view.select_only(Some(3));
    form.set_active(true);
    form.layout(&fonts);
    let (cw, ch) = form.size_now();
    let mut classic = Framebuffer::new(cw, ch, 0);
    let ((), recs) = luna::record(|| form.paint(&mut classic, &WINXP, &fonts));
    let rec = luna::window_frame(recs, (cw, ch)).expect("the frame was recorded");
    let mut out = Framebuffer::new(cw, ch + rec.taller(), 0);
    out.blit(&classic, 0, rec.taller());
    luna::paint(&mut out, &rec, None, &regular);
    out
}

/// XP's desktop (Bliss) with the names, the long one selected.
fn desktop_xp() -> Framebuffer {
    let (regular, _) = letters(&WIN2000);
    let mut d = Desktop::new_xp(Rect::new(0, 0, 800, 570));
    d.set_files(desktop_items());
    d.active = true;
    d.keys_used = true;
    d.select_only(d.index_of("C:\\D\\long"));
    let scale = bevel_core::scale::Scale::whole(1);
    let ground = bevel_core::xp_desktop::ground(800, 600, &[], false);
    let mut out = ground.clone();
    bevel_core::xp_desktop::paint(&mut out, &ground, &d, &WINXP, &regular, scale, false, Rect::new(0, 0, 800, 600));
    let mut cut = Framebuffer::new(400, 570, 0);
    cut.blit(&out, 0, 0);
    cut
}

/// The Programs menu of `theme` with programs named in Chinese, Japanese and Korean, the second
/// entry under the pointer.
fn programs_menu(theme: &Theme, era: Era) -> Framebuffer {
    let (regular, bold) = letters(theme);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let mut programs = Folder::default();
    for folder in ["附件", "ゲーム", "StartUp"] {
        programs.folder_mut(&[folder]);
    }
    for name in ["记事本", "メモ帳", "計算機", "한글 워드프로세서", "Windows Explorer"] {
        programs.add(&[], Program { name: name.to_string(), target: String::new() });
    }
    let group = bevel_core::icons::program_group(era);
    let mut menu = programs.menu(Some(&group), |_| Some(square(16, 0xFFFF00)));
    menu.hover = Some(1);
    let layout = paint::layout_menu(theme, &fonts, &menu, MenuStyle::Cascade, 480);
    let mut fb = Framebuffer::new(layout.width, layout.height, 0);
    paint::paint_menu(&mut fb, theme, &fonts, &menu, MenuStyle::Cascade, &layout);
    fb
}

/// A minimal PNG (stored, not compressed): no crate needed.
fn png(fb: &Framebuffer) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let mut raw = Vec::new();
    for y in 0..fb.height {
        raw.push(0);
        for x in 0..fb.width {
            let p = fb.get(x, y);
            raw.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (k, block) in blocks.iter().enumerate() {
        z.push(u8::from(k + 1 == blocks.len()));
        let n = block.len() as u16;
        z.extend(n.to_le_bytes());
        z.extend((!n).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend((fb.width as u32).to_be_bytes());
    head.extend((fb.height as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn write(name: &str, fb: &Framebuffer) {
    let dir = out_dir();
    std::fs::write(dir.join(format!("{name}.png")), png(fb)).expect("a preview picture");
    let big = bevel_core::scale::upscale(fb, 2);
    std::fs::write(dir.join(format!("{name}-x2.png")), png(&big)).expect("a preview picture");
}

#[test]
#[ignore = "this PC's fonts: writes private/probes/cjk/preview"]
fn write_cjk_previews() {
    bevel_winkit::font::extra::install();
    let w95_16 = bevel_core::theme::theme_in(Era::Win95, Depth::Sixteen);
    write("bar-95", &bar(&WIN95, 640));
    write("bar-2000", &bar(&WIN2000, 640));
    write("bar-xp", &bar(&WINXP, 800));
    write("bar-95-16-colors", &bar(w95_16, 640));
    // Vista's bar: its titles in the stored Segoe UI with ClearType, the fetched ones too.
    write("bar-vista", &bar(&bevel_core::theme::WINVISTA, 800));
    write("desktop-95", &desktop(&WIN95, Era::Win95, 0x008080));
    write("desktop-2000", &desktop(&WIN2000, Era::Win2000, 0x3A6EA5));
    write("desktop-95-16-colors", &desktop(w95_16, Era::Win95, 0x008080));
    write("desktop-xp", &desktop_xp());
    write("folder-details-95", &folder(&WIN95, Era::Win95, false));
    write("folder-explorer-2000", &folder(&WIN2000, Era::Win2000, true));
    write("folder-details-xp", &folder_xp());
    write("programs-menu-98", &programs_menu(&bevel_core::theme::WIN98, Era::Win98));
    write("programs-menu-2000", &programs_menu(&WIN2000, Era::Win2000));
    let (kept, missing) = bevel_core::text::extra::kept();
    println!("{kept} characters kept, {missing} that no font has");
    assert!(kept > 0, "this PC drew none of the characters");
}
