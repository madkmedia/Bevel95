//! The Windows host for Hearts: the dealt table, its menus and dialogs.
#![windows_subsystem = "windows"]

mod instance;
mod menu;

use std::time::{SystemTime, UNIX_EPOCH};

use bevel_core::hearts::form::{HeartsWindow, Part};
use bevel_core::hearts::menu::Command;
use bevel_core::theme::Era;
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{log, log_win32};
use bevel_winkit::look;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SW_MINIMIZE, ShowWindow};

const BEAT: usize = 2;

struct Game {
    form: HeartsWindow,
    minimized: bool,
    scale: bevel_core::scale::Scale,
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
        self.form.tick();
        true
    }

    fn look_changed() {
        let (era, paints) = look::load();
        let changed = kit::with::<Game, _>(|game| {
            let changed = game.form.era != era;
            game.form.era = era;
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
        // (a state file, when Hearts gains settings, saves here)
    }
}

fn run(command: Command, _keyboard: bool) {
    match command {
        Command::Sound => kit::update::<Game>(|game| game.form.sound_on = !game.form.sound_on),
        Command::Options | Command::Score | Command::HelpTopics | Command::Quote | Command::About => {
            // dialogs arrive with their own pass; for now the commands log
            log("Hearts: this dialog is not built yet");
        }
        Command::Exit => kit::close::<Game>(),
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
    look::dpi_aware();
    let (era, paints) = look::load();
    if instance::existing(era) {
        return;
    }
    let seed = std::env::var("HEARTS_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or_else(deal_clock);
    let form = HeartsWindow::new(seed, ["You".into(), "Pauline".into(), "Michele".into(), "Ben".into()]);
    let kind = Kind::Program {
        small: Some(bevel_core::hearts::art::icon(era, 16)),
        big: Some(bevel_core::hearts::art::icon(era, 32)),
    };
    let game = Game { form, minimized: false, scale: paints.scale };
    let Some(hwnd) = kit::open_as(kind, game, paints, |w, h| on_screen(0, 0, w, h)) else {
        log("Hearts: could not open its main window");
        return;
    };
    instance::ready(hwnd);
    kit::run_until_closed::<Game>();
}

