//! The translated golden pictures use the programs' stored alphabets and fixed samples of the
//! extra characters Windows draws on demand. Comparing them needs no fonts from the test PC.
//! Their writer is separate so changing a translation never redraws an English golden.
//!
//! To update these pictures on request, run the following from the repository root. The first
//! three commands are needed only for new letters or changed fonts, on Windows with those fonts.
//!
//! ```text
//! cargo test -p bevel-winkit --lib regenerate_translation_metrics -- --ignored
//! cargo test -p bevel-core --test golden -- --ignored --exact translated::request_translated_letters
//! cargo test -p bevel-winkit --lib regenerate_translation_glyphs -- --ignored
//! cargo test -p bevel-core --test golden -- --ignored --exact translated::write_translated_goldens
//! cargo test -p bevel-core --test golden -- --ignored --exact write_the_preview_page_only
//! ```

mod letters;

use super::*;
use bevel_core::language::{Language, tr};
use bevel_core::seven4::bar::Letters;
use bevel_core::theme::{BarStyle, WIN7, WINXP, WINXP_DIALOGS};
use bevel_core::{
    kit_corners, luna_masters, seven, seven_start, seven4, style_pictures, text, vista, xp_icons, xp_start, xp4,
};

/// Unlike the old 1252 fixtures, these include the Polish and Russian letters.
fn stored(theme: &Theme) -> (Font, Font) {
    let face = |bold| text::stored(theme.font_face, theme.font_px, bold).unwrap().with_period_glyphs();
    (face(false), face(true))
}

/// Crop the real bar to the button the painter laid out. XP's translated word can make it wider.
fn button(theme: &Theme, fonts: &Fonts, scale: Scale) -> Framebuffer {
    let mut fb = Framebuffer::new(WIDTH, theme.bar.height, 0);
    let bar = Bar::default();
    let mut draw = || paint::paint_bar(&mut fb, theme, fonts, &bar).start;
    let (place, painted) = match theme.bar_style {
        BarStyle::Xp if scale != Scale::ONE => {
            let (place, ops) = xp4::record(draw);
            (place, xp4::upscale(&fb, &ops, scale))
        }
        BarStyle::Seven if scale != Scale::ONE => {
            let (place, rec) = seven4::bar::record(draw);
            (place, seven4::bar::upscale(&rec.unwrap(), scale, Letters::Smooth))
        }
        _ => (draw(), scale.enlarge(&fb)),
    };
    part_of(&painted, scale.rect(place))
}

/// Vista's orb projects above its bar. Keep the cap too.
fn vista_button(scale: Scale) -> Framebuffer {
    let bar = vista_bar_scene(scale.quarters(), None, false);
    let h = scale.len(vista::H + vista::ORB_TOP_H);
    part_of(&bar, Rect::new(0, bar.height - h, scale.len(vista::ORB_W), h))
}

fn xp_menu(user: &str, fonts: &Fonts, scale: Scale) -> Framebuffer {
    use xp_icons::XpIcon;
    let program = |name: &str, which| (name.to_string(), Some(xp_icons::icon(which, 32)));
    let pinned =
        [program("Internet Explorer", XpIcon::InternetExplorer), program("Outlook Express", XpIcon::OutlookExpress)];
    let often = [
        program(tr("Windows Explorer"), XpIcon::WindowsExplorer),
        program(tr("Notepad"), XpIcon::Notepad),
        program(tr("Calculator"), XpIcon::Calculator),
        program(tr("Paint"), XpIcon::Paint),
        program(tr("Minesweeper"), XpIcon::Minesweeper),
        program(tr("Solitaire"), XpIcon::Solitaire),
    ];
    let mut menu = xp_start::menu(user, &pinned, &often);
    menu.show_keys = true;
    let layout = xp_start::layout(&menu);
    let under = Framebuffer::new(layout.width, layout.height, rgb(0x5791F5));
    let mut fb = under.clone();
    let ((), ops) = xp4::record(|| xp_start::paint(&mut fb, fonts, &menu, &layout));
    if scale == Scale::ONE { fb } else { xp4::upscale_on(&fb, &under, &ops, scale) }
}

fn seven_menu(user: &str, fonts: &Fonts, scale: Scale) -> Framebuffer {
    let programs = [
        (tr("Windows Explorer").into(), Some(style_pictures::seven_window(ClassicWindow::Folder, 32))),
        (tr("Notepad").into(), Some(style_pictures::seven_window(ClassicWindow::Notepad, 32))),
        ("Windows Media Player".into(), Some(style_pictures::seven_media_player(32))),
    ];
    let menu = seven_start::menu(user, &programs, 560, seven::Dpi::P100);
    let layout = seven_start::layout(&menu);
    let size = (layout.width, layout.height);
    let blue = rgb(0x3A6EA5);
    let mut fb = Framebuffer::new(size.0, size.1, blue);
    let ((), rec) = seven4::menu::record(|| seven_start::paint(&mut fb, fonts, &menu, &layout));
    if scale == Scale::ONE {
        return fb;
    }
    let (big, shares) = seven4::menu::upscale(&rec.unwrap(), scale, Letters::Smooth, size, &[], None);
    kit_corners::over(&big, &shares, blue)
}

fn xp_shutdown(fonts: &Fonts, scale: Scale) -> Framebuffer {
    let mut d = Dialog::new_xp(DialogKind::ShutDown);
    d.show_keys = true;
    let layout = dialog::layout(&d);
    let mut fb = Framebuffer::new(layout.width, layout.height, 0);
    let ((), ops) = luna_masters::parts(scale != Scale::ONE, || {
        dialog::paint_dialog(&mut fb, &WINXP_DIALOGS, fonts, &d, &layout);
    });
    let mut big = scale.enlarge(&fb);
    luna_masters::lay_masters(&mut big, &fb, &ops, scale);
    big
}

fn pictures(lang: Language) -> Vec<(String, Framebuffer)> {
    // Sample account names exercise XP's smoothed user name as well as the menu fonts.
    let user = match lang {
        Language::Ru => "Анна",
        Language::Pl => "Łukasz",
        Language::ZhCn => "王伟",
        Language::ZhTw => "陳怡君",
        Language::Ja => "田中",
        Language::Es => "Inés",
        Language::PtBr => "João",
        Language::PtPt => "Inês",
        Language::Sv => "Åsa",
        Language::He => "יעל",
        Language::Fr => "Éloïse",
        Language::De => "Jörg",
        _ => unreachable!(),
    };
    let (ms, ms_bold) = stored(&WIN95);
    let (tahoma, tahoma_bold) = stored(&WIN2000);
    let classic = Fonts { regular: &ms, bold: &ms_bold };
    let later = Fonts { regular: &tahoma, bold: &tahoma_bold };
    let (xp_face, xp_bold) = (tahoma.clone().with_xp_letters(), tahoma_bold.clone().with_xp_letters());
    let xp_fonts = Fonts { regular: &xp_face, bold: &xp_bold };
    let mut menu = start::menu(Era::Win95, StartOptions::default(), user, |e| icons::start_icon(Era::Win95, e));
    menu.show_keys = true;
    let (win95, _) = menu_image(&WIN95, &classic, &menu, MenuStyle::Start);
    let win2000 = dialog_scene(&WIN2000, &later, DialogKind::ShutDown, Era::Win2000);
    let mut images = Vec::new();
    for size in [1, 2] {
        let scale = Scale::whole(size);
        let mut add = |scene: &str, image| images.push((format!("lang-{}-{scene}-{size}", lang.code()), image));
        // 3.1 has no Start button. Vista and 7 have one without lettering.
        let cjk = matches!(lang, Language::Ja | Language::ZhCn | Language::ZhTw);
        add(if cjk { "win95-button-clear" } else { "win95-button" }, button(&WIN95, &classic, scale));
        add(if cjk { "win98-button-clear" } else { "win98-button" }, button(&WIN98, &classic, scale));
        add("win2000-button", button(&WIN2000, &later, scale));
        let xp = if cjk && size == 1 { "winxp-button-clear" } else { "winxp-button" };
        add(xp, button(&WINXP, &xp_fonts, scale));
        add("vista-button", vista_button(scale));
        add("win7-button", button(&WIN7, &later, scale));
        add("win95-menu", scale.enlarge(&win95));
        add("winxp-menu", xp_menu(user, &xp_fonts, scale));
        add("win7-menu", seven_menu(user, &later, scale));
        add("win2000-shutdown", scale.enlarge(&win2000));
        let title = if lang == Language::Ja { "winxp-shutdown-bold" } else { "winxp-shutdown" };
        add(title, xp_shutdown(&xp_fonts, scale));
        add("win7-shutdown", seven_shut_down_scene(scale.quarters(), true, false));
    }
    let (one, two) = images.split_at(12);
    assert_eq!(one.len(), two.len(), "six Start buttons, three menus and three windows at each size");
    for ((name, small), (_, big)) in one.iter().zip(two) {
        assert_eq!((big.width, big.height), (2 * small.width, 2 * small.height), "{name}");
    }
    images
}

/// Retain the earlier pictures to guard the unmodified flag, bevel and XP background.
#[test]
fn the_start_button_changes_stay_within_the_word() {
    for lang in ["ja", "zh-CN", "zh-TW"] {
        for look in ["win95", "win98", "winxp"] {
            let xp = look == "winxp";
            for size in 1..=if xp { 1 } else { 2 } {
                let read = |suffix: &str| {
                    let name = format!("lang-{lang}-{look}-button{suffix}-{size}.png");
                    read_png(&test_dir("golden").join(name)).unwrap()
                };
                let (old, new) = (read(""), read("-clear"));
                let pad = if xp { 0 } else { 2 * size };
                assert_eq!((old.width + 2 * pad, old.height), (new.width, new.height));
                for y in 0..old.height {
                    for x in 0..old.width {
                        let offset = if xp {
                            if x >= 31 && x < old.width - 16 {
                                continue;
                            }
                            0
                        } else if x < 20 * size {
                            0
                        } else if x >= old.width - 3 * size {
                            2 * pad
                        } else {
                            pad
                        };
                        assert_eq!(old.get(x, y), new.get(x + offset, y), "{lang} {look} {x},{y}");
                    }
                }
            }
        }
    }
}

/// Keep the original as a check that only the Japanese title changed.
#[test]
fn the_rest_of_the_japanese_power_dialog_is_unchanged() {
    for size in [1, 2] {
        let read = |suffix: &str| {
            let path = test_dir("golden").join(format!("lang-ja-winxp-shutdown{suffix}-{size}.png"));
            read_png(&path).unwrap()
        };
        let (old, bold) = (read(""), read("-bold"));
        assert_eq!((old.width, old.height), (bold.width, bold.height));
        let title = Scale::whole(size).rect(Rect::new(10, 10, 250, 24));
        for y in 0..old.height {
            for x in 0..old.width {
                if !title.contains(x, y) {
                    assert_eq!(old.get(x, y), bold.get(x, y), "outside the title at {x},{y}");
                }
            }
        }
    }
}

/// The rule of 2026-12-20 ("text is never squeezed or stretched") in every language Bevel95 speaks
/// (2026-12-21, after the 7 and Vista dialogs got Tahoma's own sheets at every final size): no
/// line of the 7 and Vista dialogs (Shut Down, Run, About, Bevel95 Settings' first page, Taskbar
/// Properties), of the 7 bar or of the 7 Start menu is resampled at a quarter or a whole size. The
/// characters the stored sheets lack are measured (`with_metrics`), as Windows would fetch them.
#[test]
fn no_translated_line_of_the_seven_and_vista_surfaces_is_resampled() {
    use bevel_core::text::extra::fixtures::with_metrics;
    let (tahoma, tahoma_bold) = stored(&WIN2000);
    let later = Fonts { regular: &tahoma, bold: &tahoma_bold };
    let mut bad = Vec::new();
    for lang in Language::TRANSLATED {
        with_metrics(lang, || {
            for q in [6, 8, 10] {
                let scenes: Vec<(&str, Paint)> = vec![
                    ("7 shut down", Box::new(move || shut_down_scene(q, false, false, false, false))),
                    ("Vista shut down", Box::new(move || shut_down_scene(q, true, true, false, false))),
                    ("7 run", Box::new(move || framed_scene("run", q, false, false))),
                    ("7 about", Box::new(move || framed_scene("about", q, false, false))),
                    ("7 settings", Box::new(move || sheet_scene(q, properties::Sheet::Bevel95, 0, false, false, None))),
                    ("Vista taskbar properties", Box::new(move || sheet_scene(q, properties::Sheet::Taskbar, 0, true, true, None))),
                    ("7 bar", Box::new(move || seven_hd_scene(q, true, true, Letters::Smooth, None, false, false, 640))),
                ];
                let menu_lines = bevel_core::seven4::bar::record_letter_scales(|| seven_menu("Anna", &later, Scale::from_quarters(q))).1;
                let mut seen = menu_lines.len();
                for (name, paint) in scenes {
                    let lines = letter_scales_of(paint);
                    seen += lines.len();
                    for l in lines {
                        if l.f != 1.0 {
                            bad.push(format!("{} {name} at {q}/4: {:?} at {:.3}", lang.code(), l.text, l.f));
                        }
                    }
                }
                for l in menu_lines {
                    if l.f != 1.0 {
                        bad.push(format!("{} 7 Start menu at {q}/4: {:?} at {:.3}", lang.code(), l.text, l.f));
                    }
                }
                assert!(seen > 50, "{} at {q}/4: only {seen} lines drawn at the final size", lang.code());
            }
        });
    }
    assert!(bad.is_empty(), "{} lines resampled:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn translated_golden_images_match() {
    let images = Language::TRANSLATED.into_iter().flat_map(|lang| letters::language_fixture(lang, || pictures(lang)));
    compare_golden_images(images, "translated::write_translated_goldens");
}

#[test]
#[ignore = "records the extra characters the translated golden pictures need"]
fn request_translated_letters() {
    for lang in Language::TRANSLATED {
        letters::record(lang, || pictures(lang));
    }
}

#[test]
#[ignore = "writes only the translated golden pictures, on request"]
fn write_translated_goldens() {
    let dir = test_dir("golden");
    for lang in Language::TRANSLATED {
        for (name, fb) in letters::language_fixture(lang, || pictures(lang)) {
            let path = dir.join(format!("{name}.png"));
            if !path.exists() || std::env::var_os("BEVEL95_ONLY_NEW_GOLDENS").is_none() {
                write_png(&path, &fb);
            }
        }
    }
}

#[test]
fn french_start_keeps_the_margins_and_opens_at_the_requested_size() {
    start_keeps_the_margins_and_opens_at_the_requested_size(Language::Fr, "démarrer", "Éloïse");
}

/// German Windows said "Start" (XP "start"): the button is the English one.
#[test]
fn german_start_keeps_the_margins_and_opens_at_the_requested_size() {
    start_keeps_the_margins_and_opens_at_the_requested_size(Language::De, "start", "Jörg");
}

fn start_keeps_the_margins_and_opens_at_the_requested_size(lang: Language, start_word: &str, user: &str) {
    use bevel_core::language::with_language;
    use bevel_core::theme::WINVISTA;

    let screen = Rect::new(0, 0, 1366, 768);
    let scale = Scale::whole(2);
    let programs: Vec<_> = (1..=12).map(|i| (format!("App {i}"), None)).collect();
    let xp_title = text::stored("Tahoma", 17, true).unwrap();
    for theme in [&WIN95, &WIN98, &WIN2000, &WINXP, &WINVISTA, &WIN7] {
        let (regular, bold) = stored(if theme.bar_style == BarStyle::Classic { theme } else { &WIN2000 });
        let fonts = Fonts { regular: &regular, bold: &bold };
        let place = || paint::bar_layout(theme, &fonts, scale.old_fit(screen.w), &Bar::default()).start;
        let english = with_language(Language::En, place);
        bevel_core::text::extra::with_metrics(lang, || {
            let translated = place();
            if matches!(theme.bar_style, BarStyle::Classic | BarStyle::Xp) {
                let (title, key) = if theme.bar_style == BarStyle::Xp { (&xp_title, "start") } else { (&bold, "Start") };
                let word = tr(key);
                assert_eq!(word.to_lowercase(), start_word);
                let extra = title.measure(word) - title.measure(key);
                assert_eq!(extra > 0, word != key);
                assert_eq!(translated, Rect { w: english.w + extra, ..english });
                for q in [4, 6, 8] {
                    let size = Scale::from_quarters(q);
                    let hit = size.rect(translated);
                    let drawn = button(theme, &fonts, size);
                    assert_eq!((drawn.width, drawn.height), (hit.w, hit.h));
                    println!("{} at {}% button width {}", theme.slug, q * 25, hit.w);
                }
            } else {
                assert_eq!(translated, english);
            }

            // A full first column forces the XP, Vista and 7 menus to fit the actual space above the bar.
            let mut at = scale.rect(translated);
            at.y += screen.h - scale.len(theme.bar.height);
            let room = scale.old_fit(at.y);
            let (style, menu) = match theme.bar_style {
                BarStyle::Classic => (MenuStyle::Start, start::menu(theme.era, StartOptions::default(), user, |_| None)),
                BarStyle::Xp => (MenuStyle::XpStart, xp_start::menu_in(user, &programs[..2], &programs[2..8], room)),
                BarStyle::Seven => (MenuStyle::SevenStart, seven_start::menu(user, &programs, room, seven::Dpi::P100)),
                BarStyle::Vista => (MenuStyle::SevenStart, seven_start::vista_menu(user, &programs, room, false)),
                BarStyle::Win31 => unreachable!(),
            };
            let long = start::long_rule(theme.era, start::LongKind::Other, false);
            let (l, x, y) = start::place_start(theme, &fonts, theme.era, &menu, style, long, 0, scale, screen, at);
            if style == MenuStyle::SevenStart {
                assert_eq!(seven_start::fitted_scale(scale, l.width, screen.w), scale);
            }
            let (w, h) = (scale.len(l.width), scale.len(l.height));
            println!("{} menu {w} by {h} at {x}, {y} {:?} {:?}", theme.slug, menu.xp_fit, menu.seven);
            assert!(x >= 0 && x + w <= screen.w && y >= 0, "{}", theme.slug);
            assert_eq!(y + h, at.y, "{}", theme.slug);
        });
    }
}
