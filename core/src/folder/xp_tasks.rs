//! Windows XP's task pane ("Show common tasks in folders"), the blue pane at the left of XP's
//! folder window (XP folder windows, second round, step 1): drawn by XP SP3's shellstyle.dll, not
//! by luna (`private/probes/xp-folders/notes.md`, section 5; its style sheet
//! `shellstyle-uifile-1.txt`; the cuts `parts/27-*`, `cap-taskpane-*`).
//!
//! - The pane: 210 wide, a white line at its left and bottom, a vertical gradient 7BA2E7 to 6375D6
//!   over its height, 12 pixels of padding.
//! - Boxes 15 rows apart, 185 wide (168 beside the pane's own scroll bar): a header of 25 rows
//!   (shellstyle's bitmap 112 stretched: white to C6D3F7, the rounded top), its title Tahoma 8 bold
//!   215DC6 (428EFF under the pointer; the whole header is the button), the round button 21x23 at
//!   the header's right (100 to 103: collapse, expand, each with its hot state); then the body:
//!   D6DFF7 with a white line left, right and bottom, 12 and 10 pixels of padding.
//! - A link: its 16-pixel picture, its words Tahoma 8 215DC6 22 pixels after the picture's left
//!   edge plus 1, wrapped, 13-row lines, 4 rows between links; under the pointer 428EFF and
//!   underlined, the hand pointer.
//! - The Details box: the name in bold, the type, then the facts 5 rows apart.
//!
//! Which boxes and links show follows the survey's table (`boxes`); what each link opens is the
//! folder program's (`programs/folders`, `xp_task`).

use super::Scroll;
use super::Space;
use super::art::DriveKind;
use super::status;
use super::web::{Info, Kind, What};
use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;
use crate::theme::Era;
use crate::xp_icons::{self, XpIcon};

/// The pane's width (window x 4..213 on the owner's XP).
pub const PANE_W: i32 = 210;
/// The pane shows while the window's inside is at least this wide (PROVISIONAL: XP's own rule was
/// not measured; this keeps a file area as wide as the pane).
pub const MIN_INSIDE_W: i32 = 2 * PANE_W;
/// The pane's own scroll bar while its boxes are taller than it (Luna's, 17 wide).
pub const SCROLL_W: i32 = 17;

const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF00_0000;
/// The gradient's top and bottom (`sectionlist`).
const TOP: (i32, i32, i32) = (123, 162, 231);
const BOTTOM: (i32, i32, i32) = (99, 117, 214);
/// A box's body (`tasklist`).
const BODY: u32 = 0xFFD6_DFF7;
/// A title or a link, and under the pointer.
const TEXT: u32 = 0xFF21_5DC6;
const HOT: u32 = 0xFF42_8EFF;
/// A link with nothing to open (PROVISIONAL: XP greyed none; Luna's grey text).
const GRAYED: u32 = 0xFFAC_A899;

/// The pane's padding inside its white line, and between boxes.
const PAD: i32 = 12;
const GAP: i32 = 15;
const HEADER_H: i32 = 25;
/// A header's title: 13 in, its letters' cell 7 rows down (the owner's XP).
const TITLE_X: i32 = 13;
const TITLE_Y: i32 = 7;
/// The round button: 21 x 23, 24 from the header's right edge, 2 rows down.
const BUTTON_W: i32 = 21;
const BUTTON_RIGHT: i32 = 24;
/// The body: links' pictures 13 in (the white line and 12 of padding), their words 36 in, 10 rows
/// of padding above and below; the words wrap 17 before the body's right edge.
const PAD_Y: i32 = 10;
const ICON_X: i32 = 13;
const TEXT_X: i32 = 36;
const TEXT_RIGHT: i32 = 17;
const LINE: i32 = 13;
const TASK_GAP: i32 = 4;
const DETAIL_GAP: i32 = 5;
/// The Details box's text: 14 in (the owner's XP; one more than the links' pictures).
const DETAIL_X: i32 = 14;
/// The underline under a link's words: this many rows below their cell's top.
const UNDERLINE_Y: i32 = 11;

const HEADER: crate::art::Pic = crate::art::pic_exactly::<{ 186 * 21 * 4 }>("xp/taskpane-header", Look::WinXp);
const BUTTONS: crate::art::Pic = crate::art::pic_exactly::<{ 21 * 92 * 4 }>("xp/taskpane-button", Look::WinXp);

/// A box of the pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Section {
    System,
    /// The Recycle Bin's own box (Recycle Bin Tasks), while it holds something.
    Bin,
    Files,
    Places,
    Details,
}

impl Section {
    pub const ALL: [Section; 5] = [Section::System, Section::Bin, Section::Files, Section::Places, Section::Details];

    pub fn title(self) -> &'static str {
        match self {
            Section::System => "System Tasks",
            Section::Bin => "Recycle Bin Tasks",
            Section::Files => "File and Folder Tasks",
            Section::Places => "Other Places",
            Section::Details => "Details",
        }
    }

    /// Its word in folders.txt.
    pub fn key(self) -> &'static str {
        match self {
            Section::System => "system",
            Section::Bin => "bin",
            Section::Files => "files",
            Section::Places => "places",
            Section::Details => "details",
        }
    }

    pub fn from_key(word: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.key() == word)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A place Other Places goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other {
    /// The folder the window's place is in (its name and picture: `Pane::parent`).
    Parent,
    Desktop,
    MyComputer,
    MyDocuments,
    /// XP's Shared Documents: today's Public Documents.
    SharedDocuments,
    NetworkPlaces,
    ControlPanel,
}

/// What a link does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    SystemInformation,
    AddRemove,
    ChangeSetting,
    NewFolder,
    Rename,
    Move,
    Copy,
    Publish,
    Share,
    Email,
    Print,
    Delete,
    /// The Recycle Bin's: Empty the Recycle Bin, Restore this item or the selected items, Restore
    /// all items (nothing selected).
    EmptyBin,
    Restore,
    RestoreAll,
    Go(Other),
}

impl Task {
    /// A link with nothing in today's Windows to open (drawn greyed, never dead): Publish to the
    /// Web (XP's Web Publishing Wizard and its services are gone).
    pub fn grayed(self) -> bool {
        self == Task::Publish
    }
}

/// What a press in the pane is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// A box's header (its title and round button): folds or unfolds the box.
    Header(Section),
    Task(Task),
    Scroll(Scroll),
}

/// What the folder the window shows is in (Other Places' first link in a plain folder).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parent {
    Folder,
    Drive(DriveKind),
    MyDocuments,
    MyComputer,
    Desktop,
}

/// A link's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pic {
    Xp(XpIcon),
    /// One of the pane's own pictures (`xp4/icon/task-<name>-16`).
    Task(&'static str),
}

/// The pane's state in a window (the platform fills `parent`, `drive`, `printable` and `open`).
#[derive(Clone, Debug, Default)]
pub struct Pane {
    /// Each box folded or not; `None`: XP's own default (Details open only in My Computer).
    pub open: [Option<bool>; 5],
    pub scroll: i32,
    pub hot: Option<Hit>,
    /// The folder the place is in: its name and kind.
    pub parent: Option<(String, Parent)>,
    /// The place's drive kind when it is a drive's root (Details' type).
    pub drive: Option<DriveKind>,
    /// Whether a file of this name has Windows' Print command ("Print this file" shows only then).
    pub printable: Option<fn(&str) -> bool>,
    /// The place shown, counted (a new one at every place shown), and the place and the selected
    /// items' ids when a link was pressed: the link acts at its release only for exactly these
    /// (the review of 2026-11-30, finding 3).
    pub place: u64,
    pub pressed_for: Option<(u64, Vec<String>)>,
}

impl Pane {
    /// Whether `section`'s box is open in a place of `kind`.
    pub fn is_open(&self, section: Section, kind: Kind) -> bool {
        self.open[section.index()].unwrap_or(section != Section::Details || kind == Kind::MyComputer)
    }

    /// Folds or unfolds `section`'s box; its new state.
    pub fn toggle(&mut self, section: Section, kind: Kind) -> bool {
        let open = !self.is_open(section, kind);
        self.open[section.index()] = Some(open);
        open
    }
}

/// A link as the table gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub task: Task,
    pub label: String,
    pub pic: Pic,
}

/// A box and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskBox {
    pub section: Section,
    pub links: Vec<Link>,
    /// The Details box's lines: the words and whether bold.
    pub details: Vec<(String, bool)>,
}

/// What the table is decided by.
pub struct Facts<'a> {
    pub kind: Kind,
    pub place_name: &'a str,
    /// The items selected (the one with the focus first) and how many.
    pub selection: &'a [Info],
    pub count: usize,
    /// The items the place shows (the Recycle Bin's box only while it holds something).
    pub shown: usize,
    pub space: Option<Space>,
    pub pane: &'a Pane,
}

fn link(task: Task, label: impl Into<String>, pic: Pic) -> Link {
    Link { task, label: label.into(), pic }
}

fn drive_icon(kind: DriveKind) -> XpIcon {
    match kind {
        DriveKind::Floppy | DriveKind::Floppy525 => XpIcon::DriveFloppy,
        DriveKind::CdRom => XpIcon::DriveCd,
        _ => XpIcon::DriveFixed,
    }
}

fn drive_type(kind: DriveKind) -> &'static str {
    match kind {
        DriveKind::Floppy | DriveKind::Floppy525 => "3\u{bd} Inch Floppy Disk",
        DriveKind::CdRom => "CD Drive",
        DriveKind::Removable => "Removable Disk",
        DriveKind::Network => "Network Drive",
        DriveKind::RamDisk => "RAM Disk",
        DriveKind::Fixed => "Local Disk",
    }
}

fn place_link(other: Other, pane: &Pane) -> Option<Link> {
    let (label, pic) = match other {
        Other::Parent => {
            let (name, parent) = pane.parent.as_ref()?;
            let pic = match parent {
                Parent::Folder => Pic::Xp(XpIcon::Folder),
                Parent::Drive(k) => Pic::Xp(drive_icon(*k)),
                Parent::MyDocuments => Pic::Xp(XpIcon::MyDocuments),
                Parent::MyComputer => Pic::Xp(XpIcon::MyComputer),
                Parent::Desktop => Pic::Task("desktop"),
            };
            (name.clone(), pic)
        }
        Other::Desktop => ("Desktop".into(), Pic::Task("desktop")),
        Other::MyComputer => ("My Computer".into(), Pic::Xp(XpIcon::MyComputer)),
        Other::MyDocuments => ("My Documents".into(), Pic::Xp(XpIcon::MyDocuments)),
        Other::SharedDocuments => ("Shared Documents".into(), Pic::Xp(XpIcon::Folder)),
        Other::NetworkPlaces => ("My Network Places".into(), Pic::Xp(XpIcon::MyNetworkPlaces)),
        Other::ControlPanel => ("Control Panel".into(), Pic::Xp(XpIcon::ControlPanel)),
    };
    Some(link(Task::Go(other), label, pic))
}

/// The parent's own link stands for the place of the same kind further down (XP listed each
/// place once).
fn same_place(parent: Option<Parent>, other: Other) -> bool {
    matches!((parent, other), (Some(Parent::MyDocuments), Other::MyDocuments) | (Some(Parent::MyComputer), Other::MyComputer) | (Some(Parent::Desktop), Other::Desktop))
}

/// Whether a link acts for a selection of these kinds (the review of 2026-11-30, findings 1 and 9):
/// what acts on files acts only when every selected item is a real file or folder (never the
/// Desktop place's own icons, drives, Control Panel), as the menus offer a command only when every
/// selected icon has it; Rename and Delete only when the menus offer them; Share on the folder
/// shown or one selected folder (always). A link that does not act is drawn greyed and does nothing.
pub fn offered(task: Task, kinds: &[crate::desktop::ItemKind]) -> bool {
    use crate::desktop::{DesktopCommand as D, ItemKind as K, item_entries};
    let files = !kinds.is_empty() && kinds.iter().all(|k| matches!(k, K::Folder | K::File));
    match task {
        Task::Move | Task::Copy | Task::Email => files,
        Task::Print => files && kinds.len() == 1 && kinds[0] == K::File,
        Task::Rename => files && item_entries(kinds).contains(&Some(D::Rename)),
        Task::Delete => files && item_entries(kinds).contains(&Some(D::Delete)),
        // (Share: one selected folder, else the folder shown)
        _ => true,
    }
}

/// The survey's table: which boxes and links show for the place and the selection.
pub fn boxes(f: &Facts) -> Vec<TaskBox> {
    let mut out = Vec::new();
    let one = (f.count == 1).then(|| f.selection.first()).flatten();
    if f.kind == Kind::RecycleBin {
        // XP SP3's Recycle Bin (2026-12-07): its box only while it holds something.
        if f.shown > 0 {
            let restore = match f.count {
                0 => link(Task::RestoreAll, "Restore all items", Pic::Task("restore")),
                1 => link(Task::Restore, "Restore this item", Pic::Task("restore")),
                _ => link(Task::Restore, "Restore the selected items", Pic::Task("restore")),
            };
            let links = vec![link(Task::EmptyBin, "Empty the Recycle Bin", Pic::Xp(XpIcon::RecycleEmpty)), restore];
            out.push(TaskBox { section: Section::Bin, links, details: Vec::new() });
        }
    } else if f.kind == Kind::MyComputer {
        let links = vec![
            link(Task::SystemInformation, "View system information", Pic::Task("system-information")),
            link(Task::AddRemove, "Add or remove programs", Pic::Task("add-remove")),
            link(Task::ChangeSetting, "Change a setting", Pic::Xp(XpIcon::ControlPanel)),
        ];
        out.push(TaskBox { section: Section::System, links, details: Vec::new() });
    } else {
        let what = one.map(|i| i.what);
        let links = match (f.count, what) {
            (0, _) | (1, Some(What::Drive(..) | What::ControlPanel | What::Printers | What::Own)) => vec![
                link(Task::NewFolder, "Make a new folder", Pic::Task("new-folder")),
                link(Task::Publish, "Publish this folder to the Web", Pic::Task("publish")),
                link(Task::Share, "Share this folder", Pic::Task("share")),
            ],
            (1, Some(What::Folder)) => vec![
                link(Task::Rename, "Rename this folder", Pic::Task("rename")),
                link(Task::Move, "Move this folder", Pic::Task("move")),
                link(Task::Copy, "Copy this folder", Pic::Task("copy")),
                link(Task::Publish, "Publish this folder to the Web", Pic::Task("publish")),
                link(Task::Share, "Share this folder", Pic::Task("share")),
                link(Task::Email, "E-mail this folder's files", Pic::Task("e-mail")),
                link(Task::Delete, "Delete this folder", Pic::Task("delete")),
            ],
            (1, _) => {
                let mut l = vec![
                    link(Task::Rename, "Rename this file", Pic::Task("rename")),
                    link(Task::Move, "Move this file", Pic::Task("move")),
                    link(Task::Copy, "Copy this file", Pic::Task("copy")),
                    link(Task::Publish, "Publish this file to the Web", Pic::Task("publish")),
                    link(Task::Email, "E-mail this file", Pic::Task("e-mail")),
                ];
                let name = one.map_or("", |i| i.file_name.as_str());
                if f.pane.printable.is_some_and(|p| p(name)) {
                    l.push(link(Task::Print, "Print this file", Pic::Task("print")));
                }
                l.push(link(Task::Delete, "Delete this file", Pic::Task("delete")));
                l
            }
            _ => vec![
                link(Task::Move, "Move the selected items", Pic::Task("move")),
                link(Task::Copy, "Copy the selected items", Pic::Task("copy")),
                link(Task::Publish, "Publish the selected items to the Web", Pic::Task("publish")),
                link(Task::Email, "E-mail the selected items", Pic::Task("e-mail")),
                link(Task::Delete, "Delete the selected items", Pic::Task("delete")),
            ],
        };
        out.push(TaskBox { section: Section::Files, links, details: Vec::new() });
    }
    let places: &[Other] = match f.kind {
        Kind::MyComputer => &[Other::NetworkPlaces, Other::MyDocuments, Other::SharedDocuments, Other::ControlPanel],
        Kind::RecycleBin => &[Other::Desktop, Other::MyDocuments, Other::MyComputer, Other::NetworkPlaces],
        Kind::MyDocuments => &[Other::Desktop, Other::SharedDocuments, Other::MyComputer, Other::NetworkPlaces],
        Kind::Drive => &[Other::MyComputer, Other::MyDocuments, Other::SharedDocuments, Other::NetworkPlaces],
        Kind::Folder => &[Other::Parent, Other::MyDocuments, Other::SharedDocuments, Other::MyComputer, Other::NetworkPlaces],
    };
    let parent = f.pane.parent.as_ref().map(|p| p.1).filter(|_| f.kind == Kind::Folder);
    let links = places.iter().filter(|&&o| !same_place(parent, o)).filter_map(|&o| place_link(o, f.pane)).collect();
    out.push(TaskBox { section: Section::Places, links, details: Vec::new() });
    out.push(TaskBox { section: Section::Details, links: Vec::new(), details: details(f, one) });
    out
}

/// The Details box's lines (the name bold first).
fn details(f: &Facts, one: Option<&Info>) -> Vec<(String, bool)> {
    let space_lines = |space: Option<Space>| -> Vec<(String, bool)> {
        space
            .map(|s| vec![(format!("Free Space: {}", status::size_in(Era::Win2000, s.free)), false), (format!("Total Size: {}", status::size_in(Era::Win2000, s.capacity)), false)])
            .unwrap_or_default()
    };
    if f.count > 1 {
        return vec![(format!("{} items selected.", f.count), false)];
    }
    if let Some(i) = one {
        let mut out = vec![(i.name.clone(), true), (i.type_name.clone(), false)];
        match i.what {
            What::File => {
                if i.modified != 0 {
                    out.push((format!("Date Modified: {}", long_date(i.modified)), false));
                }
                out.push((format!("Size: {}", status::size_in(Era::Win2000, i.size)), false));
            }
            What::Folder if i.modified != 0 => out.push((format!("Date Modified: {}", long_date(i.modified)), false)),
            What::Drive(_, space) => out.extend(space_lines(space)),
            _ => {}
        }
        return out.into_iter().filter(|(t, _)| !t.is_empty()).collect();
    }
    let mut out = vec![(f.place_name.to_string(), true)];
    match f.kind {
        Kind::MyComputer | Kind::MyDocuments | Kind::RecycleBin => out.push(("System Folder".into(), false)),
        Kind::Drive => {
            out.push((drive_type(f.pane.drive.unwrap_or(DriveKind::Fixed)).into(), false));
            out.extend(space_lines(f.space));
        }
        Kind::Folder => out.push(("File Folder".into(), false)),
    }
    out
}

/// A local time as XP's Details box wrote it: "Sunday, November 29, 2026, 7:53 PM".
pub fn long_date(local: u64) -> String {
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let short = crate::desktop_icons::date_text(Era::Win2000, local);
    let (date, time) = short.split_once(' ').unwrap_or((&short, ""));
    let mut parts = date.split('/').map(|p| p.parse::<usize>().unwrap_or(1));
    let (m, d, y) = (parts.next().unwrap_or(1), parts.next().unwrap_or(1), parts.next().unwrap_or(1601));
    // 1601-01-01 was a Monday.
    let days = local / 600_000_000 / 1440;
    let weekday = DAYS[(days % 7) as usize];
    format!("{weekday}, {} {d}, {y}, {time}", MONTHS[(m.clamp(1, 12)) - 1])
}

/// A link laid out (pane coordinates, before scrolling).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaidLink {
    pub task: Task,
    pub pic: Pic,
    pub icon: (i32, i32),
    pub lines: Vec<String>,
    pub text: (i32, i32),
    /// The area a press on the link takes: its picture and its words.
    pub hit: Rect,
}

/// A box laid out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaidBox {
    pub section: Section,
    pub open: bool,
    pub header: Rect,
    /// The body (`None` while folded).
    pub body: Option<Rect>,
    pub links: Vec<LaidLink>,
    /// The Details box's lines: where (pen x, cell top), the words, bold.
    pub lines: Vec<(i32, i32, String, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    pub boxes: Vec<LaidBox>,
    /// From the pane's top to the last box's bottom and the padding under it.
    pub height: i32,
}

/// Lays the boxes out in a pane `width` wide (its own scroll bar inside when `bar`).
pub fn lay_out(regular: &Font, bold: &Font, boxes: &[TaskBox], open: impl Fn(Section) -> bool, width: i32, bar: bool) -> Laid {
    let x = 1 + PAD;
    let w = (width - 1 - 2 * PAD - if bar { SCROLL_W } else { 0 }).max(BUTTON_RIGHT + 1);
    let mut y = PAD;
    let mut out = Vec::new();
    for b in boxes {
        let header = Rect::new(x, y, w, HEADER_H);
        let is_open = open(b.section);
        let mut links = Vec::new();
        let mut lines = Vec::new();
        let mut body = None;
        if is_open {
            let top = header.bottom();
            let mut cy = top + PAD_Y;
            for (k, l) in b.links.iter().enumerate() {
                if k > 0 {
                    cy += TASK_GAP;
                }
                let words = super::web::wrap(regular, &l.label, (w - TEXT_X - TEXT_RIGHT).max(1));
                let tw = words.iter().map(|s| regular.measure(s)).max().unwrap_or(0);
                let h = (words.len() as i32 * LINE).max(16);
                let hit = Rect::new(x + ICON_X, cy, TEXT_X - ICON_X + tw, h);
                links.push(LaidLink { task: l.task, pic: l.pic, icon: (x + ICON_X, cy), lines: words, text: (x + TEXT_X, cy), hit });
                cy += h;
            }
            for (k, (text, is_bold)) in b.details.iter().enumerate() {
                // The type follows the name without a gap (`InfoType`), every other line 5 rows on.
                if k > 1 {
                    cy += DETAIL_GAP;
                }
                let font = if *is_bold { bold } else { regular };
                for line in super::web::wrap(font, text, (w - 2 * (1 + PAD)).max(1)) {
                    lines.push((x + DETAIL_X, cy, line, *is_bold));
                    cy += LINE;
                }
            }
            cy += PAD_Y + 1;
            body = Some(Rect::new(x, top, w, cy - top));
            y = cy;
        } else {
            y = header.bottom();
        }
        out.push(LaidBox { section: b.section, open: is_open, header, body, links, lines });
        y += GAP;
    }
    Laid { boxes: out, height: y - GAP + PAD }
}

/// What of the laid pane is at (`x`, `y`) (pane coordinates, scrolling counted).
pub fn hit(laid: &Laid, x: i32, y: i32) -> Option<Hit> {
    for b in &laid.boxes {
        if b.header.contains(x, y) {
            return Some(Hit::Header(b.section));
        }
        if let Some(l) = b.links.iter().find(|l| l.hit.contains(x, y)) {
            return Some(Hit::Task(l.task));
        }
    }
    None
}

fn task_icon(pic: Pic) -> Icon {
    match pic {
        Pic::Xp(x) => xp_icons::icon(x, 16),
        Pic::Task(name) => crate::luna::icon_of(task_bytes(name), 16),
    }
}

fn task_bytes(name: &str) -> &'static [u8] {
    macro_rules! k {
        ($($name:literal),*) => {
            match name {
                $($name => const { crate::art::pic(concat!("xp4/icon/task-", $name, "-16"), Look::WinXp) }.bytes(),)*
                _ => const { crate::art::pic("xp4/icon/task-desktop-16", Look::WinXp) }.bytes(),
            }
        };
    }
    k!("system-information", "add-remove", "new-folder", "publish", "share", "rename", "move", "copy", "e-mail", "print", "delete", "desktop", "restore")
}

/// The gradient's colour on row `row` of `rows`.
fn gradient(row: i32, rows: i32) -> u32 {
    let n = (rows - 1).max(1);
    let row = row.clamp(0, n);
    let mix = |a: i32, b: i32| ((a * (n - row) + b * row) / n) as u32;
    0xFF00_0000 | mix(TOP.0, BOTTOM.0) << 16 | mix(TOP.1, BOTTOM.1) << 8 | mix(TOP.2, BOTTOM.2)
}

/// The pane's own scroll bar: the thumb's place and length, the arrow or page held down, the arrow
/// under the pointer, the thumb's state.
pub type Bar = ((i32, i32), Option<Scroll>, Option<Scroll>, crate::luna_scroll::State);

/// Paints the pane into `fb` at `r` (window pixels): its boxes `scroll` rows up, `hot` under the
/// pointer, `bar`: its scroll bar while it scrolls (`Bar`).
#[allow(clippy::too_many_arguments)]
pub fn paint(fb: &mut Framebuffer, r: Rect, laid: &Laid, regular: &Font, bold: &Font, scroll: i32, hot: Option<Hit>, grayed: impl Fn(Task) -> bool, bar: Option<Bar>) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    crate::luna::within((r.x, r.y), None, || paint_pane(fb, r, laid, regular, bold, scroll, hot, grayed, bar));
}

/// The 1x picture of the pane's header or its round buttons (all states).
pub fn picture(part: crate::luna::Part) -> Icon {
    if part == crate::luna::Part::TaskHeader { crate::luna::icon_of(HEADER, 186) } else { crate::luna::icon_of(BUTTONS, BUTTON_W) }
}

#[allow(clippy::too_many_arguments)]
fn paint_pane(fb: &mut Framebuffer, r: Rect, laid: &Laid, regular: &Font, bold: &Font, scroll: i32, hot: Option<Hit>, grayed: impl Fn(Task) -> bool, bar: Option<Bar>) {
    use crate::luna::Part;
    let mut p = Framebuffer::new(r.w, r.h, WHITE);
    for row in 0..r.h - 1 {
        // Over the boxes' whole height while they are taller than the pane (the owner's XP).
        p.hline(1, row, r.w - 1, gradient(row + scroll, laid.height.max(r.h - 1)));
    }
    let header = crate::luna::icon_of(HEADER, 186);
    let buttons = crate::luna::icon_of(BUTTONS, BUTTON_W);
    for b in &laid.boxes {
        let h = Rect::new(b.header.x, b.header.y - scroll, b.header.w, b.header.h);
        crate::luna::lay_part(&mut p, Part::TaskHeader, &header, 1, 0, (3, 1, 2, 0), h);
        let is_hot = hot == Some(Hit::Header(b.section));
        let title = bold.elide(b.section.title(), h.w - TITLE_X - BUTTON_RIGHT - 4);
        bold.draw(&mut p, h.x + TITLE_X, h.y + TITLE_Y, &title, if is_hot { HOT } else { TEXT });
        let state = if b.open { 0 } else { 2 } + i32::from(is_hot);
        let at = (h.right() - BUTTON_RIGHT, h.y + 2);
        crate::luna::lay_icon_part(&mut p, Part::TaskButton, &buttons, 4, state, at.0, at.1);
        let Some(body) = b.body else { continue };
        let body = Rect::new(body.x, body.y - scroll, body.w, body.h);
        p.fill(body, BODY);
        p.vline(body.x, body.y, body.h, WHITE);
        p.vline(body.right() - 1, body.y, body.h, WHITE);
        p.hline(body.x, body.bottom() - 1, body.w, WHITE);
        for l in &b.links {
            let gray = grayed(l.task);
            let mut icon = task_icon(l.pic);
            if gray {
                for px in &mut icon.pixels {
                    *px = (*px & 0x00FF_FFFF) | (((*px >> 24) / 2) << 24);
                }
            }
            p.draw_icon(&icon, l.icon.0, l.icon.1 - scroll);
            let lit = !gray && hot == Some(Hit::Task(l.task));
            let color = if gray {
                GRAYED
            } else if lit {
                HOT
            } else {
                TEXT
            };
            for (k, line) in l.lines.iter().enumerate() {
                let ty = l.text.1 - scroll + k as i32 * LINE;
                regular.draw(&mut p, l.text.0, ty, line, color);
                if lit {
                    p.hline(l.text.0, ty + UNDERLINE_Y, regular.measure(line), color);
                }
            }
        }
        for (x, y, text, is_bold) in &b.lines {
            (if *is_bold { bold } else { regular }).draw(&mut p, *x, y - scroll, text, BLACK);
        }
    }
    if let Some(((at, len), held, hot, thumb)) = bar {
        use crate::luna_scroll::{Arrow, State};
        let v = Rect::new(r.w - SCROLL_W, 0, SCROLL_W, r.h - 1);
        let st = |s: Scroll| if held == Some(s) { State::Pressed } else if held.is_none() && hot == Some(s) { State::Hot } else { State::Normal };
        crate::luna_scroll::track(&mut p, v, true, State::Normal);
        crate::luna_scroll::arrow(&mut p, Rect::new(v.x, v.y, SCROLL_W, SCROLL_W), Arrow::Up, st(Scroll::Up));
        crate::luna_scroll::arrow(&mut p, Rect::new(v.x, v.bottom() - SCROLL_W, SCROLL_W, SCROLL_W), Arrow::Down, st(Scroll::Down));
        if len > 0 {
            crate::luna_scroll::thumb(&mut p, Rect::new(v.x, at, SCROLL_W, len), true, thumb);
        }
    }
    fb.blit(&p, r.x, r.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, what: What) -> Info {
        Info { name: name.into(), file_name: name.into(), type_name: "Text Document".into(), size: 3113, modified: 0, what, attributes: None, origin: String::new() }
    }

    fn labels(f: &Facts) -> Vec<(Section, Vec<String>)> {
        boxes(f).into_iter().map(|b| (b.section, b.links.into_iter().map(|l| l.label).collect())).collect()
    }

    fn facts<'a>(kind: Kind, selection: &'a [Info], pane: &'a Pane) -> Facts<'a> {
        Facts { kind, place_name: "Test Folder", selection, count: selection.len(), shown: selection.len(), space: None, pane }
    }

    #[test]
    fn the_survey_table() {
        let mut pane = Pane { parent: Some(("QEMU VVFAT (E:)".into(), Parent::Drive(DriveKind::Fixed))), printable: Some(|n| n.ends_with(".txt")), ..Pane::default() };
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let my_computer = labels(&facts(Kind::MyComputer, &[], &pane));
        assert_eq!(my_computer[0], (Section::System, s(&["View system information", "Add or remove programs", "Change a setting"])));
        assert_eq!(my_computer[1], (Section::Places, s(&["My Network Places", "My Documents", "Shared Documents", "Control Panel"])));
        assert_eq!(my_computer[2].0, Section::Details);
        let plain = labels(&facts(Kind::Folder, &[], &pane));
        assert_eq!(plain[0].1, s(&["Make a new folder", "Publish this folder to the Web", "Share this folder"]));
        assert_eq!(plain[1].1, s(&["QEMU VVFAT (E:)", "My Documents", "Shared Documents", "My Computer", "My Network Places"]));
        let file = [info("Notes.txt", What::File)];
        assert_eq!(
            labels(&facts(Kind::Folder, &file, &pane))[0].1,
            s(&["Rename this file", "Move this file", "Copy this file", "Publish this file to the Web", "E-mail this file", "Print this file", "Delete this file"])
        );
        let data = [info("Report.dat", What::File)];
        assert!(!labels(&facts(Kind::Folder, &data, &pane))[0].1.contains(&"Print this file".to_string()));
        let folder = [info("Sub Folder", What::Folder)];
        assert_eq!(
            labels(&facts(Kind::Folder, &folder, &pane))[0].1,
            s(&["Rename this folder", "Move this folder", "Copy this folder", "Publish this folder to the Web", "Share this folder", "E-mail this folder's files", "Delete this folder"])
        );
        let two = [info("a.txt", What::File), info("b.txt", What::File)];
        assert_eq!(
            labels(&facts(Kind::Folder, &two, &pane))[0].1,
            s(&["Move the selected items", "Copy the selected items", "Publish the selected items to the Web", "E-mail the selected items", "Delete the selected items"])
        );
        assert_eq!(labels(&facts(Kind::MyDocuments, &[], &pane))[1].1, s(&["Desktop", "Shared Documents", "My Computer", "My Network Places"]));
        assert_eq!(labels(&facts(Kind::Drive, &[], &pane))[1].1, s(&["My Computer", "My Documents", "Shared Documents", "My Network Places"]));
        // A folder in My Documents: its parent stands for My Documents.
        pane.parent = Some(("My Documents".into(), Parent::MyDocuments));
        assert_eq!(labels(&facts(Kind::Folder, &[], &pane))[1].1, s(&["My Documents", "Shared Documents", "My Computer", "My Network Places"]));
        assert!(Task::Publish.grayed() && !Task::Email.grayed());
    }

    /// XP SP3's Recycle Bin (2026-12-07): Recycle Bin Tasks only while it holds something, its
    /// Restore link as the selection is, and its own Other Places.
    #[test]
    fn the_recycle_bins_boxes() {
        let pane = Pane::default();
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let empty = labels(&facts(Kind::RecycleBin, &[], &pane));
        assert_eq!(empty.iter().map(|b| b.0).collect::<Vec<_>>(), [Section::Places, Section::Details]);
        assert_eq!(empty[0].1, s(&["Desktop", "My Documents", "My Computer", "My Network Places"]));
        let held = Facts { shown: 2, ..facts(Kind::RecycleBin, &[], &pane) };
        assert_eq!(labels(&held)[0], (Section::Bin, s(&["Empty the Recycle Bin", "Restore all items"])));
        let one = [info("Notes.txt", What::File)];
        assert_eq!(labels(&facts(Kind::RecycleBin, &one, &pane))[0].1, s(&["Empty the Recycle Bin", "Restore this item"]));
        let two = [info("a.txt", What::File), info("b.txt", What::File)];
        assert_eq!(boxes(&facts(Kind::RecycleBin, &two, &pane))[0].links.iter().map(|l| l.task).collect::<Vec<_>>(), [Task::EmptyBin, Task::Restore]);
        assert_eq!(labels(&facts(Kind::RecycleBin, &two, &pane))[0].1[1], "Restore the selected items");
        assert!(!pane.is_open(Section::Details, Kind::RecycleBin) && pane.is_open(Section::Bin, Kind::RecycleBin));
    }

    #[test]
    fn the_boxes_are_remembered_in_folders_txt() {
        use crate::folder::saved::Saved;
        let mut s = Saved::default();
        s.xp_task_boxes.insert("details".into(), true);
        s.xp_task_boxes.insert("files".into(), false);
        let text = s.text();
        assert!(text.contains("xp_task_box details = open\n") && text.contains("xp_task_box files = closed\n"));
        assert_eq!(Saved::parse(&text).xp_task_boxes, s.xp_task_boxes);
        assert!(Saved::parse("xp_task_box nonsense = open\n").xp_task_boxes.is_empty());
        assert!(Saved::default().text().lines().all(|l| !l.starts_with("xp_task_box")), "nothing written until changed");
    }

    /// Every link that acts on files is one the folder program carries out through its existing
    /// commands (`programs/folders`, `xp_task`): the core marks them as acting on files.
    #[test]
    fn file_links_act_on_files() {
        use crate::folder::{Part, acts_on_files};
        for t in [Task::NewFolder, Task::Rename, Task::Move, Task::Copy, Task::Delete, Task::Email, Task::Print, Task::Share] {
            assert!(acts_on_files(Part::XpTask(Hit::Task(t))), "{t:?}");
        }
        for t in [Task::Go(Other::MyComputer), Task::SystemInformation] {
            assert!(!acts_on_files(Part::XpTask(Hit::Task(t))), "{t:?}");
        }
    }

    #[test]
    fn details_and_folding() {
        let pane = Pane::default();
        assert!(pane.is_open(Section::Details, Kind::MyComputer) && !pane.is_open(Section::Details, Kind::Folder));
        assert!(pane.is_open(Section::Files, Kind::Folder));
        let mut p = pane.clone();
        assert!(p.toggle(Section::Details, Kind::Folder));
        assert!(p.is_open(Section::Details, Kind::Drive));
        let f = Facts { place_name: "My Computer", ..facts(Kind::MyComputer, &[], &pane) };
        assert_eq!(boxes(&f)[2].details, vec![("My Computer".to_string(), true), ("System Folder".to_string(), false)]);
        let t = crate::desktop_icons::local_filetime(2026, 11, 29, 19, 53);
        assert_eq!(long_date(t), "Sunday, November 29, 2026, 7:53 PM");
    }
}
