//! Paint's Windows side. Paint itself (its window, tools, picture and menus) is
//! `bevel_core::paint_app`, Windows 98's MSPAINT.EXE as measured on the owner's Reference PC; the
//! window host, the menus and the look come from `bevel_winkit`, shared with the bar and the other
//! programs (decisions.md, "Paint").
//!
//! It keeps what 98's kept in the registry (the window's place, the last picture's size, which
//! bars show) in paint.txt next to settings.txt. Like the real one, several can be open at once.
#![windows_subsystem = "windows"]

mod boxes;
mod files;

use bevel_core::paint_app::dialogs::PaintDialog;

use bevel_core::paint::MenuStyle;
use bevel_core::paint_app::menus::{self, Row};
use bevel_core::paint_app::settings::Settings;
use bevel_core::paint_app::{Command, MIN_SIZE, PaintWindow, Part, art};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::menu::{self, Outcome, Request};
use bevel_winkit::{look, state_file};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use std::cell::Cell;
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsZoomed, SW_MINIMIZE, ShowWindow, WINDOWPLACEMENT, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
};

/// Paint's window and what belongs to it.
pub(crate) struct Paint {
    form: PaintWindow,
    settings: Settings,
    scale: bevel_core::scale::Scale,
}

/// The Airbrush's timer id (1 is the kit's caret).
const SPRAY_TIMER: usize = 2;

thread_local! {
    /// Paint's main window (for its Airbrush timer, set while the window is borrowed).
    static OWN_HWND: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static SPRAYING: Cell<bool> = const { Cell::new(false) };
}

/// Closes Paint for good (after the question, or when nothing changed).
pub(crate) fn really_close() {
    kit::close::<Paint>();
}

impl Hosted for Paint {
    type F = PaintWindow;

    fn form(&self) -> &PaintWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut PaintWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Paint>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Maximize => kit::toggle_maximize::<Paint>(),
            Part::Close => files::leave_then(files::After::Exit, false),
            Part::Menu(first) => menu_bar(first),
            Part::Icon => menu::track_window::<Paint>(Part::Icon, |f| f.era, false, false),
            Part::TitleMenu => menu::track_window::<Paint>(Part::Icon, |f| f.era, true, false),
            Part::KeyMenu => menu::track_window::<Paint>(Part::Icon, |f| f.era, false, true),
            Part::Ask(command) => run(command),
            _ => {}
        }
    }
    /// The Airbrush's timer (`SPRAY_TIMER`, set only while it is held): it keeps spraying.
    fn timer(&mut self, id: usize) -> bool {
        if id != SPRAY_TIMER {
            return false;
        }
        if self.form.spray_tick() {
            return true;
        }
        // Let go without an input this window heard (the button came up elsewhere): it stops.
        self.input_changed();
        false
    }
    /// After each input: the Airbrush's timer runs exactly while the Airbrush is held.
    fn input_changed(&mut self) {
        let want = self.form.spraying();
        if want != SPRAYING.with(Cell::get) {
            SPRAYING.with(|s| s.set(want));
            let hwnd = OWN_HWND.with(Cell::get);
            if !hwnd.is_null() {
                // SAFETY: our own window and its own timer id.
                unsafe {
                    if want {
                        SetTimer(hwnd, SPRAY_TIMER, bevel_core::paint_app::tools::SPRAY_TICK_MS, None);
                    } else {
                        KillTimer(hwnd, SPRAY_TIMER);
                    }
                }
            }
        }
    }
    /// Alt+F4, the window menu's Close, the taskbar's Close: the same question as Exit.
    fn request_close() {
        files::leave_then(files::After::Exit, true);
    }
    /// Windows is ending: with an unsaved drawing (unfinished shapes included) Paint says not yet
    /// and asks its question, as Notepad does (the review of 2026-12-01, finding 2).
    fn query_end_session(&mut self) -> bool {
        if !self.form.modified() {
            return true;
        }
        let hwnd = OWN_HWND.with(Cell::get);
        if !hwnd.is_null() {
            // SAFETY: our own window; the question opens when the message comes back.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0) };
        }
        log("Paint: Windows asked to end with an unsaved picture; the question was asked first");
        false
    }
    fn resized(&mut self, size: (i32, i32), maximized: bool) {
        self.form.set_size(size, maximized);
    }
    fn minimum_size(&self) -> (i32, i32) {
        MIN_SIZE
    }
    fn closing(&mut self, hwnd: HWND) {
        remember_window(self, hwnd);
        save(self);
    }
    /// The bar changed its look or size: Paint follows (the picture stays).
    fn look_changed() {
        let (era, paints) = look::load();
        let maximized = kit::hwnd::<Paint>().and_then(|hwnd| {
            let mut r = RECT::default();
            // SAFETY: queries our own window into a local rectangle.
            (unsafe { IsZoomed(hwnd) != 0 && GetWindowRect(hwnd, &mut r) != 0 }).then_some(r)
        });
        kit::with::<Paint, _>(|p| {
            p.form.set_look(era, paints.theme.colors.luna);
            p.scale = paints.scale;
            p.form.screen_w = screen_width(paints.scale);
            if let Some(r) = maximized {
                let s = p.scale;
                p.form.set_size((s.old_cover(r.right - r.left), s.old_cover(r.bottom - r.top)), true);
            }
        });
        kit::retheme_with::<Paint>(paints, |w, h, old| on_screen((old.left, old.top), w, h));
    }
}

/// The settings file, next to Bevel95's settings.txt.
fn settings_path() -> std::path::PathBuf {
    data_dir().join("paint.txt")
}

/// What Paint remembers of its window when it closes: its restored place (its corner in screen
/// pixels, its size in 1x pixels, so that another size of Bevel95 keeps the same window), whether
/// it was maximized, and the picture's size and the bars as they are.
fn remember_window(p: &mut Paint, hwnd: HWND) {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: our own window and a correctly sized structure.
    let (read, zoomed) = unsafe { (GetWindowPlacement(hwnd, &mut place) != 0, IsZoomed(hwnd) != 0) };
    if read {
        let r = place.rcNormalPosition;
        let s = p.scale;
        p.settings.window = Some((r.left, r.top, s.old_cover(r.right - r.left), s.old_cover(r.bottom - r.top)));
    }
    p.settings.maximized = zoomed;
    p.settings.picture = (p.form.picture.w, p.form.picture.h);
    p.settings.tool_box = p.form.tool_box;
    p.settings.color_box = p.form.color_box;
    p.settings.status_bar = p.form.status_bar;
    p.settings.recent = p.form.recent.clone();
    p.settings.text_toolbar = p.form.text_toolbar;
    let t = p.form.text_style;
    p.settings.text = (t.size, t.bold, t.underline);
}

fn save(p: &mut Paint) {
    let path = settings_path();
    if let Err(e) = state_file::save(&path, &p.settings.to_text())
        && !state_file::is_read_only(&e)
    {
        log(&format!("Paint: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
    }
}

/// The part of the screen a window may use, of the screen nearest `wanted`.
pub(crate) fn work_area(wanted: &RECT) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid rectangle and out-pointer.
    if unsafe { GetMonitorInfoW(MonitorFromRect(wanted, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcWork
}

/// Where a window of `w` by `h` goes that wants to be at `at`: there, moved onto the nearest
/// screen if part of it would be off it.
fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0.saturating_add(w), bottom: at.1.saturating_add(h) });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

/// The main screen's width in 1x pixels (the status bar's first pane is a quarter of it at least,
/// as MFC made it of the screen's width).
fn screen_width(scale: bevel_core::scale::Scale) -> i32 {
    let work = look::main_screen().0;
    scale.old_fit(work.right - work.left)
}

/// Carries out a command of the menus or of a shortcut key.
fn run(command: Command) {
    use files::After;
    match command {
        Command::New => return files::leave_then(After::New, false),
        Command::Open => return files::leave_then(After::Open, false),
        Command::Recent(i) => {
            if let Some(path) = kit::with::<Paint, _>(|p| p.form.recent.get(i).cloned()).flatten() {
                files::leave_then(After::OpenPath(path), false);
            }
            return;
        }
        Command::Save => return files::save(None),
        Command::SaveAs => return files::save_as(None),
        Command::Exit => return files::leave_then(After::Exit, false),
        Command::FlipRotate => return boxes::dialog(|f| PaintDialog::flip_rotate(f.era)),
        Command::CustomZoom => return boxes::dialog(|f| PaintDialog::custom_zoom(f.era, f.zoom)),
        Command::Attributes => return boxes::dialog(|f| PaintDialog::attributes(f.era, (f.picture.w, f.picture.h))),
        Command::About => return boxes::about(),
        Command::ViewBitmap => return boxes::view_bitmap(),
        Command::WallpaperTiled | Command::WallpaperCentered => {
            // The picture as it is on the disk: what is drawn since the last save is not in it.
            return boxes::set_as_wallpaper(command == Command::WallpaperTiled);
        }
        Command::CopyTo => return files::copy_to(),
        Command::PasteFrom => return files::paste_from(),
        Command::Paste => return paste(),
        c if c.later() => {
            let edition = kit::with::<Paint, _>(|p| p.form.edition).unwrap_or(bevel_core::notepad::Edition::Win98);
            return files::message(&menus::not_yet(c, edition));
        }
        _ => {}
    }
    // Cut and Copy: Paint keeps the picture, and puts it on the person's clipboard for other
    // programs (CF_DIB, 24 bits), only when the person asked for it.
    if matches!(command, Command::Cut | Command::Copy) {
        let dib = kit::with::<Paint, _>(|p| p.form.selection_content().map(|s| bevel_core::paint_app::bmp::dib24(&s))).flatten();
        let written = match (dib, kit::hwnd::<Paint>()) {
            (Some(dib), Some(hwnd)) => bevel_winkit::clipboard::set_dib(hwnd, &dib),
            _ => false,
        };
        // Cut takes the selection away only once the clipboard holds it (an outside audit of
        // 2026-12-03): a write that failed (logged by the clipboard) leaves the picture as it was,
        // without a word, as Notepad's Cut.
        if command == Command::Cut && !written {
            log("Paint: Cut left the picture as it was (the clipboard was not written)");
            return;
        }
    }
    kit::update::<Paint>(|p| {
        if p.form.enabled(command) {
            p.form.command(command);
        }
    });
}

/// Edit > Paste: the picture on the person's clipboard (another program's or Paint's own copy),
/// read as a device-independent bitmap; without one, what Paint copied last. A picture larger
/// than Paint takes (4096 x 4096) is refused with Open's message.
fn paste() {
    match bevel_winkit::clipboard::dib() {
        Some(bytes) => match bevel_core::paint_app::bmp::read_dib(&bytes) {
            Some(picture) => kit::update::<Paint>(|p| {
                p.form.paste_picture(picture);
            }),
            None => {
                log("Paint: the clipboard's picture was not pasted (too large, or a kind Paint does not read)");
                files::message(bevel_core::paint_app::file::TOO_LARGE);
            }
        },
        None => kit::update::<Paint>(|p| {
            p.form.command(Command::Paste);
        }),
    }
}

/// The menu bar: title `first`'s menu, then the others as the arrows or the pointer go to them;
/// View's Zoom opens beside its entry. The status bar shows the highlighted entry's help.
fn menu_bar(first: usize) {
    let (Some(hwnd), Some(look)) = (kit::hwnd::<Paint>(), kit::look_of::<Paint>()) else { return };
    let scale = look.scale;
    let mut title = first;
    let count = kit::with::<Paint, _>(|p| p.form.titles().len()).unwrap_or(0);
    let edition = kit::with::<Paint, _>(|p| p.form.edition).unwrap_or(bevel_core::notepad::Edition::Win98);
    let has_picture = bevel_winkit::clipboard::has_picture();
    loop {
        let Some((rows, m, zoom, rects)) = kit::with::<Paint, _>(|p| {
            p.form.show_menu(Some(title));
            p.form.clipboard_has_picture = has_picture;
            let rows = p.form.menu_rows(title);
            let m = p.form.rows_menu(&rows);
            let zoom = p.form.rows_menu(menus::zoom_rows_in(p.form.edition));
            let rects: Vec<_> = (0..count).filter_map(|i| p.form.title_rect(i).map(|r| (i, r))).collect();
            (rows, m, zoom, rects)
        }) else {
            return;
        };
        kit::update::<Paint>(|_| {});
        let (ox, oy) = kit::origin_of::<Paint>();
        let mut window = RECT::default();
        // SAFETY: our hosted window and a valid out-pointer.
        unsafe { GetWindowRect(hwnd, &mut window) };
        let screen = |r: bevel_core::fb::Rect| RECT {
            left: window.left + scale.at(r.x + ox),
            top: window.top + scale.at(r.y + oy),
            right: window.left + scale.at(r.right() + ox),
            bottom: window.top + scale.at(r.bottom() + oy),
        };
        let Some(&(_, anchor)) = rects.iter().find(|&&(i, _)| i == title) else { break };
        let others: Vec<(usize, RECT)> = rects.iter().filter(|&&(i, _)| i != title).map(|&(i, r)| (i, screen(r))).collect();
        let place = screen(anchor);
        let request = Request { owner: hwnd, menu: m, style: MenuStyle::Popup, at: (place.left, place.bottom), above: Some(place.top), titles: &others };
        let zoom_rows = menus::zoom_rows_in(edition);
        let end = menu::track_cascade(
            &look,
            request,
            &|i| (rows.get(i) == Some(&Row::Zoom)).then(|| zoom.clone()),
            |i, sub| {
                let help = match sub {
                    Some(j) => menus::command(zoom_rows, j).map(|c| c.status_in(edition)),
                    None => menus::command(&rows, i).map(|c| c.status_in(edition)),
                };
                kit::update::<Paint>(|p| p.form.menu_help = help);
            },
        );
        kit::update::<Paint>(|p| p.form.menu_help = None);
        if let Some((i, sub)) = end.chosen {
            kit::update::<Paint>(|p| p.form.show_menu(None));
            let command = match sub {
                Some(j) => menus::command(zoom_rows, j),
                None => menus::command(&rows, i),
            };
            if let Some(c) = command {
                run(c);
            }
            return;
        }
        let ended = end.ended;
        match ended.outcome {
            Outcome::Title(other) => {
                kit::update::<Paint>(|p| p.form.reached_by_keyboard(false));
                title = other;
            }
            Outcome::Previous | Outcome::Next => {
                kit::update::<Paint>(|p| p.form.reached_by_keyboard(true));
                title = if ended.outcome == Outcome::Next { (title + 1) % count } else { (title + count - 1) % count };
            }
            Outcome::Escaped => {
                kit::update::<Paint>(|p| p.form.back_to_bar(title));
                return;
            }
            Outcome::Left | Outcome::Chosen(_) => break,
            Outcome::Cancelled => {
                if let Some(msg) = ended.pending {
                    // A click on another title opens its menu; any other click goes where it went.
                    let clicked = (msg.hwnd == hwnd && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK))
                        .then(|| {
                            let (x, y) = bevel_winkit::util::point(msg.lParam);
                            kit::with::<Paint, _>(|p| (0..count).find(|&i| p.form.title_rect(i).is_some_and(|r| r.contains(scale.old(x) - ox, scale.old(y) - oy))))
                                .flatten()
                        })
                        .flatten();
                    match clicked {
                        Some(other) if other != title => {
                            kit::update::<Paint>(|p| p.form.reached_by_keyboard(false));
                            title = other;
                            continue;
                        }
                        None => {
                            kit::update::<Paint>(|p| p.form.show_menu(None));
                            menu::dispatch(&msg);
                            return;
                        }
                        _ => {}
                    }
                }
                break;
            }
        }
    }
    kit::update::<Paint>(|p| p.form.show_menu(None));
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    if bevel_winkit::log::program_start().is_none() {
        return;
    }
    // A file on the command line, made whole before the working folder changes.
    let opening = files::from_command_line();
    // Never Bevel95's own folder as the working folder (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    // A panic on a worker thread closes the windows: none is left looking alive (decisions.md).
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    // A reading or saving thread that panics gives the window back (the picture can be saved).
    bevel_winkit::off_thread::on_failure(files::work_failed);
    look::dpi_aware();
    let (era, paints) = look::load();
    let settings = Settings::parse(&state_file::load(&settings_path()).text().unwrap_or_default());
    let scale = paints.scale;
    // 95's first picture is the screen's size (98's, 2000's and XP's 400 x 300: `paint/notes.md` section 11).
    let picture = if era == bevel_core::theme::Era::Win95 && settings.window.is_none() && settings.picture == bevel_core::paint_app::PICTURE_SIZE {
        let work = look::main_screen().0;
        let side = |n: i32| scale.old_fit(n).clamp(1, bevel_core::paint_app::settings::MAX_SIDE);
        (side(work.right - work.left), side(work.bottom - work.top))
    } else {
        settings.picture
    };
    let mut form = PaintWindow::new(era, picture);
    form.set_look(era, paints.theme.colors.luna);
    form.tool_box = settings.tool_box;
    form.color_box = settings.color_box;
    form.status_bar = settings.status_bar;
    form.recent = settings.recent.clone();
    form.text_toolbar = settings.text_toolbar;
    let (size, bold, underline) = settings.text;
    form.text_style = bevel_core::paint_app::text_tool::Style { size, bold, underline };
    form.screen_w = screen_width(scale);
    if let Some(n) = settings.undo_depth {
        form.history.set_depth(n);
    }
    // A first start: 98's 275 x 400 window at the screen's corner; after that the window as it was.
    let (size, at) = match settings.window {
        Some((x, y, w, h)) => ((w.max(MIN_SIZE.0), h.max(MIN_SIZE.1)), Some((x, y))),
        None => (bevel_core::paint_app::first_window(form.edition), None),
    };
    form.set_size(size, false);
    let maximized = settings.maximized;
    let kind = Kind::ResizableProgram { small: Some(art::window_icon_in(era, 16)), big: Some(art::window_icon_in(era, 32)) };
    let place = move |w: i32, h: i32| {
        let work = look::main_screen().0;
        on_screen(at.unwrap_or((work.left, work.top)), w, h)
    };
    let Some(hwnd) = kit::open_as(kind, Paint { form, settings, scale }, paints, place) else {
        log("Paint: its window could not be made");
        return;
    };
    OWN_HWND.with(|h| h.set(hwnd));
    if maximized {
        kit::toggle_maximize::<Paint>();
    }
    files::show_title();
    if let Some(path) = opening {
        files::read(path);
    }
    kit::run_until_closed::<Paint>();
}
