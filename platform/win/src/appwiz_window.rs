//! Add/Remove Programs (`bevel_core::appwiz`): Bevel95's own window in the look, over Windows' list
//! of installed desktop programs (`installed.rs`, read off this thread), opened from Quick Search and
//! from the folder windows' links that led to Windows' Programs and Features.
//!
//! Which window: 95's and 98's "Add/Remove Programs Properties" (`appwiz::sheet`). Under the 2000
//! look, the XP style and the 7 style it opens Windows' own Programs and Features (2000's window and
//! XP's are not built yet: decisions.md, "Add/Remove Programs").
//!
//! Add/Remove... starts the selected program's own uninstaller exactly as `appwiz::plan` decides
//! (`installed::start`); when it ends the list is read again. Nothing here writes the registry.

use std::sync::Mutex;

use bevel_core::appwiz::sheet::{self, AddRemoveSheet, Part};
use bevel_core::appwiz::{self, Action, Entry, Plan, Refusal};
use bevel_core::theme::{BarStyle, Era};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::bar::with_app;
use crate::kit::{self, Hosted};
use crate::log::log;
use crate::util::wide;
use crate::window_list::launch;

/// The entries the open window lists, in its order (the row's number is the place here).
static LISTED: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// What `bar::WM_APPWIZ` carries (wParam).
const LIST_READ: usize = 1;
const UNINSTALLER_ENDED: usize = 2;

pub struct AppwizHost {
    form: AddRemoveSheet,
    held: u32,
}

const SCROLL_TIMER: usize = 2;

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
        &[(SCROLL_TIMER, 50)]
    }
    fn timer(&mut self, id: usize) -> bool {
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
    if kit::open(AppwizHost { form, held: 0 }, place).is_some() {
        log("opened Add/Remove Programs");
        read_list();
    }
}

/// Reads Windows' list on a thread of its own; the bar is told when it is there.
fn read_list() {
    let spawned = std::thread::Builder::new().name("installed programs".into()).spawn(|| {
        let started = std::time::Instant::now();
        let all = crate::installed::read_all();
        let read = all.len();
        let listed = appwiz::listed(all);
        log(&format!("add/remove programs: {read} entries read, {} listed, in {} ms", listed.len(), started.elapsed().as_millis()));
        if let Ok(mut l) = LISTED.lock() {
            *l = listed;
        }
        tell_bar(LIST_READ);
    });
    if spawned.is_err() {
        log("add/remove programs: the thread to read the list could not be made");
    }
}

fn tell_bar(what: usize) {
    let bar = crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    // SAFETY: posting to the bar's window; it may be gone (then it fails).
    unsafe { PostMessageW(bar, crate::bar::WM_APPWIZ, what, 0) };
}

/// The bar's `WM_APPWIZ`: the list was read (its names go to the window), or an uninstaller ended
/// (the list is read again).
pub fn message(what: usize) {
    match what {
        LIST_READ => {
            let names: Vec<String> = LISTED.lock().map(|l| l.iter().map(|e| e.name().unwrap_or("").to_string()).collect()).unwrap_or_default();
            kit::update::<AppwizHost>(|h| h.form.set_names(names));
        }
        UNINSTALLER_ENDED if kit::hwnd::<AppwizHost>().is_some() => read_list(),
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
        Part::AddRemove => add_remove(),
        _ => {}
    }
}

/// Add/Remove... on the selected program: its own uninstaller, or the look's message.
fn add_remove() {
    let Some(i) = kit::with::<AppwizHost, _>(|h| h.form.chosen()).flatten() else { return };
    let Some(entry) = LISTED.lock().ok().and_then(|l| l.get(i).cloned()) else { return };
    let name = entry.name().unwrap_or("").to_string();
    match appwiz::plan(&entry, Action::ChangeRemove, &crate::installed::Disk) {
        Plan::Start(launch) => {
            let window = crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
            crate::installed::start(launch, window, crate::bar::WM_APPWIZ, UNINSTALLER_ENDED);
        }
        Plan::Refused(why) => {
            log(&format!("add/remove programs: nothing started ({why:?})"));
            crate::confirm_window::message("Uninstaller Error", &refusal_text(&name, why));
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
