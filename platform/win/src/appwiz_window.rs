//! Add/Remove Programs (`bevel_core::appwiz`): Bevel95's own window in the look, over Windows' list
//! of installed desktop programs (`installed.rs`, read off this thread), opened from Quick Search and
//! from the folder windows' links that led to Windows' Programs and Features.
//!
//! Which window: 95's and 98's "Add/Remove Programs Properties" (`appwiz::sheet`). Under the 2000
//! look, the XP style and the 7 style it opens Windows' own Programs and Features (2000's window and
//! XP's are not built yet: decisions.md, "Add/Remove Programs").
//!
//! Add/Remove... starts the selected program's own uninstaller exactly as `appwiz::plan` decides,
//! on a thread of its own (`plan` asks the disk there, never on the bar's thread); the entry is
//! "being removed" meanwhile (`appwiz::Started`: grayed, a second press does nothing), and the list is
//! read again when the process ends and, after a hand-over, now and then until the entry has gone.
//! Rows, the selection and a press go by each entry's identity (`Entry::identity`). Nothing here
//! writes the registry.

use std::sync::Mutex;

use bevel_core::appwiz::sheet::{self, AddRemoveSheet, Part};
use bevel_core::appwiz::{self, Action, Entry, Hive, Plan, Refusal, Started};
use bevel_core::kit::Form;
use bevel_core::theme::{BarStyle, Era};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::bar::with_app;
use crate::kit::{self, Hosted};
use crate::log::log;
use crate::util::wide;
use crate::window_list::launch;

/// What a reading thread read last, taken by the bar when it is told (`LIST_READ`).
static FRESH: Mutex<Option<Vec<Entry>>> = Mutex::new(None);
/// A reading runs (a request meanwhile only marks one more; the review of 2026-12-06, finding 12).
static READING: Mutex<(bool, bool)> = Mutex::new((false, false));
/// The uninstallers started from the window (finding 2).
static STARTED: Mutex<Vec<Started>> = Mutex::new(Vec::new());
/// Why nothing was started, for the look's message (`REFUSED`): the entry's name and the reason.
static REFUSED: Mutex<Option<(String, Refusal)>> = Mutex::new(None);

/// What `bar::WM_APPWIZ` carries (wParam).
const LIST_READ: usize = 1;
const UNINSTALLER_ENDED: usize = 2;
const NOTHING_STARTED: usize = 3;

pub struct AppwizHost {
    form: AddRemoveSheet,
    held: u32,
    /// The entries the window lists, in its order: a press finds its entry here by identity.
    entries: Vec<Entry>,
    /// When the list was last asked for while an entry is watched (milliseconds, `now_ms`).
    asked: u64,
}

const SCROLL_TIMER: usize = 2;
/// Every 2 s: which entries are still "being removed", and after a hand-over the list read again
/// every 10 s (finding 9).
const BUSY_TIMER: usize = 3;
const READ_AGAIN_MS: u64 = 10_000;

impl Hosted for AppwizHost {
    type F = AddRemoveSheet;
    fn form(&self) -> &AddRemoveSheet {
        &self.form
    }
    fn form_mut(&mut self) -> &mut AddRemoveSheet {
        &mut self.form
    }
    fn activate(part: Part) {
        activate(part);
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(SCROLL_TIMER, 50), (BUSY_TIMER, 2000)]
    }
    fn timer(&mut self, id: usize) -> bool {
        if id == BUSY_TIMER {
            return self.busy_now();
        }
        if id != SCROLL_TIMER {
            return false;
        }
        if matches!(self.form.pressed, Some(Part::Scroll(_))) {
            self.held += 1;
            self.held > 5 && sheet::scroll_on(&mut self.form)
        } else {
            self.held = 0;
            false
        }
    }
}

impl AppwizHost {
    /// The entries still "being removed" given to the form; the list asked for again after a
    /// hand-over. True when the window changed.
    fn busy_now(&mut self) -> bool {
        let now = now_ms();
        let listed = |id: &str| self.entries.iter().any(|e| e.identity() == id);
        let (busy, watched) = STARTED
            .lock()
            .map(|mut s| {
                s.retain(|x| x.busy(now, listed(&x.id)));
                (s.iter().map(|x| x.id.clone()).collect::<Vec<_>>(), s.iter().any(|x| x.watched(now, listed(&x.id))))
            })
            .unwrap_or_default();
        if watched && now.saturating_sub(self.asked) >= READ_AGAIN_MS {
            self.asked = now;
            read_list();
        }
        if busy != self.form.busy {
            self.form.set_busy(busy);
            return true;
        }
        false
    }
}

/// Milliseconds since the program's first call.
fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// Opens the window (or brings an open one forward).
pub fn open() {
    if let Some(hwnd) = kit::hwnd::<AppwizHost>() {
        crate::util::bring_forward(hwnd);
        return;
    }
    let Some((era, style)) = with_app(|app| (app.era, app.bar_style)) else { return };
    if style != BarStyle::Classic || era == Era::Win2000 {
        log("add/remove programs: Windows' own Programs and Features (no own window for this look yet)");
        launch(&bevel_winkit::shell::system_program("appwiz.cpl"));
        return;
    }
    let mut form = AddRemoveSheet::new(era, Vec::new());
    form.free = free_space();
    let place = |w: i32, h: i32| {
        with_app(|app| {
            let s = app.scale;
            let x = (app.monitor.left + s.len(44)).min(app.monitor.right - w).max(app.monitor.left);
            let y = (app.monitor.top + s.len(44)).min(app.bar_top_on_screen() - h).max(app.monitor.top);
            (x, y)
        })
        .unwrap_or((0, 0))
    };
    if kit::open(AppwizHost { form, held: 0, entries: Vec::new(), asked: 0 }, place).is_some() {
        log("opened Add/Remove Programs");
        read_list();
    }
}

/// Reads Windows' list on a thread of its own; the bar is told when it is there. One reading at a
/// time: a request while one runs is gathered into one more after it.
fn read_list() {
    if let Ok(mut r) = READING.lock() {
        if r.0 {
            r.1 = true;
            return;
        }
        *r = (true, false);
    }
    let spawned = std::thread::Builder::new().name("installed programs".into()).spawn(|| {
        loop {
            let started = std::time::Instant::now();
            let all = crate::installed::read_all();
            let read = all.len();
            let listed = appwiz::listed(all);
            log(&format!("add/remove programs: {read} entries read, {} listed, in {} ms", listed.len(), started.elapsed().as_millis()));
            if let Ok(mut f) = FRESH.lock() {
                *f = Some(listed);
            }
            tell_bar(LIST_READ);
            let again = READING
                .lock()
                .map(|mut r| {
                    let again = r.1;
                    *r = (again, false);
                    again
                })
                .unwrap_or(false);
            if !again {
                break;
            }
        }
    });
    if spawned.is_err() {
        log("add/remove programs: the thread to read the list could not be made");
        if let Ok(mut r) = READING.lock() {
            *r = (false, false);
        }
    }
}

fn tell_bar(what: usize) {
    let bar = crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    // SAFETY: posting to the bar's window; it may be gone (then it fails).
    unsafe { PostMessageW(bar, crate::bar::WM_APPWIZ.id(), what, 0) };
}

/// The bar's `WM_APPWIZ`: the list was read (its rows go to the window), an uninstaller ended (the
/// list is read again), or nothing was started (the look's message).
pub fn message(what: usize) {
    match what {
        LIST_READ => {
            let Some(listed) = FRESH.lock().ok().and_then(|mut f| f.take()) else { return };
            kit::update::<AppwizHost>(|h| {
                let rows = listed.iter().map(|e| (e.identity(), e.name().unwrap_or("").to_string())).collect();
                h.entries = listed;
                h.form.set_rows(rows);
                h.busy_now();
            });
        }
        UNINSTALLER_ENDED if kit::hwnd::<AppwizHost>().is_some() => {
            read_list();
            kit::update::<AppwizHost>(|h| {
                h.busy_now();
            });
        }
        NOTHING_STARTED => {
            if let Some((name, why)) = REFUSED.lock().ok().and_then(|mut r| r.take()) {
                crate::confirm_window::message("Uninstaller Error", &refusal_text(&name, why));
            }
            kit::update::<AppwizHost>(|h| {
                h.busy_now();
            });
        }
        _ => {}
    }
}

/// "Space available on disk:" for the Windows Setup page: the Windows folder's drive, as 98 wrote
/// it ("775.8 MB").
fn free_space() -> Option<String> {
    let windows = crate::installed::windows_folder();
    let root = wide(windows.get(..3)?);
    let mut free = 0u64;
    // SAFETY: a null-terminated root and an out-pointer; the other two may be null.
    let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
    ok.then(|| format!("{:.1} MB", free as f64 / (1024.0 * 1024.0)))
}

pub fn close() {
    kit::close::<AppwizHost>();
}

/// The bar's look or size changed: the window closes (it opens again in the new look).
pub fn look_changed() {
    if kit::hwnd::<AppwizHost>().is_some() {
        log("Add/Remove Programs closed: the look or size changed");
        close();
    }
}

fn activate(part: Part) {
    match part {
        Part::Ok | Part::Cancel | Part::TitleClose => close(),
        Part::TitleHelp => launch("https://support.microsoft.com/windows"),
        // 98's Install... led to a wizard that ran the installation program found on a floppy or
        // CD; here the look's Run box, where one is typed or found with Browse (PROVISIONAL).
        Part::Install => crate::dialogs::open(bevel_core::dialog::DialogKind::Run),
        // The Windows Setup page's line: Windows' own optional features.
        Part::Details => launch(&bevel_winkit::shell::system_program("OptionalFeatures.exe")),
        Part::AddRemove => add_remove(Action::ChangeRemove),
        _ => {}
    }
}

/// The message when the bar runs as administrator and the entry was registered for the person's
/// own account (the review of 2026-12-06, finding 5): its uninstaller would run as administrator
/// without Windows asking, so nothing is started (Bevel95's words).
pub fn elevated_text(name: &str) -> String {
    format!(
        "Bevel95 is running as administrator, so it does not start {name}'s uninstaller: it was registered for your account alone and would run as administrator without Windows asking.\n\nStart Bevel95 normally to remove it."
    )
}

/// Add/Remove... (95, 98; 2000's Change and Remove later) on the selected program, found by its
/// identity in the list the window shows: its own uninstaller on a thread of its own, or the look's
/// message. Nothing while its uninstaller may still run.
pub fn add_remove(action: Action) {
    let Some((entry, owner)) = kit::with::<AppwizHost, _>(|h| {
        if !h.form.enabled(Part::AddRemove) {
            return None;
        }
        let id = h.form.chosen_id()?;
        h.entries.iter().find(|e| e.identity() == id).cloned()
    })
    .flatten()
    .map(|e| (e, kit::hwnd::<AppwizHost>().map_or(0, |h| h as usize))) else {
        return;
    };
    let name = entry.name().unwrap_or("").to_string();
    if entry.hive == Some(Hive::User) && crate::installed::elevated() {
        log("add/remove programs: the bar runs as administrator; an entry of the person's own account was not started");
        crate::confirm_window::message("Add/Remove Programs", &elevated_text(&name));
        return;
    }
    let id = entry.identity();
    let id_again = id.clone();
    let at = now_ms();
    if let Ok(mut s) = STARTED.lock() {
        s.push(Started { id: id.clone(), at, ended: None });
    }
    kit::update::<AppwizHost>(|h| {
        h.busy_now();
    });
    let spawned = std::thread::Builder::new().name("uninstaller".into()).spawn(move || {
        // The disk is asked here, never on the bar's thread (finding 3).
        let started = match appwiz::plan(&entry, action, &crate::installed::Disk) {
            Plan::Start(l) => crate::installed::run_and_wait(&l, owner),
            Plan::Refused(why) => {
                log(&format!("add/remove programs: nothing started ({why:?})"));
                if let Ok(mut r) = REFUSED.lock() {
                    *r = Some((name, why));
                }
                false
            }
        };
        if let Ok(mut s) = STARTED.lock() {
            if started {
                if let Some(x) = s.iter_mut().find(|x| x.id == id && x.at == at) {
                    x.ended = Some(now_ms());
                }
            } else {
                s.retain(|x| !(x.id == id && x.at == at));
            }
        }
        let refused = REFUSED.lock().map(|r| r.is_some()).unwrap_or(false);
        tell_bar(if refused { NOTHING_STARTED } else { UNINSTALLER_ENDED });
    });
    if spawned.is_err() {
        log("add/remove programs: the thread to start an uninstaller could not be made");
        if let Ok(mut s) = STARTED.lock() {
            s.retain(|x| !(x.id == id_again && x.at == at));
        }
    }
}

/// The look's message when nothing is started: 98's own first sentence (APPWIZ.CPL's string 2031),
/// and why, where Bevel95 refused more than Windows would have.
fn refusal_text(name: &str, why: Refusal) -> String {
    let first = format!("An error occurred while trying to uninstall {name}.  It may have already been uninstalled.");
    match why {
        Refusal::Ambiguous => format!("{first}\n\nIts uninstall command could mean more than one program file, so nothing was started."),
        Refusal::NotProgram => format!("{first}\n\nIts uninstall command names a file that is not a program, so nothing was started."),
        Refusal::NoCommand | Refusal::NotFound | Refusal::NoProductCode => first,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_elevated_message_names_the_program_and_what_to_do() {
        let t = super::elevated_text("Tool");
        assert!(t.starts_with("Bevel95 is running as administrator"));
        assert!(t.contains("Tool's uninstaller") && t.ends_with("Start Bevel95 normally to remove it."));
    }
}
