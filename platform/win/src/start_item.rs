//! The right-click menu on an item of the Start menu (GitHub issue 95): what the item is on this PC
//! (`read`, when the menu opens) and what its commands do (`run`). The menu's entries, words and order
//! are `bevel_core::start_item`'s; its window is one of `popup`'s.
//!
//! The rules that keep a person's files safe:
//! - The item is remembered by what it is, its path and its identity on the disk as the menu opened
//!   (`Mark`), never by its place in the menu. Cut, Copy, Create Shortcut, Delete and Rename ask once
//!   more, right before they act, whether that very item is still there; if not, nothing is done.
//! - Only a real file or folder strictly inside the two Programs folders of the Start Menu is cut,
//!   deleted or renamed (`inside`): never a link to a folder, never a folder merged from both, never
//!   one Windows counts on (Startup), and never a folder while the menu hides programs it may hold.
//! - Delete asks with the look's own window and goes to the Recycle Bin; Delete and Rename are steps
//!   Undo takes back (`file_ops`). Nothing here asks for administrator rights: for an all-users item
//!   Windows' own file machinery asks or refuses. Run as administrator is Windows' own prompt.
//! - The log names no program, file or folder.

use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::Receiver;

use bevel_core::delete_confirm::Question;
use bevel_core::desktop::ItemKind;
use bevel_core::desktop_icons::System;
use bevel_core::drag::{Identity, Proof};
use bevel_core::elevate::{Runs, Verb};
use bevel_core::programs::Shown;
use bevel_core::seven::framed::SevenFramed;
use bevel_core::start_item::rename::{Part, RenameItem};
use bevel_core::start_item::{self, Command, Kind, Look, Works};
use windows_sys::Win32::Foundation::HWND;

use crate::bar::{BAR_HWND, with_app};
use crate::file_ops::{self, Target};
use crate::kit::{self, Hosted};
use crate::log::log;
use crate::start_menu;

/// The item as the Start menu shows it (`popup` finds it under the pointer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    pub name: String,
    /// What a click on it starts; for a folder and a place of the right column its first folder.
    pub target: String,
    /// A folder of the Programs menu: where it is on the disk (`programs::Folder::dirs`).
    pub dirs: Vec<String>,
}

/// An item with what works on it, as its menu opened.
#[derive(Clone, Debug)]
pub struct Item {
    pub look: Look,
    pub found: Found,
    pub works: Works,
    /// The all-users folder of a folder that is in both.
    all_users: Option<String>,
    /// The program a shortcut names, for Open file location and the taskbar's slot.
    program: Option<String>,
    /// Its shortcut in the Quick Launch folder, while it is pinned, and which very file that is.
    pin: Option<(Mark, PathBuf)>,
    mark: Option<Mark>,
    by_keyboard: bool,
}

/// Which very file or folder a path held: its identity where the volume keeps one, else (a file) its
/// size and time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Identity(Identity),
    Proof(Proof),
}

impl Mark {
    fn of(path: &str) -> Option<Mark> {
        let meta = Path::new(path).symlink_metadata().ok()?;
        match bevel_winkit::undo::identity_of(path) {
            Some(i) => Some(Mark::Identity(i)),
            None if meta.is_file() => bevel_winkit::undo::proof_of(path).map(Mark::Proof),
            None => None,
        }
    }

    /// Whether `path` still holds it.
    fn still(self, path: &str) -> bool {
        Mark::of(path) == Some(self)
    }
}

/// Whether `path` is strictly inside the folder `root`, by its own words: no "..", no other drive.
fn inside(path: &Path, root: &Path) -> bool {
    if path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return false;
    }
    let mut parts = path.components();
    let same = |a: Component, b: Component| a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase();
    root.components().all(|r| parts.next().is_some_and(|p| same(p, r))) && root.is_absolute() && parts.next().is_some()
}

/// What is at `path`, not following a link: a plain file, a plain folder.
fn plain(path: &Path) -> (bool, bool) {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    match path.symlink_metadata() {
        Ok(m) if m.file_attributes() & REPARSE_POINT == 0 => (m.is_file(), m.is_dir()),
        _ => (false, false),
    }
}

/// What works on the files of `found`, whose Programs folders are `roots` (the person's, the all-users
/// one); `everything`: the menu hides no program.
fn files_of(found: &Found, roots: &(Option<PathBuf>, Option<PathBuf>), everything: bool) -> Works {
    let under = |p: &str, root: &Option<PathBuf>| root.as_ref().is_some_and(|r| inside(Path::new(p), r));
    let mut works = Works::default();
    match found.kind {
        Kind::Program | Kind::Often | Kind::Pinned => {
            let path = Path::new(&found.target);
            let there = path.is_absolute() && plain(path).0;
            let yours = under(&found.target, &roots.0);
            works.file = there && (yours || under(&found.target, &roots.1)) && found.kind != Kind::Pinned;
            works.copy = there && found.kind == Kind::Pinned;
            works.own_folder = yours;
            works.deletable = true;
            works.renamable = true;
            works.properties = there;
        }
        Kind::Folder { .. } => {
            works.yours = found.dirs.iter().any(|d| under(d, &roots.0));
            works.all_users = found.dirs.iter().any(|d| under(d, &roots.1));
            works.properties = works.yours || works.all_users;
            if let [dir] = found.dirs.as_slice() {
                works.file = plain(Path::new(dir)).1 && works.properties;
                works.own_folder = works.yours;
                let kept = start_menu::windows_counts_on(dir);
                works.deletable = everything && !kept;
                // (a folder Windows labels by another name keeps that label whatever it is called)
                let on_disk = Path::new(dir).file_name().map(|n| n.to_string_lossy().into_owned());
                works.renamable = !kept && on_disk.as_deref() == Some(found.name.as_str());
            }
        }
        Kind::Documents | Kind::Person => works.properties = Path::new(&found.target).is_absolute(),
        Kind::Computer => works.properties = true,
        Kind::ControlPanel => {}
    }
    works
}

/// What a program item's shortcut names, read on a thread of its own.
#[derive(Default)]
struct Read {
    runs: Option<Runs>,
    program: Option<String>,
    pin: Option<PathBuf>,
}

/// The most Quick Launch shortcuts looked through for one that starts the same program.
const PINS_MOST: usize = 64;

/// Reads the program behind `target`, and its shortcut among `pins`: one that names the same program
/// with the same arguments (two shortcuts of one program with different arguments are different items).
fn read_program(target: &str, pins: &[PathBuf]) -> Read {
    use bevel_winkit::shortcut::{arguments, read_shortcut_program};
    let runs = bevel_winkit::elevate::runs_now(target);
    if runs == Runs::Other {
        return Read { runs: Some(runs), ..Read::default() };
    }
    let is_link = bevel_core::folder::shortcut::is_shortcut(target);
    let program = if is_link { read_shortcut_program(target) } else { Some(target.to_string()) };
    // (arguments that cannot be read are no arguments known: such a shortcut matches nothing)
    let args = |link: &str| arguments(link).map(|a| a.trim().to_string());
    let own = if is_link { args(target) } else { Some(String::new()) };
    let pin = program.as_deref().filter(|_| own.is_some()).and_then(|program| {
        pins.iter().take(PINS_MOST).find(|p| {
            let link = p.to_string_lossy();
            read_shortcut_program(&link).is_some_and(|q| q.eq_ignore_ascii_case(program)) && args(&link) == own
        })
    });
    Read { runs: Some(runs), pin: pin.cloned(), program }
}

/// What the menu on `found` holds. The disk is asked on a thread of its own and waited for as the
/// desktop's menu waits (a program on a share that does not answer must not hold the bar: the review
/// of 2026-12-24, 5); without an answer in time only what needs none is offered.
pub fn read(look: Look, found: Found, by_keyboard: bool) -> Item {
    let (shown, band, pins) = with_app(|app| {
        let pins: Vec<PathBuf> = app.ql.shortcuts.iter().map(|s| s.path.clone()).collect();
        (app.programs_shown, app.quick_launch_on(), pins)
    })
    .unwrap_or((Shown::Everything, false, Vec::new()));
    let subject = found.clone();
    let item = file_ops::within_time(bevel_winkit::elevate::MENU_PATIENCE, move || {
        bevel_winkit::com::init();
        read_now(look, subject, shown == Shown::Everything, band, &pins, by_keyboard)
    });
    item.unwrap_or_else(|| {
        log("start menu: an item did not answer in time; its menu holds only what needs no answer");
        Item { look, found, works: Works::default(), all_users: None, program: None, pin: None, mark: None, by_keyboard }
    })
}

/// `read` on this thread (never the bar's). `everything`: the menu hides no program; `band`: Vista's
/// Quick Launch shows.
fn read_now(look: Look, found: Found, everything: bool, band: bool, pins: &[PathBuf], by_keyboard: bool) -> Item {
    let roots = start_menu::programs_folders();
    let mut works = files_of(&found, &roots, everything);
    let mut read = Read::default();
    match found.kind {
        Kind::Program | Kind::Often => {
            read = read_program(&found.target, pins);
            works.admin = read.runs.is_some_and(|r| r != Runs::Other);
            works.location = read.program.is_some();
            // (Vista's Quick Launch only while its band shows: else the shortcut would show nowhere)
            let place = match look {
                Look::Xp | Look::Seven => true,
                Look::Vista => band,
                Look::Win98 | Look::Win2000 => false,
            };
            if place && works.admin && crate::quick_launch::folder().is_some() {
                works.pinned = Some(read.pin.is_some());
            }
        }
        Kind::Pinned => {
            works.pinned = Some(true);
            read.pin = Some(PathBuf::from(&found.target));
        }
        _ => {}
    }
    let all_users = found.dirs.iter().find(|d| roots.1.as_ref().is_some_and(|r| inside(Path::new(d), r))).cloned();
    let subject = found.dirs.first().unwrap_or(&found.target);
    let mark = if works.file || works.copy { Mark::of(subject) } else { None };
    if mark.is_none() {
        // What cannot be told apart from another file in its place is not touched.
        (works.file, works.copy) = (false, false);
    }
    let pin = read.pin.and_then(|p| Some((Mark::of(&p.to_string_lossy())?, p)));
    if works.pinned == Some(true) && pin.is_none() {
        works.pinned = None;
    }
    Item { look, found, works, all_users, program: read.program, pin, mark, by_keyboard }
}

impl Item {
    pub fn menu(&self) -> bevel_core::paint::Menu {
        start_item::menu(self.look, self.found.kind, &self.works)
    }

    pub fn command_at(&self, index: usize) -> Option<Command> {
        start_item::command_at(self.look, self.found.kind, &self.works, index)
    }

    /// The file or folder its file commands act on.
    fn path(&self) -> &str {
        self.found.dirs.first().unwrap_or(&self.found.target)
    }

    fn is_folder(&self) -> bool {
        matches!(self.found.kind, Kind::Folder { .. })
    }

    fn file_target(&self) -> Target {
        let folder = self.is_folder() || matches!(self.found.kind, Kind::Documents | Kind::Person);
        Target { id: self.path().to_string(), name: self.found.name.clone(), kind: if folder { ItemKind::Folder } else { ItemKind::File } }
    }

    /// The very item its menu opened on is still there; else the log says so and nothing is to be done.
    fn still_there(&self) -> bool {
        let there = self.mark.is_some_and(|m| m.still(self.path()));
        if !there {
            log("start menu: the item is gone or another is in its place; nothing was done");
        }
        there
    }
}

/// The menu of a live test's made-up entry (`popup::open_test_long_menu`), with every command of the
/// look: nothing of it is read, and choosing one carries out nothing (`popup::choose_item`).
pub fn made_up(look: Look, by_keyboard: bool) -> Item {
    let works = Works { file: true, own_folder: true, deletable: true, renamable: true, admin: true, location: true, pinned: Some(false), properties: true, ..Works::default() };
    let found = Found { kind: Kind::Program, name: "Made up".into(), target: String::new(), dirs: Vec::new() };
    Item { look, found, works, all_users: None, program: None, pin: None, mark: None, by_keyboard }
}

/// Whether `command` opens a window of its own over the Start menu's place (the window that was in
/// front does not get the focus back first).
pub fn opens_something(command: Command) -> bool {
    use Command::*;
    matches!(command, Open | OpenAllUsers | Explore | ExploreAllUsers | RunAsAdmin | OpenFileLocation | Properties)
}

/// Carries out `command` on `item` (Expand, and Open on what a click opens, are the menu's own:
/// `popup`). The Start menu is closed or vanished by now.
pub fn run(command: Command, item: &Item) {
    use Command::*;
    // The menu that offered it is asked once more: a command it did not hold is never carried out.
    if !start_item::entries(item.look, item.found.kind, &item.works).contains(&Some(command)) {
        return;
    }
    let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    match command {
        Expand => {}
        Open => open_folder(item.path()),
        OpenAllUsers => {
            if let Some(dir) = &item.all_users {
                open_folder(dir);
            }
        }
        Explore => explore(item, item.path()),
        ExploreAllUsers => {
            if let Some(dir) = &item.all_users {
                explore(item, dir);
            }
        }
        RunAsAdmin => {
            crate::often::count(&item.found.name, &item.found.target);
            bevel_winkit::elevate::start_or(item.found.target.clone(), Verb::Admin, 0, || {
                log("start menu: the item cannot be run as administrator now; nothing was started");
            });
        }
        OpenFileLocation => {
            if let Some(program) = &item.program {
                open_location(program);
            }
        }
        PinToTaskbar | PinToStart | AddToQuickLaunch => {
            // (one of Bevel95's own programs has no mark: it is pinned by its fixed place)
            if let Some(dir) = crate::quick_launch::folder().filter(|_| item.mark.is_none() || item.still_there()) {
                let (seven, program) = (command == PinToTaskbar, item.program.clone());
                file_ops::create_named_shortcut(dir, item.found.name.clone(), item.found.target.clone(), move |link| {
                    // (announced to 7's slots before the file exists, as its Jump List's Pin does)
                    if let Some(program) = program.clone().filter(|_| seven) {
                        crate::seven_store::pinned_now(link, program);
                    }
                    crate::quick_launch::read_again();
                });
            }
        }
        // Asked first, as Quick Launch's Delete asks: the shortcut there goes to the Recycle Bin, the
        // program and its Start menu entry stay.
        UnpinFromTaskbar | UnpinFromStart => {
            if let Some((mark, pin)) = &item.pin {
                if mark.still(&pin.to_string_lossy()) {
                    crate::quick_launch::delete_shortcut(pin, item.by_keyboard);
                } else {
                    log("start menu: the pinned shortcut is gone or another is in its place; nothing was done");
                }
            }
        }
        Cut | Copy => {
            if item.still_there()
                && let Some(seq) = file_ops::put_on_clipboard(bar, &[item.file_target()], command == Cut)
            {
                let ids = if command == Cut { vec![item.path().to_string()] } else { Vec::new() };
                crate::desktop::set_cut(ids, seq);
            }
        }
        CreateShortcut => create_shortcut(item),
        Delete => ask_delete(item),
        Rename => open_rename(item),
        Properties => match item.found.kind {
            Kind::Computer => file_ops::properties(&[system(System::MyComputer)]),
            _ => crate::bar::item_properties(&[item.file_target()], item.by_keyboard),
        },
    }
}

fn system(system: System) -> Target {
    Target { id: system.id().to_string(), name: String::new(), kind: ItemKind::System(system) }
}

/// A folder window of `dir`: Bevel95's own where the look has them, else Windows' own.
fn open_folder(dir: &str) {
    if !(start_menu::own_folders_now() && crate::desktop::open_in_folder_window(dir)) {
        crate::window_list::launch(dir);
    }
}

/// Explore: the look's window with the tree of folders; Windows' own Explorer where the look has none.
fn explore(item: &Item, dir: &str) {
    let own = start_menu::own_folders_now();
    match item.found.kind {
        Kind::Computer if own => file_ops::explore(&[system(System::MyComputer)]),
        Kind::Computer => crate::window_list::launch("shell:MyComputerFolder"),
        Kind::ControlPanel => crate::window_list::launch("shell:ControlPanelFolder"),
        _ if own => file_ops::explore(&[Target { id: dir.to_string(), name: item.found.name.clone(), kind: ItemKind::Folder }]),
        _ => crate::window_list::launch(dir),
    }
}

/// The folder the program `program` is in: Bevel95's own window where the look has them, else Windows'
/// Explorer with the program selected.
fn open_location(program: &str) {
    let own = start_menu::own_folders_now();
    if own
        && let Some(dir) = Path::new(program).parent()
        && crate::desktop::open_in_folder_window(&dir.to_string_lossy())
    {
        return;
    }
    // (no file name holds a quotation mark; a path that does is no file's)
    if !program.contains('"') {
        crate::window_list::launch_with(&start_menu::windows_explorer(), &format!("/select,\"{program}\""));
    }
}

/// `then` runs on this thread with what `answer` brings (a file job's end, told on its own thread).
fn back_here<T: Send + 'static>(answer: Receiver<T>, then: impl FnOnce(T) + 'static) {
    let started = bevel_winkit::off_thread::run("start menu item", move || answer.recv().ok(), move |told: Option<T>| {
        if let Some(told) = told {
            then(told);
        }
    });
    if !started {
        log("start menu: no thread to hear how a file job ended; the menus catch up when they next open");
    }
}

/// Create Shortcut: "Shortcut to <name>" beside the item, in the person's own folder. A menu that shows
/// only the ticked programs gets it ticked, as Taskbar Properties' Add... does.
fn create_shortcut(item: &Item) {
    let Some(dir) = Path::new(item.path()).parent().map(Path::to_path_buf) else { return };
    if !item.still_there() {
        return;
    }
    let (tell, told) = std::sync::mpsc::channel();
    file_ops::create_shortcuts(&[item.file_target()], dir, move |link| drop(tell.send(link)));
    back_here(told, |link| {
        let places = start_menu::places_of(&[PathBuf::from(link)]);
        if shown_ticked()
            && let Some(place) = places.first()
        {
            start_menu::tick_too(place);
        }
        lists_changed(&places);
    });
}

fn shown_ticked() -> bool {
    with_app(|app| app.programs_shown) == Some(Shown::Ticked)
}

/// Open windows that list the programs read them again, those at `places` ticked where only the
/// ticked ones show; with none, a window's own choice not applied yet stays (the review of
/// 2026-12-24, 9).
fn lists_changed(places: &[String]) {
    match with_app(|app| app.programs_shown) {
        Some(shown) if !places.is_empty() => crate::properties_window::programs_added(places, shown),
        _ => crate::properties_window::programs_reread(),
    }
    crate::remove_window::programs_changed();
}

/// Delete: the look's question, then the Recycle Bin, only while it is still the very item.
fn ask_delete(item: &Item) {
    let Some(mark) = item.mark.filter(|_| item.still_there()) else { return };
    let target = item.file_target();
    let name = item.found.name.clone();
    let question = if item.is_folder() { Question::Folder(name) } else { Question::File(name) };
    let yes = move || {
        let path = target.id.clone();
        file_ops::delete_checked(target, move |p| mark.still(p), move |gone| {
            if gone {
                crate::often::deleted(&path);
                lists_changed(&[]);
            }
        });
    };
    crate::confirm_window::ask_then(question, item.by_keyboard, Box::new(yes));
}

thread_local! {
    /// What the open Rename window renames.
    static RENAMING: RefCell<Option<(Target, Mark)>> = const { RefCell::new(None) };
}

/// The Start menu's Rename window; under the 7 and Vista styles in that style's frame.
pub struct RenameItemHost {
    form: SevenFramed<RenameItem>,
}

impl Hosted for RenameItemHost {
    type F = SevenFramed<RenameItem>;
    fn form(&self) -> &Self::F {
        &self.form
    }
    fn form_mut(&mut self) -> &mut Self::F {
        &mut self.form
    }
    fn activate(part: Part) {
        if part != Part::Ok {
            close_rename();
            return;
        }
        let Some(typed) = kit::with::<RenameItemHost, _>(|h| h.form.inner.typed()).flatten() else {
            close_rename(); // the same name, or none: nothing to rename
            return;
        };
        if bevel_core::rename_warning::bad_name(&typed) {
            log("start menu: the name typed holds a character a file name cannot have; the window stays");
            let era = with_app(|app| app.era).unwrap_or_default();
            let (title, text) = bevel_core::rename_warning::bad_name_message(era);
            crate::confirm_window::message(&title, &text);
            return;
        }
        let renaming = RENAMING.with(|r| r.borrow_mut().take());
        close_rename();
        if let Some((target, mark)) = renaming {
            rename(target, mark, typed);
        }
    }
    fn request_close() {
        close_rename();
    }
    fn closed(&mut self) {
        RENAMING.with(|r| *r.borrow_mut() = None);
    }
}

/// Closes the Rename window, renaming nothing (also at a change of look, colours or size, and at the
/// bar's end).
pub fn close_rename() {
    kit::close::<RenameItemHost>();
}

fn open_rename(item: &Item) {
    let Some(mark) = item.mark.filter(|_| item.still_there()) else { return };
    // (an open one goes first: its `closed` forgets what it was renaming)
    close_rename();
    RENAMING.with(|r| *r.borrow_mut() = Some((item.file_target(), mark)));
    let keys = item.by_keyboard || item.look == Look::Win98;
    let seven = kit::seven_glass();
    let framed = seven.is_some();
    let form = SevenFramed::new(RenameItem::new(&item.found.name, keys), seven);
    let work = with_app(|app| app.monitor).unwrap_or_default();
    let opened = kit::open_framed(RenameItemHost { form }, framed, |w, h| {
        (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2)
    });
    if opened.is_none() {
        RENAMING.with(|r| *r.borrow_mut() = None);
    }
}

/// Renames `target` to `typed` with Windows' file machinery, only while it is the very item; its tick
/// and its line among the programs started most often go with it.
fn rename(target: Target, mark: Mark, typed: String) {
    let folder = target.kind == ItemKind::Folder;
    let old = target.id.clone();
    let place = if folder { start_menu::folder_place(&old) } else { start_menu::places_of(&[PathBuf::from(&old)]).into_iter().next() };
    let (tell, told) = std::sync::mpsc::channel();
    file_ops::rename_checked(target, typed, move |p| mark.still(p), move |end| drop(tell.send(end)));
    back_here(told, move |end| {
        let file_ops::RenameEnd::Renamed(new) = end else { return };
        // (a name that was taken can end in Windows giving another, or in nothing: what is at the new
        // name must be the item itself, or its lines would go to a stranger; the review, 4)
        if !mark.still(&new) {
            log("start menu: after the rename another item has that name; the lists stay as they are");
            return lists_changed(&[]);
        }
        let path = Path::new(&new);
        let shown = if folder { path.file_name() } else { path.file_stem() }.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        crate::often::renamed(&old, &new, (!folder).then_some(shown.as_str()));
        let ticked = place.and_then(|p| start_menu::rename_ticks(&p, &shown, folder)).filter(|_| shown_ticked());
        lists_changed(&ticked.into_iter().collect::<Vec<_>>());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder of the tests' own, gone when the test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("bevel95-start-item-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn found(kind: Kind, path: &Path) -> Found {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let folder = matches!(kind, Kind::Folder { .. });
        Found { kind, name, target: path.display().to_string(), dirs: if folder { vec![path.display().to_string()] } else { Vec::new() } }
    }

    #[test]
    fn only_what_is_strictly_inside_counts() {
        let root = Path::new(r"C:\Users\x\Start Menu\Programs");
        assert!(inside(Path::new(r"C:\Users\x\Start Menu\Programs\a.lnk"), root));
        assert!(inside(Path::new(r"c:\users\X\start menu\PROGRAMS\Kit\a.lnk"), root));
        for no in [
            r"C:\Users\x\Start Menu\Programs",
            r"C:\Users\x\Start Menu\Programs two\a.lnk",
            r"C:\Users\x\Start Menu\a.lnk",
            r"C:\Users\x\Start Menu\Programs\..\..\Documents\a.lnk",
            r"D:\Users\x\Start Menu\Programs\a.lnk",
            r"Start Menu\Programs\a.lnk",
            r"shell:AppsFolder\Made.Up_1a2b3c4d5e6f7!App",
            "",
        ] {
            assert!(!inside(Path::new(no), root), "{no}");
        }
        assert!(!inside(Path::new(r"\a\b"), Path::new("")), "no known folder: nothing is inside it");
    }

    /// Files and folders of a made-up Start Menu: what may be cut, deleted and renamed.
    #[test]
    fn a_made_up_start_menu_gives_each_item_what_works_on_it() {
        let dir = scratch("works");
        let (mine, all) = (dir.0.join("mine"), dir.0.join("all"));
        for d in [mine.join("Kit"), all.join("Kit"), all.join("Box")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let elsewhere = dir.0.join("Own program.exe");
        for f in [mine.join("One.lnk"), all.join("Two.lnk"), elsewhere.clone()] {
            std::fs::write(f, b"made up").unwrap();
        }
        let roots = (Some(mine.clone()), Some(all.clone()));
        let works = |f: &Found, everything| files_of(f, &roots, everything);

        let one = works(&found(Kind::Program, &mine.join("One.lnk")), true);
        assert!(one.file && one.own_folder && one.deletable && one.renamable && one.properties);
        let two = works(&found(Kind::Program, &all.join("Two.lnk")), true);
        assert!(two.file && !two.own_folder);
        // One of Bevel95's own programs, a Store app, a shortcut that is gone: no file commands.
        let own = works(&found(Kind::Program, &elsewhere), true);
        assert!(!own.file && !own.copy && own.properties);
        let app = Found { kind: Kind::Program, name: "App".into(), target: r"shell:AppsFolder\Made.Up_1a2b3c4d5e6f7!App".into(), dirs: Vec::new() };
        assert!(!works(&app, true).file && !works(&app, true).properties);
        assert!(!works(&found(Kind::Program, &mine.join("Gone.lnk")), true).file);
        // A pinned shortcut may be copied, never cut, deleted or renamed here.
        let pinned = works(&found(Kind::Pinned, &elsewhere), true);
        assert!(pinned.copy && !pinned.file);

        let folder = Kind::Folder { open: false };
        let whole = works(&found(folder, &all.join("Box")), true);
        assert!(whole.file && whole.deletable && whole.renamable && whole.all_users && !whole.yours);
        assert!(!works(&found(folder, &all.join("Box")), false).deletable, "it may hold programs the menu hides");
        let mut both = found(folder, &mine.join("Kit"));
        both.dirs.push(all.join("Kit").display().to_string());
        let merged = works(&both, true);
        assert!(merged.yours && merged.all_users && !merged.file && !merged.deletable && !merged.renamable);
        let mut labelled = found(folder, &all.join("Box"));
        labelled.name = "A label of Windows'".into();
        assert!(!works(&labelled, true).renamable);
        let bevels = Found { kind: folder, name: "Games".into(), target: String::new(), dirs: Vec::new() };
        assert_eq!(works(&bevels, true), Works::default());
        // The Programs folder itself is never an item.
        assert!(!works(&found(folder, &mine), true).file);
    }

    /// A file put in the item's place is another file; the item moved away and back is itself.
    #[test]
    fn an_item_is_remembered_by_what_it_is() {
        let dir = scratch("mark");
        let file = dir.0.join("One.lnk");
        std::fs::write(&file, b"made up").unwrap();
        let path = file.display().to_string();
        let mark = Mark::of(&path).unwrap();
        assert!(mark.still(&path));
        std::fs::rename(&file, dir.0.join("Away.lnk")).unwrap();
        assert!(!mark.still(&path), "gone");
        std::fs::write(&file, b"made up").unwrap();
        assert!(!mark.still(&path), "another file of the same name and contents");
        let folder = dir.0.join("Kit");
        std::fs::create_dir(&folder).unwrap();
        assert!(Mark::of(&folder.display().to_string()).is_some());
        assert_eq!(Mark::of(&dir.0.join("Nothing").display().to_string()), None);
    }

    /// A document, a Store app and a shortcut that cannot be read are no programs: neither Run as
    /// administrator nor pinning is offered on them; nothing is started here.
    #[test]
    fn only_a_program_is_offered_elevation_and_a_pin() {
        let dir = scratch("read");
        let broken = dir.0.join("Broken.lnk");
        std::fs::write(&broken, b"not a shortcut").unwrap();
        for target in [broken.display().to_string(), r"C:\no such folder\notes.txt".into(), r"shell:AppsFolder\Made.Up_1a2b3c4d5e6f7!App".into()] {
            let r = read_program(&target, &[]);
            assert!(r.runs == Some(Runs::Other) && r.program.is_none() && r.pin.is_none(), "{target}");
        }
        let r = read_program(r"C:\no such folder\tool.exe", &[broken]);
        assert_eq!((r.runs, r.program.as_deref(), r.pin), (Some(Runs::Program), Some(r"C:\no such folder\tool.exe"), None));
    }

    /// Read in the source: every command that changes a file asks for the very item first, and no
    /// start with administrator rights but Run as administrator's is here.
    #[test]
    fn what_changes_a_file_checks_the_item_first() {
        let source = include_str!("start_item.rs").split("#[cfg(test)]").next().unwrap();
        let body = |name: &str| {
            let at = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name}"));
            let rest = &source[at..];
            &rest[..rest.find("\n}\n").unwrap()]
        };
        for name in ["create_shortcut", "ask_delete", "open_rename"] {
            assert!(body(name).contains("item.still_there()"), "{name}");
        }
        assert!(body("run").contains("if item.still_there()\n                && let Some(seq) = file_ops::put_on_clipboard("));
        assert!(body("ask_delete").contains("move |p| mark.still(p)"));
        assert!(body("rename").contains("move |p| mark.still(p)"));
        assert_eq!(source.matches("Verb::Admin").count(), 1);
        assert!(!source.contains("remove_file") && !source.contains("remove_dir") && !source.contains("fs::rename"));
    }
}
