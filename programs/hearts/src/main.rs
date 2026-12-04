//! The Windows host for Hearts: the dealt table, its menus and dialogs.
#![windows_subsystem = "windows"]

mod dialogs;
mod instance;
mod menu;
mod sound;

use std::time::{SystemTime, UNIX_EPOCH};

use bevel_core::calculator::dialogs::{About, Part as AboutPart};
use bevel_core::hearts::form::{HeartsWindow, Part};
use bevel_core::hearts::menu::Command;
use bevel_core::theme::Era;
use bevel_winkit::help::{HelpViewer, Target};
use bevel_winkit::kit::{self, Hosted, Kind, Look};
use bevel_winkit::log::{data_dir, log, log_win32};
use bevel_winkit::look;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::SystemInformation::{GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, KillTimer, SW_MINIMIZE, ShowWindow};

const BEAT: usize = 2;

struct Game {
    form: HeartsWindow,
    /// The window's look, kept for the beat timer: it runs with the game
    /// itself lifted out of the kit's registry, so it cannot ask for the
    /// look there (dialogs.rs, `present`).
    look: kit::Look,
    /// The help book, as Minesweeper's Game keeps.
    help: HelpViewer,
    minimized: bool,
    scale: bevel_core::scale::Scale,
}

impl Game {
    /// The card sounds (mshearts.exe's RT_WAVE 401/402), gated by the
    /// Sound toggle (F8). The original plays them whatever the era's look.
    fn play_sound(&self, cue: sound::Cue) {
        if self.form.sound_on {
            sound::play(cue);
        }
    }
}

impl Hosted for Game {
    type F = HeartsWindow;

    fn form(&self) -> &HeartsWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut HeartsWindow {
        &mut self.form
    }

    fn activate(part: Part) {
        match part {
            Part::Menu(index) => menu::bar(index),
            Part::Icon => menu::system(false, false),
            Part::Ask(command) => run(command, true),
            Part::Close => kit::close::<Game>(),
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Game>() {
                    // SAFETY: this is our own top-level window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Board => {}
        }
    }

    fn timers() -> &'static [(usize, u32)] {
        // the 70 ms beat: the computer players answer one card at a time and
        // a taken trick waits its second on the same clock
        &[(BEAT, 70)]
    }

    fn timer(&mut self, id: usize) -> bool {
        if id != BEAT || self.minimized {
            return false;
        }
        // The game's sheet opens itself at the end of every hand (the
        // original's way of pausing between hands) and at the game's end.
        // Everything it needs comes from `self`: the timer runs with the
        // game lifted out of the kit's registry, where the by-kind calls
        // cannot reach (dialogs.rs, `present`).
        if matches!(
            self.form.phase,
            bevel_core::hearts::form::Phase::HandEnd | bevel_core::hearts::form::Phase::GameOver { .. }
        ) && !dialogs::is_open()
            && kit::hwnd::<Game>().is_some()
        {
            let over = matches!(self.form.phase, bevel_core::hearts::form::Phase::GameOver { .. });
            log(if over {
                "Hearts: the game is over; opening the score sheet"
            } else {
                "Hearts: the hand is over; opening the score sheet"
            });
            dialogs::open_score(
                self.look.clone(),
                self.form.era,
                kit::hwnd::<Game>().unwrap_or(std::ptr::null_mut()),
                self.form.names.clone(),
                self.form.history.clone(),
                over,
            );
        }
        self.form.tick();
        // the card sounds ride the beat: a heart or the queen just landed
        if let Some(cue) = self.form.take_cue() {
            self.play_sound(cue);
        }
        true
    }

    fn look_changed() {
        let (era, paints) = look::load();
        let changed = kit::with::<Game, _>(|game| {
            let changed = game.form.era != era;
            game.form.era = era;
            // a help book open in the old look goes away (Minesweeper's way)
            game.help.close();
            game.look = paints.clone();
            changed
        });
        if changed == Some(true) {
            kit::set_program_icons::<Game>(
                &bevel_core::hearts::art::icon(era, 16),
                &bevel_core::hearts::art::icon(era, 32),
            );
        }
        kit::retheme_with::<Game>(paints, |w, h, old| on_screen(old.left, old.top, w, h));
    }

    fn closing(&mut self, _hwnd: HWND) {
        self.help.close();
        sound::stop();
        // The state file carries what the original kept in its registry:
        // the person's name, the computer players', and the speed.
        let state = bevel_core::hearts::state::State {
            name: self.form.names[0].clone(),
            names: [self.form.names[1].clone(), self.form.names[2].clone(), self.form.names[3].clone()],
            speed: self.form.speed,
        };
        let path = settings_path();
        if let Err(e) = bevel_winkit::state_file::save(&path, &state.to_text())
            && !bevel_winkit::state_file::is_read_only(&e)
        {
            log(&format!("Hearts: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
        }
    }
}

fn run(command: Command, _keyboard: bool) {
    match command {
        Command::NewGame => {
            kit::update::<Game>(|game| game.form.new_game(bevel_core::hearts::game::time_seed()));
        }
        Command::Sound => kit::update::<Game>(|game| game.form.sound_on = !game.form.sound_on),
        Command::Score => {
            let Some((look, era, names, rows, game_over)) = dialogs::sheet_data() else {
                return;
            };
            let Some(owner) = kit::hwnd::<Game>() else { return };
            dialogs::open_score(look, era, owner, names, rows, game_over);
        }
        Command::Options => {
            let (Some(owner), Some(era)) =
                (kit::hwnd::<Game>(), kit::with::<Game, _>(|game| game.form.era))
            else {
                return;
            };
            dialogs::open_options(era, owner);
        }
        Command::HelpTopics => {
            let (Some(owner), Some(look)) = (kit::hwnd::<Game>(), kit::look_of::<Game>()) else {
                return;
            };
            if let Some(Err(error)) = kit::with::<Game, _>(|game| {
                let era = game.form.era;
                let scale = look.scale;
                game.help.show(owner, era, scale, bevel_core::hearts::help_catalog::catalog(era), Target::Contents)
            }) {
                log(&format!("Hearts Help could not open: {error}"));
            }
        }
        Command::Exit => kit::close::<Game>(),
        Command::Quote => {
            let (Some(look), Some(era)) = (kit::look_of::<Game>(), kit::with::<Game, _>(|game| game.form.era)) else {
                return;
            };
            dialogs::open_quote(look, era);
        }
        Command::About => about(kit::with::<Game, _>(|game| game.form.era).unwrap_or(Era::Win98)),
    }
}

fn work_area(rect: &RECT) -> windows_sys::Win32::Graphics::Gdi::MONITORINFO {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
    };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: rect and info both refer to valid data on the current thread.
    if unsafe { GetMonitorInfoW(MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        info.rcWork = look::main_screen().0;
        info.rcMonitor = info.rcWork;
    }
    info
}

fn on_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT {
        left: x,
        top: y,
        right: x.saturating_add(w),
        bottom: y.saturating_add(h),
    });
    let r = work.rcWork;
    (x.min(r.right - w).max(r.left), y.min(r.bottom - h).max(r.top))
}

fn deal_clock() -> u32 {
    // SAFETY: this query takes no pointers. The 2001 game seeded from time(0).
    unsafe { GetTickCount() }
}

/// The state file, hearts.txt in the program's profile folder (the
/// original's registry fields' equivalent).
fn settings_path() -> std::path::PathBuf {
    data_dir().join("hearts.txt")
}

/// Applies the state file at startup: the person's name, the computer
/// players' and the speed — the welcome then offers the remembered name.
fn apply_state(form: &mut HeartsWindow) {
    let state = bevel_core::hearts::state::State::parse(
        &bevel_winkit::state_file::load(&settings_path()).text().unwrap_or_default(),
    );
    if !state.name.is_empty() {
        form.names[0] = state.name;
    }
    form.names[1] = state.names[0].clone();
    form.names[2] = state.names[1].clone();
    form.names[3] = state.names[2].clone();
    form.speed = state.speed;
}

/// The physical memory the shell About's row reports, as the other
/// programs' About boxes show it.
fn physical_kib() -> Option<u64> {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the structure's size is set and the buffer is writable.
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys / 1024)
}

/// The shell's About box for Hearts (the original calls ShellAbout):
/// its name, its title and its picture.
struct AboutBox {
    form: About,
}

impl Hosted for AboutBox {
    type F = About;

    fn form(&self) -> &About {
        &self.form
    }
    fn form_mut(&mut self) -> &mut About {
        &mut self.form
    }
    fn request_close() {
        kit::close::<AboutBox>();
    }
    fn activate(part: AboutPart) {
        if matches!(part, AboutPart::Ok | AboutPart::Close) {
            kit::close::<AboutBox>();
        }
    }
}

/// The Win9x System Resources row, generated: Windows 9x measured the
/// free share of the system's USER and GDI heaps; the modern stand-in is
/// this process's GUI objects against Windows' per-process quota of ten
/// thousand of each (the figure moves as dialogs and bitmaps open).
fn resources_free_percent() -> u32 {
    // winuser.h's GetGuiResources flags: GR_GDIOBJECTS 0, GR_USEROBJECTS 1.
    const GR_GDIOBJECTS: u32 = 0;
    const GR_USEROBJECTS: u32 = 1;
    // SAFETY: plain queries with our own pseudo process handle.
    let gdi = unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
    let user = unsafe { GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS) };
    let used = gdi.max(user).min(10_000);
    100 - used / 100
}

fn about(era: Era) {
    let (Some(owner), Some(look)) = (kit::hwnd::<Game>(), kit::look_of::<Game>()) else { return };
    let resources = format!("{}% Free", resources_free_percent());
    let about = About::for_program(
        era,
        physical_kib(),
        "Hearts Network",
        "About Hearts Network",
        bevel_core::hearts::art::suits_icon(32),
        resources,
    );
    let look_for_place = look.clone();
    let placed = kit::open_as(Kind::Dialog { owner }, AboutBox { form: about }, look, |w, h| {
        let _ = look_for_place;
        let mut r = RECT::default();
        // SAFETY: queries our own window and writes to a local rectangle.
        if unsafe { GetWindowRect(owner, &mut r) } != 0 {
            ((r.left + (r.right - r.left - w) / 2), (r.top + (r.bottom - r.top - h) / 2))
        } else {
            (0, 0)
        }
    });
    if placed.is_none() {
        log("Hearts: About could not be shown");
    }
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    if bevel_winkit::log::program_start().is_none() {
        return;
    }
    // Never Bevel95's own folder as the working folder (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    // A panic on a worker thread closes the windows: none is left looking alive (decisions.md).
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    // HEARTS_NO_DPI=1 skips per-monitor DPI awareness: wine's per-window
    // DPI contexts (create_window_handle fixme) have shown input quirks
    if std::env::var("HEARTS_NO_DPI").is_err() {
        look::dpi_aware();
    }
    let (era, paints) = look::load();
    if instance::existing(era) {
        return;
    }
    let seed = std::env::var("HEARTS_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or_else(deal_clock);
    let mut form = HeartsWindow::new(seed, ["You".into(), "Pauline".into(), "Michele".into(), "Ben".into()]);
    apply_state(&mut form);
    let kind = Kind::Program {
        small: Some(bevel_core::hearts::art::icon(era, 16)),
        big: Some(bevel_core::hearts::art::icon(era, 32)),
    };
    let game = Game { form, look: paints.clone(), help: HelpViewer::default(), minimized: false, scale: paints.scale };
    let welcome_look = paints.clone();
    let Some(hwnd) = kit::open_as(kind, game, paints, |w, h| on_screen(0, 0, w, h)) else {
        log("Hearts: could not open its main window");
        return;
    };
    instance::ready(hwnd);
    // The welcome dialog is the program's front door (the original opens
    // it at every start); its OK deals the first hand.
    dialogs::open_welcome(welcome_look, era, hwnd);
    kit::run_until_closed::<Game>();
}

