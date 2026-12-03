//! The score sheet and the options dialog, as their own dialog windows.

use super::Game;
use bevel_core::hearts::form::Phase;
use bevel_core::hearts::options::Options;
use bevel_core::hearts::sheet::ScoreSheet;
use bevel_core::theme::Era;
use bevel_winkit::kit::{self, Hosted, Kind, Look};
use bevel_winkit::log::log;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

// ---------------- the score sheet ----------------

struct SheetWindow {
    sheet: ScoreSheet,
}

impl Hosted for SheetWindow {
    type F = ScoreSheet;

    fn form(&self) -> &ScoreSheet {
        &self.sheet
    }
    fn form_mut(&mut self) -> &mut ScoreSheet {
        &mut self.sheet
    }

    fn activate(_part: <ScoreSheet as bevel_core::kit::Form>::Part) {}

    fn closing(&mut self, _hwnd: HWND) {
        // The sheet's OK continues the game: at the 100-point end the
        // totals reset and a fresh game deals (FUN_0100a0a0); at a mere
        // hand's end the next hand deals, totals kept. Both seed from the
        // clock, as the original seeds every deal from time(0).
        let seed = bevel_core::hearts::game::time_seed();
        kit::update::<Game>(|game| match game.form.phase {
            Phase::GameOver { .. } => game.form.restart_after_game_over(),
            Phase::HandEnd => game.form.continue_after_scores(seed),
            _ => {}
        });
    }
}

/// The sheet is up while its window exists.
pub fn is_open() -> bool {
    kit::hwnd::<SheetWindow>().is_some()
}

pub fn close() {
    if kit::hwnd::<SheetWindow>().is_some() {
        kit::close::<SheetWindow>();
    }
}

/// Presents a dialog window, centred on the game's window. The look comes
/// from the caller: the beat timer runs with the game itself lifted out of
/// the kit's registry, where `look_of` cannot reach, so the timer hands the
/// look over the way it holds everything else it needs.
fn present<H: Hosted>(look: Look, window: H) {
    let owner = kit::hwnd::<Game>().unwrap_or(std::ptr::null_mut());
    let placed = kit::open_as(Kind::Dialog { owner }, window, look, |w, h| {
        let Some(owner) = kit::hwnd::<Game>() else { return (0, 0) };
        let mut r = RECT::default();
        // SAFETY: queries our own window and writes to a local rectangle.
        if unsafe { GetWindowRect(owner, &mut r) } != 0 {
            ((r.left + (r.right - r.left - w) / 2), (r.top + (r.bottom - r.top - h) / 2))
        } else {
            (0, 0)
        }
    });
    if placed.is_none() {
        log("Hearts: a dialog could not open");
    } else {
        log("Hearts: a dialog opened");
    }
}

// ---------------- the options dialog ----------------

struct OptionsWindow {
    options: Options,
}

impl Hosted for OptionsWindow {
    type F = Options;

    fn form(&self) -> &Options {
        &self.options
    }
    fn form_mut(&mut self) -> &mut Options {
        &mut self.options
    }

    fn activate(_part: <Options as bevel_core::kit::Form>::Part) {}

    fn closing(&mut self, _hwnd: HWND) {
        // OK commits the speed and the names (FUN_01005ce3); Cancel does not
        let (speed, names, accepted) =
            (self.options.result_speed, self.options.result_names.clone(), self.options.accepted);
        kit::update::<Game>(|game| {
            game.form.set_options_edits(speed, names, accepted);
            if game.form.options_form_accepted() {
                let (speed, names) = game.form.options_edited();
                game.form.speed = speed;
                // the options edit the three computer names only
                game.form.names[1] = names[0].clone();
                game.form.names[2] = names[1].clone();
                game.form.names[3] = names[2].clone();
            }
        });
    }
}

// ---------------- opening ----------------

// ---------------- the welcome dialog ----------------

struct WelcomeWindow {
    welcome: bevel_core::hearts::welcome::Welcome,
}

impl Hosted for WelcomeWindow {
    type F = bevel_core::hearts::welcome::Welcome;

    fn form(&self) -> &Self::F {
        &self.welcome
    }
    fn form_mut(&mut self) -> &mut Self::F {
        &mut self.welcome
    }

    fn activate(part: <Self::F as bevel_core::kit::Form>::Part) {
        // The welcome is the program's front door: its X quits, as the
        // Quit button does (an interpretation: the original's X handling
        // is not in the resources). OK and Quit route through `closing`.
        if part == bevel_core::hearts::welcome::Part::TitleClose {
            kit::close::<Game>();
        }
    }

    fn closing(&mut self, _hwnd: HWND) {
        // OK takes the typed name and deals the first hand; Quit (or the
        // X, or Alt+F4, which close with `accepted` false) quits the game.
        let (name, accepted) = (self.welcome.name.clone(), self.welcome.accepted);
        if accepted {
            kit::update::<Game>(|game| game.form.welcome_ok(name));
        } else {
            kit::close::<Game>();
        }
    }
}

/// Opens the welcome dialog at the original's own place: (17,63) in the
/// game's client — inside the felt, near its top-left — as both of the
/// wine captures and the original's runs show. (The owner-client offset:
/// the port's client starts at (FRAME, CLIENT_Y) in its surface.)
pub fn open_welcome(look: Look, era: Era, _owner: HWND) {
    if kit::hwnd::<WelcomeWindow>().is_some() {
        return;
    }
    let name = kit::with::<Game, _>(|game| game.form.names[0].clone()).unwrap_or_else(|| "You".into());
    let scale = look.scale;
    let placed = kit::open_as(
        Kind::Dialog { owner: kit::hwnd::<Game>().unwrap_or(std::ptr::null_mut()) },
        WelcomeWindow { welcome: bevel_core::hearts::welcome::Welcome::new(era, name) },
        look,
        |w, _h| {
            let Some(owner) = kit::hwnd::<Game>() else { return (0, 0) };
            let mut r = RECT::default();
            // SAFETY: queries our own window and writes to a local rectangle.
            if unsafe { GetWindowRect(owner, &mut r) } != 0 {
                (
                    r.left + scale.len(bevel_core::window::FRAME + 17),
                    r.top + scale.len(bevel_core::window::CLIENT_Y + 63),
                )
            } else {
                (0, 0)
            }
        },
    );
    if placed.is_none() {
        log("Hearts: the welcome could not open");
    }
}

/// Opens the Quote dialog (dialog 501), centred on the game's window.
pub fn open_quote(look: Look, era: Era) {
    if kit::hwnd::<QuoteWindow>().is_some() {
        return;
    }
    present(look, QuoteWindow { quote: bevel_core::hearts::quote::Quote::new(era) });
}

struct QuoteWindow {
    quote: bevel_core::hearts::quote::Quote,
}

impl Hosted for QuoteWindow {
    type F = bevel_core::hearts::quote::Quote;

    fn form(&self) -> &Self::F {
        &self.quote
    }
    fn form_mut(&mut self) -> &mut Self::F {
        &mut self.quote
    }

    fn activate(part: <Self::F as bevel_core::kit::Form>::Part) {
        // The X (and Escape) close the quote; OK closes it through its own
        // Close effect.
        if part == bevel_core::hearts::quote::Part::Close {
            kit::close::<QuoteWindow>();
        }
    }

    fn closing(&mut self, _hwnd: HWND) {}
}

/// Opens the score sheet with its data handed in by the caller, so the
/// beat timer (which runs with the game lifted out of the registry) can
/// call it as well as the Game menu.
pub fn open_score(
    look: Look,
    era: Era,
    _owner: HWND,
    names: [String; 4],
    rows: Vec<[i32; 4]>,
    game_over: bool,
) {
    if is_open() {
        return;
    }
    present(look, SheetWindow { sheet: ScoreSheet::new(era, names, rows, game_over) });
}

/// The sheet's data as the menu path gathers it (outside any borrow).
pub fn sheet_data() -> Option<(Look, Era, [String; 4], Vec<[i32; 4]>, bool)> {
    let look = kit::look_of::<Game>()?;
    kit::with::<Game, _>(|game| {
        (
            game.form.era,
            game.form.names.clone(),
            game.form.history.clone(),
            matches!(game.form.phase, Phase::GameOver { .. }),
        )
    })
    .map(|(era, names, rows, game_over)| (look, era, names, rows, game_over))
}

pub fn open_options(era: Era, _owner: HWND) {
    log("Hearts: open_options begins");
    if kit::hwnd::<OptionsWindow>().is_some() {
        log("Hearts: open_options: already open");
        return;
    }
    let Some(owner) = kit::hwnd::<Game>() else {
        log("Hearts: open_options: no owner window");
        return;
    };
    let Some(look) = kit::look_of::<Game>() else {
        log("Hearts: open_options: no look");
        return;
    };
    let (speed, names) = kit::with::<Game, _>(|game| {
        (game.form.speed, [game.form.names[1].clone(), game.form.names[2].clone(), game.form.names[3].clone()])
    })
    .unwrap_or((
        bevel_core::hearts::options::Speed::Normal,
        ["Pauline".into(), "Michele".into(), "Ben".into()],
    ));
    log("Hearts: open_options: presenting");
    present(look, OptionsWindow { options: Options::new(era, speed, names) });
}
