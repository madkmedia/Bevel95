//! The classic Properties window of files and folders (`bevel_core::file_props`), hosted here for
//! the folder windows and for the desktop, which hands its items over (`file_props::ARG`). Several
//! may be open at once, one per item (or set of items): asking again brings the open one forward.
//! Each is a window of its own with a task button, as the originals were.
//!
//! What it shows is read off the program's thread (`file_props::read_one`, `read_several`); a
//! folder's contents are counted on a thread of their own that stops when the window closes. OK and
//! Apply change only what the person changed, on a counted file job, each item checked first to be
//! the one the window opened for; a rename (2000's name box) goes through the folder windows' own
//! rename (`file_ops::rename`: the same refusals, the same Undo step).

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bevel_core::desktop::ItemKind;
use bevel_core::file_props::{Asked, Counted, FileProps, Part, Step, Subject, plan, words};
use bevel_winkit::confirm;
use bevel_winkit::file_ops::{self, Target};
use bevel_winkit::file_props::{self as props, ItemProof};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::util::{Private, wide};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, PostMessageW, SW_RESTORE, SetForegroundWindow, SetWindowTextW, ShowWindow};

/// Told to the program's hidden window: something read or done for a Properties window
/// (wparam: what, below).
pub(crate) static WM_PROPS: Private = Private::new("Bevel95.Folders.Props");
const READ: usize = 0;
const COUNTED: usize = 1;
const APPLIED: usize = 2;
const RENAMED: usize = 3;
const WARNING_ANSWERED: usize = 4;

/// One Properties window.
pub(crate) struct PropsHost {
    form: FileProps,
    /// Which items it is for (their paths, in lower case): asking again finds it.
    key: String,
    /// Each item's proof, taken when it was read: nothing is done to another item.
    proofs: Vec<(String, ItemProof)>,
    /// Set when the window closes: its count stops.
    stop: Arc<AtomicBool>,
    /// The count so far, written by its thread.
    counted: Arc<Mutex<Option<Counted>>>,
}

impl Hosted for PropsHost {
    type F = FileProps;
    fn form(&self) -> &FileProps {
        &self.form
    }
    fn form_mut(&mut self) -> &mut FileProps {
        &mut self.form
    }
    fn activate(part: Part) {
        activated(part);
    }
    fn closed(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// What a reading thread found.
struct Read {
    key: String,
    keys: bool,
    subject: Subject,
    proofs: Vec<(String, ItemProof)>,
    /// What is to be counted (a folder's, or several items').
    count: Vec<String>,
}

/// Readings finished and not opened yet.
static READ_DONE: Mutex<Vec<Read>> = Mutex::new(Vec::new());
/// Readings still running (the program stays while one runs).
static READING: AtomicUsize = AtomicUsize::new(0);
/// What OK and Apply did: the window, the items' attribute words now, a failure's message, a
/// rename still to do, and whether the window closes.
type Done = (usize, Vec<(String, u32)>, Option<String>, Option<(Target, String)>, bool);
static APPLY_DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());
/// Renames done: the window, the old path, the new path, the name typed.
static RENAME_DONE: Mutex<Vec<(usize, String, String, String)>> = Mutex::new(Vec::new());

thread_local! {
    /// A rename waiting for the look's warning about its extension: the window, its steps, OK.
    static WARNING: RefCell<Option<(HWND, Vec<Step>, bool)>> = const { RefCell::new(None) };
}

/// A Properties window is open or being read (the program stays meanwhile).
pub(crate) fn alive() -> bool {
    READING.load(Ordering::SeqCst) > 0 || READ_DONE.lock().is_ok_and(|r| !r.is_empty()) || !kit::windows::<PropsHost>().is_empty()
}

/// A window is still being read.
pub(crate) fn reading() -> bool {
    READING.load(Ordering::SeqCst) > 0 || READ_DONE.lock().is_ok_and(|r| !r.is_empty())
}

fn post(what: usize, extra: isize) {
    let hub = super::HUB_FOR_THREADS.load(Ordering::SeqCst);
    // SAFETY: posting to the program's own hidden window.
    unsafe { PostMessageW(hub as HWND, WM_PROPS.id(), what, extra) };
}

fn key_of(items: &[(String, String)]) -> String {
    let mut ids: Vec<String> = items.iter().map(|(id, _)| id.to_lowercase()).collect();
    ids.sort();
    ids.join("\n")
}

/// Properties of `targets` (files and folders: `file_props::route` chose them) from a folder window.
pub(crate) fn open_targets(targets: Vec<Target>, by_keyboard: bool) {
    open(targets.into_iter().map(|t| (t.id, t.name)).collect(), by_keyboard);
}

/// Opens the window of `items` (each its path and name as shown), or brings its open one forward.
pub(crate) fn open(items: Vec<(String, String)>, by_keyboard: bool) {
    if items.is_empty() {
        return;
    }
    let key = key_of(&items);
    for hwnd in kit::windows::<PropsHost>() {
        if kit::scope::<PropsHost, _>(hwnd, || kit::with::<PropsHost, _>(|h| h.key == key)).unwrap_or(false) {
            // SAFETY: our own window.
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
            return;
        }
    }
    let Some((era, look)) = super::the_look() else { return };
    let depth = look.theme.depth;
    READING.fetch_add(1, Ordering::SeqCst);
    let started = std::thread::Builder::new().name("properties reader".into()).spawn(move || {
        bevel_winkit::com::init();
        let read = if items.len() == 1 {
            props::read_one(&items[0].0, &items[0].1, era, depth).map(|(facts, proof)| {
                let count = if facts.folder { vec![facts.id.clone()] } else { Vec::new() };
                Read { key: key.clone(), keys: by_keyboard, proofs: vec![(facts.id.clone(), proof)], subject: Subject::One(Box::new(facts)), count }
            })
        } else {
            props::read_several(&items, era, depth).map(|(several, proofs)| {
                let ids: Vec<String> = several.items.iter().map(|i| i.0.clone()).collect();
                Read { key: key.clone(), keys: by_keyboard, proofs: ids.iter().cloned().zip(proofs).collect(), subject: Subject::Several(Box::new(several)), count: ids }
            })
        };
        match read {
            Some(r) => {
                READ_DONE.lock().map(|mut d| d.push(r)).ok();
            }
            None => log("Properties: the item is not there any more; no window"),
        }
        READING.fetch_sub(1, Ordering::SeqCst);
        post(READ, 0);
    });
    if let Err(e) = started {
        READING.fetch_sub(1, Ordering::SeqCst);
        log(&format!("Properties: could not start reading ({e})"));
    }
}

/// The hidden window heard `WM_PROPS`.
pub(crate) fn message(what: usize, extra: isize) {
    match what {
        READ => {
            let done = READ_DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
            for r in done {
                open_window(r);
            }
        }
        COUNTED => {
            for hwnd in kit::windows::<PropsHost>() {
                kit::scope::<PropsHost, _>(hwnd, || {
                    let c = kit::with::<PropsHost, _>(|h| h.counted.lock().ok().and_then(|mut c| c.take())).flatten();
                    if let Some(c) = c {
                        kit::update::<PropsHost>(|h| h.form.counted = Some(c));
                    }
                });
            }
        }
        APPLIED => applied(),
        RENAMED => renamed(),
        WARNING_ANSWERED => warning_answered(extra != 0),
        _ => {}
    }
}

fn open_window(r: Read) {
    let Some((era, look)) = super::the_look() else { return };
    let stop = Arc::new(AtomicBool::new(false));
    let counted = Arc::new(Mutex::new(None));
    let form = FileProps::new(era, r.subject, r.keys);
    let n = kit::windows::<PropsHost>().len() as i32;
    let work = super::work_area(None);
    let scale = look.scale;
    let host = PropsHost { form, key: r.key, proofs: r.proofs, stop: stop.clone(), counted: counted.clone() };
    // Cascaded from the screen's top left, as Explorer placed its sheets (88, 110, 132 ...).
    let step = scale.at(88 + 22 * (n % 12));
    let opened = kit::open_another(Kind::Program { small: None, big: None }, host, look, |_, _| (work.left + step, work.top + step));
    if opened.is_none() {
        log("Properties: the window could not open");
        return;
    }
    if !r.count.is_empty() {
        let paths = r.count;
        let started = std::thread::Builder::new().name("properties count".into()).spawn(move || {
            props::count(&paths, &stop, |c| {
                if let Ok(mut slot) = counted.lock() {
                    *slot = Some(c);
                }
                post(COUNTED, 0);
            });
        });
        if let Err(e) = started {
            log(&format!("Properties: could not start counting ({e})"));
        }
    }
}

fn place_of(hwnd: HWND) -> Option<confirm::Place> {
    super::confirm_place(hwnd)
}

fn message_box(hwnd: HWND, text: &str) {
    let title = kit::scope::<PropsHost, _>(hwnd, || kit::with::<PropsHost, _>(|h| h.form.title_text())).unwrap_or_default();
    if let Some(place) = place_of(hwnd) {
        confirm::show_message(place, &title, text);
    }
}

/// A button of the window.
fn activated(part: Part) {
    let Some(hwnd) = kit::hwnd::<PropsHost>() else { return };
    let asked = kit::with::<PropsHost, _>(|h| h.form.asked(part)).flatten();
    match asked {
        Some(Asked::Close) => kit::close::<PropsHost>(),
        Some(Asked::NotBuilt(name)) => message_box(hwnd, &words::not_yet(name)),
        Some(Asked::Apply { steps, close }) => apply(hwnd, steps, close),
        None => {}
    }
}

/// OK (`close`) or Apply: the rename's checks first (as the folder windows' rename: a name Windows
/// cannot take is refused with the look's message; a changed extension asks the look's question),
/// then the steps.
fn apply(hwnd: HWND, steps: Vec<Step>, close: bool) {
    let rename = steps.iter().find_map(|s| match s {
        Step::Rename { id, to } => Some((id.clone(), to.clone())),
        _ => None,
    });
    if let Some((id, typed)) = &rename {
        if bevel_core::rename_warning::bad_name(typed) {
            if let Some(place) = place_of(hwnd) {
                confirm::bad_name(place, || {});
            }
            return;
        }
        let (shown, folder) = kit::with::<PropsHost, _>(|h| match &h.form.subject {
            Subject::One(f) => (f.shown.clone(), f.folder),
            Subject::Several(_) => (String::new(), false),
        })
        .unwrap_or_default();
        let old = Path::new(id);
        let old_name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let new_name = file_ops::new_file_name(old, &shown, typed, folder);
        if bevel_core::rename_warning::warns(&old_name, &new_name, folder, file_ops::known_type) {
            let Some((era, look)) = super::the_look() else { return };
            WARNING.with(|w| *w.borrow_mut() = Some((hwnd, steps, close)));
            let keys = kit::with::<PropsHost, _>(|h| h.form.keys).unwrap_or(false);
            confirm::ask_rename(look, era, Kind::Owned { owner: hwnd }, super::work_area(Some(hwnd)), keys, |yes| {
                post(WARNING_ANSWERED, isize::from(yes));
            });
            return;
        }
    }
    carry_out(hwnd, steps, close);
}

fn warning_answered(yes: bool) {
    let Some((hwnd, steps, close)) = WARNING.with(|w| w.borrow_mut().take()) else { return };
    if !kit::windows::<PropsHost>().contains(&hwnd) {
        return;
    }
    if yes {
        kit::scope::<PropsHost, _>(hwnd, || carry_out(hwnd, steps, close));
    } else {
        // No: the window stays as it is, the name box with the name typed.
        bevel_winkit::util::take_focus(hwnd);
    }
}

/// Carries out the steps on a counted file job: the attribute changes, each item checked first;
/// then (back here) the rename. Nothing at all when nothing changed.
fn carry_out(hwnd: HWND, steps: Vec<Step>, close: bool) {
    let (proofs, name, items) = match kit::with::<PropsHost, _>(|h| (h.proofs.clone(), h.form.title_text(), h.form.items())) {
        Some(x) => x,
        None => return,
    };
    let rename = steps.iter().find_map(|s| match s {
        Step::Rename { id, to } => Some((id.clone(), to.clone())),
        _ => None,
    });
    let attrs: Vec<Step> = steps.into_iter().filter(|s| matches!(s, Step::Attributes { .. })).collect();
    if attrs.is_empty() && rename.is_none() {
        if close {
            kit::close::<PropsHost>();
        }
        return;
    }
    kit::update::<PropsHost>(|h| h.form.busy = true);
    let rename_target = rename.map(|(id, typed)| {
        let (shown, folder) = kit::with::<PropsHost, _>(|h| match &h.form.subject {
            Subject::One(f) => (f.shown.clone(), f.folder),
            Subject::Several(_) => (String::new(), false),
        })
        .unwrap_or_default();
        (Target { id, name: shown, kind: if folder { ItemKind::Folder } else { ItemKind::File } }, typed)
    });
    let w = hwnd as usize;
    let shown_name = name.trim_end_matches(" Properties").to_string();
    let started = file_ops::on_thread("properties", move || {
        let outcome = plan::carry_out(attrs, |s| {
            let Step::Attributes { id, from, to } = s else { return Ok(()) };
            match proofs.iter().find(|(i, _)| i == id) {
                Some((_, proof)) => props::set_attributes(id, *from, *to, proof),
                None => Err(2),
            }
        });
        let message = outcome.failed.as_ref().map(|(step, e)| {
            let who = match step {
                Step::Attributes { id, .. } => Path::new(id).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| shown_name.clone()),
                Step::Rename { .. } => shown_name.clone(),
            };
            if *e == 2 { words::gone_message(&who) } else { words::failed_message(&who, &props::error_words(*e)) }
        });
        // The words as they now are, read off the disk (as after any file operation).
        let now: Vec<(String, u32)> = items.iter().filter_map(|(id, _)| props::attributes_now(id).map(|a| (id.clone(), a))).collect();
        // A rename only after every attribute change went well, and only of the same item.
        let rename = if message.is_none() { rename_target } else { None };
        APPLY_DONE.lock().map(|mut d| d.push((w, now, message, rename, close))).ok();
        post(APPLIED, 0);
    });
    if !started {
        kit::update::<PropsHost>(|h| h.form.busy = false);
    }
}

fn applied() {
    let done = APPLY_DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
    for (w, now, message, rename, close) in done {
        let hwnd = w as HWND;
        if !kit::windows::<PropsHost>().contains(&hwnd) {
            continue;
        }
        kit::scope::<PropsHost, _>(hwnd, || {
            kit::update::<PropsHost>(|h| h.form.applied_now(&now, None));
            if let Some(text) = &message {
                message_box(hwnd, text);
                return;
            }
            if let Some((target, typed)) = rename {
                let proof = kit::with::<PropsHost, _>(|h| h.proofs.iter().find(|(i, _)| *i == target.id).map(|p| p.1)).flatten();
                if !proof.is_some_and(|p| props::same_item(&target.id, &p)) {
                    message_box(hwnd, &words::gone_message(&target.name));
                    return;
                }
                let old = target.id.clone();
                let name = typed.clone();
                file_ops::rename(target, typed, move |new_id| {
                    RENAME_DONE.lock().map(|mut d| d.push((w, old, new_id, name))).ok();
                    post(RENAMED, 0);
                });
            }
            if close {
                kit::close::<PropsHost>();
            }
        });
    }
}

fn renamed() {
    let done = RENAME_DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
    for (w, old, new_id, typed) in done {
        let hwnd = w as HWND;
        if !kit::windows::<PropsHost>().contains(&hwnd) {
            continue;
        }
        kit::scope::<PropsHost, _>(hwnd, || {
            let proof = props::proof_of(&new_id);
            let attrs = props::attributes_now(&new_id).unwrap_or(0);
            kit::update::<PropsHost>(|h| {
                if let Some(p) = proof {
                    h.proofs.retain(|(i, _)| *i != old);
                    h.proofs.push((new_id.clone(), p));
                }
                h.key = new_id.to_lowercase();
                h.form.applied_now(&[(old.clone(), attrs)], Some((new_id.clone(), typed.clone())));
            });
            let title = kit::with::<PropsHost, _>(|h| h.form.title_text()).unwrap_or_default();
            let t = wide(&title);
            // SAFETY: our own window and a null-terminated title (its task button follows).
            unsafe { SetWindowTextW(hwnd, t.as_ptr()) };
        });
    }
}
