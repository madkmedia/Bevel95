//! Notepad's Windows side. Notepad itself (its window, text, keys and menus) is `bevel_core::notepad`,
//! Windows 98's NOTEPAD.EXE as measured on the owner's Reference PC; the window host, the menus and
//! the look come from `bevel_winkit`, shared with the bar and the other programs (decisions.md,
//! "Notepad"). Several can be open at once, as the real one.
#![windows_subsystem = "windows"]

mod boxes;
mod files;

use std::cell::Cell;

use bevel_core::notepad::menus::{self, Command};
use bevel_core::notepad::settings::Settings;
use bevel_core::notepad::window::{MIN_SIZE, Now};
use bevel_core::notepad::{NotepadWindow, Part};
use bevel_core::paint::MenuStyle;
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::menu::{self, Outcome, Request};
use bevel_winkit::{look, state_file};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsZoomed, KillTimer, PostMessageW, SW_MINIMIZE, SetTimer, ShowWindow, WINDOWPLACEMENT, WM_CLOSE,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
};

/// Notepad's window and what belongs to it.
pub(crate) struct Notepad {
    form: NotepadWindow,
    settings: Settings,
    scale: bevel_core::scale::Scale,
    /// The file as it was when read or saved (its size and time): Save does not write over a file
    /// another program changed meanwhile.
    stamp: Option<files::Stamp>,
}

/// The timer that measures Word Wrap's rows in the background (1 is the kit's caret).
const WRAP_TIMER: usize = 2;
/// The timer that scrolls a selection held past the text's edge.
const DRAG_TIMER: usize = 3;

thread_local! {
    static OWN_HWND: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static WRAPPING: Cell<bool> = const { Cell::new(false) };
    static DRAGGING: Cell<bool> = const { Cell::new(false) };
}

fn set_timer(id: usize, ms: u32, on: bool, flag: &'static std::thread::LocalKey<Cell<bool>>) {
    if on == flag.with(Cell::get) {
        return;
    }
    flag.with(|f| f.set(on));
    let hwnd = OWN_HWND.with(Cell::get);
    if hwnd.is_null() {
        return;
    }
    // SAFETY: our own window and its own timer ids.
    unsafe {
        if on {
            SetTimer(hwnd, id, ms, None);
        } else {
            KillTimer(hwnd, id);
        }
    }
}

/// Closes Notepad for good (after the question, or when nothing changed).
pub(crate) fn really_close() {
    kit::close::<Notepad>();
}

impl Hosted for Notepad {
    type F = NotepadWindow;

    fn form(&self) -> &NotepadWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut NotepadWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Notepad>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Maximize => kit::toggle_maximize::<Notepad>(),
            Part::Close => files::leave_then(files::After::Exit, false),
            Part::Menu(first) => menu_bar(first),
            Part::Icon => menu::track_window::<Notepad>(Part::Icon, |f| f.era, false, false),
            Part::TitleMenu => menu::track_window::<Notepad>(Part::Icon, |f| f.era, true, false),
            Part::KeyMenu => menu::track_window::<Notepad>(Part::Icon, |f| f.era, false, true),
            Part::Ask(command) => run(command),
            _ => {}
        }
    }
    fn timer(&mut self, id: usize) -> bool {
        match id {
            WRAP_TIMER => {
                // About 4 MB of lines a tick: the rest of a large file measured while it shows.
                let more = self.form.text.measure_some(4 * 1024 * 1024);
                if !more {
                    self.input_changed();
                }
                true
            }
            DRAG_TIMER => {
                let moved = self.form.drag_tick();
                if !moved {
                    self.input_changed();
                }
                moved
            }
            _ => false,
        }
    }
    /// After each input: the background timers run exactly while they have work.
    fn input_changed(&mut self) {
        set_timer(WRAP_TIMER, 15, self.form.text.wrap_pending(), &WRAPPING);
        set_timer(DRAG_TIMER, 50, self.form.dragging_outside(), &DRAGGING);
    }
    /// Alt+F4, the window menu's Close, the taskbar's Close: the same question as Exit.
    fn request_close() {
        files::leave_then(files::After::Exit, true);
    }
    /// Windows is ending: with changed text Notepad says not yet and asks its question (Windows
    /// shows that Notepad keeps it from ending; the person answers, or ends anyway in Windows' own
    /// screen); unchanged text lets Windows end.
    fn query_end_session(&mut self) -> bool {
        if !self.form.modified() {
            return true;
        }
        let hwnd = OWN_HWND.with(Cell::get);
        if !hwnd.is_null() {
            // SAFETY: our own window; the question opens when the message comes back.
            unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        }
        log("Notepad: Windows asked to end with changed text; the question was asked first");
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
    fn look_changed() {
        let (era, paints) = look::load();
        kit::with::<Notepad, _>(|p| {
            p.form.set_look(era, paints.theme.colors.luna);
            p.scale = paints.scale;
        });
        kit::retheme_with::<Notepad>(paints, |w, h, old| on_screen((old.left, old.top), w, h));
    }
}

fn settings_path() -> std::path::PathBuf {
    data_dir().join("notepad.txt")
}

fn remember_window(p: &mut Notepad, hwnd: HWND) {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: our own window and a correctly sized structure.
    let (read, zoomed) = unsafe { (GetWindowPlacement(hwnd, &mut place) != 0, IsZoomed(hwnd) != 0) };
    if read {
        let r = place.rcNormalPosition;
        let s = p.scale;
        p.settings.window = Some((r.left, r.top, s.old_cover(r.right - r.left), s.old_cover(r.bottom - r.top)));
    }
    p.settings.maximized = zoomed;
    p.settings.word_wrap = p.form.wrap;
    p.settings.status_bar = p.form.status_bar;
}

fn save(p: &mut Notepad) {
    let path = settings_path();
    if let Err(e) = state_file::save(&path, &p.settings.to_text())
        && !state_file::is_read_only(&e)
    {
        log(&format!("Notepad: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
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

pub(crate) fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0.saturating_add(w), bottom: at.1.saturating_add(h) });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

/// The PC's local time, for Time/Date.
fn now() -> Now {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetLocalTime(&mut t) };
    Now { hour: u32::from(t.wHour), minute: u32::from(t.wMinute), day: u32::from(t.wDay), month: u32::from(t.wMonth), year: u32::from(t.wYear) }
}

/// Carries out a command of the menus or a shortcut key.
fn run(command: Command) {
    use files::After;
    match command {
        Command::New => return files::leave_then(After::New, false),
        Command::Open => return files::leave_then(After::Open, false),
        Command::Save => return files::save(None),
        Command::SaveAs => return files::save_as(None),
        Command::Exit => return files::leave_then(After::Exit, false),
        Command::About => return boxes::about(),
        Command::Find => return boxes::find(false),
        Command::Replace => return boxes::find(true),
        Command::GoTo => return boxes::go_to(),
        c if c.later() => {
            let edition = kit::with::<Notepad, _>(|p| p.form.edition).unwrap_or(bevel_core::notepad::Edition::Win98);
            return files::message(&bevel_core::notepad::window::not_yet(c, edition));
        }
        Command::FindNext => return boxes::find_next(),
        Command::TimeDate => {
            let edition = kit::with::<Notepad, _>(|p| p.form.edition).unwrap_or(bevel_core::notepad::Edition::Win98);
            let text = bevel_core::notepad::window::time_date_in(edition, now());
            return kit::update::<Notepad>(|p| {
                p.form.insert_text(&text);
            });
        }
        _ => {}
    }
    // The window's own commands; Cut, Copy and Paste reach the person's clipboard through the kit.
    let effects = kit::with::<Notepad, _>(|p| p.form.command(command)).unwrap_or_default();
    for e in effects {
        match e {
            bevel_core::kit::Effect::Copy => {
                if let (Some(text), Some(hwnd)) = (kit::with::<Notepad, _>(|p| bevel_core::kit::Form::take_copy(&mut p.form)).flatten(), kit::hwnd::<Notepad>()) {
                    bevel_winkit::clipboard::set_text(hwnd, &text);
                }
            }
            bevel_core::kit::Effect::Paste => {
                if let Some(text) = kit::clipboard_text() {
                    kit::update::<Notepad>(|p| bevel_core::kit::Form::paste(&mut p.form, &text));
                }
            }
            _ => {}
        }
    }
    kit::update::<Notepad>(|_| {});
}

/// The menu bar: title `first`'s menu, then the others as the arrows or the pointer go to them.
fn menu_bar(first: usize) {
    let (Some(hwnd), Some(look)) = (kit::hwnd::<Notepad>(), kit::look_of::<Notepad>()) else { return };
    let scale = look.scale;
    let mut title = first;
    let has_text = kit::clipboard_text().is_some_and(|t| !t.is_empty());
    let count = kit::with::<Notepad, _>(|p| p.form.titles().len()).unwrap_or(0);
    loop {
        let Some((rows, m, rects)) = kit::with::<Notepad, _>(|p| {
            p.form.show_menu(Some(title));
            p.form.clipboard_has_text = has_text;
            let rows = p.form.menu_rows(title);
            let m = p.form.rows_menu(rows);
            let rects: Vec<_> = (0..count).filter_map(|i| p.form.title_rect(i).map(|r| (i, r))).collect();
            (rows, m, rects)
        }) else {
            return;
        };
        kit::update::<Notepad>(|_| {});
        let (ox, oy) = kit::origin_of::<Notepad>();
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
        let end = menu::track_cascade(&look, request, &|_| None, |_, _| {});
        if let Some((i, _)) = end.chosen {
            kit::update::<Notepad>(|p| p.form.show_menu(None));
            if let Some(c) = menus::command(rows, i) {
                run(c);
            }
            return;
        }
        let ended = end.ended;
        match ended.outcome {
            Outcome::Title(other) => {
                kit::update::<Notepad>(|p| p.form.reached_by_keyboard(false));
                title = other;
            }
            Outcome::Previous | Outcome::Next => {
                kit::update::<Notepad>(|p| p.form.reached_by_keyboard(true));
                title = if ended.outcome == Outcome::Next { (title + 1) % count } else { (title + count - 1) % count };
            }
            Outcome::Escaped => {
                kit::update::<Notepad>(|p| p.form.back_to_bar(title));
                return;
            }
            Outcome::Left | Outcome::Chosen(_) => break,
            Outcome::Cancelled => {
                if let Some(msg) = ended.pending {
                    let clicked = (msg.hwnd == hwnd && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK))
                        .then(|| {
                            let (x, y) = bevel_winkit::util::point(msg.lParam);
                            kit::with::<Notepad, _>(|p| (0..count).find(|&i| p.form.title_rect(i).is_some_and(|r| r.contains(scale.old(x) - ox, scale.old(y) - oy))))
                                .flatten()
                        })
                        .flatten();
                    match clicked {
                        Some(other) if other != title => {
                            kit::update::<Notepad>(|p| p.form.reached_by_keyboard(false));
                            title = other;
                            continue;
                        }
                        None => {
                            kit::update::<Notepad>(|p| p.form.show_menu(None));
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
    kit::update::<Notepad>(|p| p.form.show_menu(None));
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
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    // A reading or saving thread that panics gives the window back (the text can be saved).
    bevel_winkit::off_thread::on_failure(files::work_failed);
    look::dpi_aware();
    let (era, paints) = look::load();
    let settings = Settings::parse(&state_file::load(&settings_path()).text().unwrap_or_default());
    let scale = paints.scale;
    let mut form = NotepadWindow::new(era, bevel_core::notepad::window_icon_in(era, 16));
    form.set_look(era, paints.theme.colors.luna);
    form.status_bar = settings.status_bar;
    let (size, at) = match settings.window {
        Some((x, y, w, h)) => ((w.max(MIN_SIZE.0), h.max(MIN_SIZE.1)), Some((x, y))),
        None => (form.edition.first_window(), None),
    };
    form.set_size(size, false);
    if settings.word_wrap {
        form.set_wrap(true);
    }
    let maximized = settings.maximized;
    let kind = Kind::ResizableProgram { small: Some(bevel_core::notepad::window_icon_in(era, 16)), big: Some(bevel_core::notepad::window_icon_in(era, 32)) };
    // A first start: 98's 600 x 411 near the work area's corner (98's came at Windows' next cascade
    // place: (4, 0) on its first start); after that the window as it was.
    let place = move |w: i32, h: i32| {
        let work = look::main_screen().0;
        on_screen(at.unwrap_or((work.left + scale.at(4), work.top)), w, h)
    };
    let Some(hwnd) = kit::open_as(kind, Notepad { form, settings, scale, stamp: None }, paints, place) else {
        log("Notepad: its window could not be made");
        return;
    };
    OWN_HWND.with(|h| h.set(hwnd));
    if maximized {
        kit::toggle_maximize::<Notepad>();
    }
    files::show_title();
    if let Some(path) = opening {
        files::read(path);
    }
    kit::run_until_closed::<Notepad>();
}
