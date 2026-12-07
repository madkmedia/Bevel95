//! The Properties window of a file, a folder or several items in the 95, 98 and 2000 looks: each
//! look's General page (and the Version page of a file with version information), drawn from the
//! dialog templates of that Windows' own SHELL32.DLL (1041 a file, 1042 several items, 1043
//! Version, 1044 a folder; `private/reference/refs/vm/properties-*/shell32-templates.txt`) and
//! measured on the Reference PCs' captures (docs/theme-spec.md, "File and folder Properties").
//!
//! What it shows is read by the platform (`Facts`, `Several`) and given here; what OK and Apply do
//! is decided by `plan`; the words are `words`. Left out, not drawn: 2000's Security, Sharing, Web
//! Sharing and Summary pages, the Details and Preview pages of sound and picture files, 98's
//! "Enable thumbnail view" line of a folder. Drawn as the original but not built yet (they say
//! so): 2000's Change... and Advanced....

pub mod plan;
pub mod words;

use crate::dialog::{self, TitleButtons};
use crate::display::form::du;
use crate::edit::Edit;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::text::{Font, Fonts};
use crate::theme::{Colors, Era, Theme};
pub use plan::{Bit, Boxes, Step, Tri};
pub use words::Stamp;

/// The page's dialog units start here in every look (`properties-NOTES-all.md`).
const ORIGIN: (i32, i32) = (13, 51);
const TAB_X: i32 = 11;
const TAB_Y: i32 = 31;
const TAB_H: i32 = 18;
const TAB_PAD: i32 = 6;
const CHECK_TEXT_X: i32 = 18;

/// A file's version information (the Version page, template 1043).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Version {
    pub file_version: String,
    pub description: String,
    pub copyright: String,
    /// "Other version information": each item's name and value, in the order shown.
    pub items: Vec<(String, String)>,
}

/// What the platform read of one file or folder.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Its path: what everything here acts on, checked again before anything is done.
    pub id: String,
    /// The name as the window that asked shows it (the title and the name box).
    pub shown: String,
    pub folder: bool,
    pub type_name: String,
    /// The folder it is in (its whole path).
    pub parent: String,
    pub size: u64,
    pub on_disk: u64,
    /// The short (MS-DOS) name, in capitals as 95 and 98 showed it.
    pub short_name: String,
    pub created: Option<Stamp>,
    pub modified: Option<Stamp>,
    pub accessed: Option<Stamp>,
    /// Windows' attribute word (FILE_ATTRIBUTE_*).
    pub attrs: u32,
    /// The program that opens it (2000's "Opens with:"), with its small picture.
    pub opens_with: Option<(String, Option<Icon>)>,
    /// A program's description (2000 shows "Description:" for a program instead of "Opens with:").
    pub description: Option<String>,
    pub version: Option<Version>,
    /// Its 32x32 picture as the look shows it.
    pub icon: Option<Icon>,
    /// It is on a FAT drive: 2000 shows the Archive box on the page (NTFS: under Advanced...).
    pub fat: bool,
}

/// Several items at once (template 1042).
#[derive(Clone, Debug, Default)]
pub struct Several {
    /// Each item's path and attribute word, in the order given.
    pub items: Vec<(String, u32)>,
    /// The first one's name as shown (the title).
    pub first: String,
    /// The type they all share, if they do.
    pub shared_type: Option<String>,
    /// The folder they are all in, if they are.
    pub shared_folder: Option<String>,
    pub fat: bool,
    /// A picture for several items (shell32's 133 of the look).
    pub icon: Option<Icon>,
}

/// What a window is about.
#[derive(Clone, Debug)]
pub enum Subject {
    One(Box<Facts>),
    Several(Box<Several>),
}

/// What a count of a folder's contents (or of several items with folders) has found so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    pub on_disk: u64,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleHelp,
    TitleClose,
    Tab(usize),
    /// 2000's name box.
    Name,
    Check(Bit),
    Change,
    Advanced,
    /// The Version page's three boxes, its list and its value box.
    VersionField(usize),
    VersionList,
    VersionRow(usize),
    VersionValue,
    Ok,
    Cancel,
    Apply,
}

impl Part {
    fn is_button(self) -> bool {
        matches!(self, Part::Change | Part::Advanced | Part::Ok | Part::Cancel | Part::Apply)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Version,
}

/// The values a line of the General page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Type,
    Location,
    Size,
    OnDisk,
    ShortName,
    Created,
    Modified,
    Accessed,
    Contains,
    OpensWith,
    Description,
}

/// One line: its label at (x, y) and its value at (vx, y), `vw` wide (dialog units); `edit`: the
/// value is a read-only edit box (else a static).
struct Line {
    label: &'static str,
    x: i32,
    y: i32,
    field: Field,
    vx: i32,
    vw: i32,
}

/// The General page of one kind in one look, from its template (dialog units).
struct General {
    /// The page template's height (the sheet's size follows it).
    height: i32,
    /// The name box: (x, y, w); 2000's is editable with a border.
    name: Option<(i32, i32, i32)>,
    /// Several items: the count line at the name's place.
    count_at: Option<(i32, i32)>,
    separators: Vec<i32>,
    lines: Vec<Line>,
    attributes_y: i32,
    checks: Vec<(Bit, i32, i32, i32, &'static str)>,
    buttons: Vec<(Part, i32, i32, &'static str)>,
    /// 2000's small picture of the program that opens the file.
    opens_icon: Option<(i32, i32)>,
}

fn line(label: &'static str, x: i32, y: i32, field: Field, vx: i32, vw: i32) -> Line {
    Line { label, x, y, field, vx, vw }
}

/// The page of `subject` in `era` (templates 1041, 1042, 1044 of each look's SHELL32).
fn general(era: Era, subject: &Subject) -> General {
    use Field::*;
    let (folder, several, fat, program, opens) = match subject {
        Subject::One(f) => (f.folder, false, f.fat, f.description.is_some(), f.opens_with.is_some()),
        Subject::Several(s) => (false, true, s.fat, false, false),
    };
    if era != Era::Win2000 {
        let h98 = |n95: i32, n98: i32| if era == Era::Win95 { n95 } else { n98 };
        if several {
            return General {
                height: 200,
                name: None,
                count_at: Some((48, 11)),
                separators: vec![32, 84],
                lines: vec![line("Type:", 7, 40, Type, 48, 172), line("Location:", 7, 53, Location, 48, 172), line("Size:", 7, 66, Size, 48, 172)],
                attributes_y: 92,
                checks: vec![
                    (Bit::ReadOnly, 48, 92, 52, "&Read-only"),
                    (Bit::Hidden, 109, 92, 58, "Hi&dden"),
                    (Bit::Archive, 48, 105, 58, "Ar&chive"),
                    (Bit::System, 109, 105, 58, "&System"),
                ],
                buttons: Vec::new(),
                opens_icon: None,
            };
        }
        if folder {
            return General {
                // 98's folder template is taller for its thumbnail line (left out, its room kept).
                height: h98(200, 210),
                name: Some((48, 11, 172)),
                count_at: None,
                separators: vec![32, 97, 136],
                lines: vec![
                    line("Type:", 7, 40, Type, 48, 172),
                    line("Location:", 7, 53, Location, 48, 172),
                    line("Size:", 7, 66, Size, 48, 172),
                    line("Contains:", 7, 79, Contains, 48, 172),
                    line("MS-DOS name:", 7, 105, ShortName, 68, 152),
                    line("Created:", 7, 118, Created, 68, 152),
                ],
                attributes_y: 144,
                checks: vec![
                    (Bit::ReadOnly, 68, 144, 58, "&Read-only"),
                    (Bit::Hidden, 129, 144, 58, "Hi&dden"),
                    (Bit::Archive, 68, 157, 58, "Ar&chive"),
                    (Bit::System, 129, 157, 58, "System"),
                ],
                buttons: Vec::new(),
                opens_icon: None,
            };
        }
        return General {
            height: h98(200, 204),
            name: Some((48, 11, 172)),
            count_at: None,
            separators: vec![32, 84, 149],
            lines: vec![
                line("Type:", 7, 40, Type, 48, 172),
                line("Location:", 7, 53, Location, 48, 172),
                line("Size:", 7, 66, Size, 48, 172),
                line("MS-DOS name:", 7, 92, ShortName, 68, 152),
                line("Created:", 7, 105, Created, 68, 152),
                line("Modified:", 7, 118, Modified, 68, 152),
                line("Accessed:", 8, 131, Accessed, 68, 152),
            ],
            attributes_y: 157,
            checks: vec![
                (Bit::ReadOnly, 68, 157, 58, "&Read-only"),
                (Bit::Hidden, 129, 157, 58, "Hi&dden"),
                (Bit::Archive, 68, 169, 58, "Ar&chive"),
                (Bit::System, 129, 169, 58, "System"),
            ],
            buttons: Vec::new(),
            opens_icon: None,
        };
    }
    // Windows 2000: Archive on the page only on a FAT drive; on NTFS Advanced... in its place.
    let archive_or_advanced = |checks: &mut Vec<(Bit, i32, i32, i32, &'static str)>, buttons: &mut Vec<(Part, i32, i32, &'static str)>, at: (i32, i32), adv: (i32, i32)| {
        if fat {
            checks.push((Bit::Archive, at.0, at.1, 50, "Arch&ive"));
        } else {
            buttons.push((Part::Advanced, adv.0, adv.1, "A&dvanced..."));
        }
    };
    if several {
        let mut checks = vec![(Bit::ReadOnly, 56, 112, 50, "&Read-only"), (Bit::Hidden, 56, 126, 50, "&Hidden")];
        let mut buttons = Vec::new();
        archive_or_advanced(&mut checks, &mut buttons, (56, 140), (170, 110));
        return General {
            height: 200,
            name: None,
            count_at: Some((56, 11)),
            separators: vec![32, 104],
            lines: vec![
                line("Type:", 7, 40, Type, 56, 164),
                line("Location:", 7, 56, Location, 56, 164),
                line("Size:", 7, 72, Size, 56, 164),
                line("Size on disk:", 7, 88, OnDisk, 56, 164),
            ],
            attributes_y: 112,
            checks,
            buttons,
            opens_icon: None,
        };
    }
    if folder {
        let mut checks = vec![(Bit::ReadOnly, 56, 152, 50, "&Read-only"), (Bit::Hidden, 56, 166, 50, "&Hidden")];
        let mut buttons = Vec::new();
        archive_or_advanced(&mut checks, &mut buttons, (56, 180), (169, 150));
        return General {
            height: 215,
            name: Some((56, 11, 164)),
            count_at: None,
            separators: vec![32, 120, 144],
            lines: vec![
                line("Type:", 7, 40, Type, 56, 164),
                line("Location:", 7, 56, Location, 56, 164),
                line("Size:", 7, 72, Size, 56, 164),
                line("Size on disk:", 7, 88, OnDisk, 56, 164),
                line("Contains:", 7, 104, Contains, 56, 164),
                line("Created:", 7, 128, Created, 56, 164),
            ],
            attributes_y: 152,
            checks,
            buttons,
            opens_icon: None,
        };
    }
    let mut lines = vec![line("Type of file:", 7, 40, Type, 56, 164)];
    let mut buttons = Vec::new();
    let mut opens_icon = None;
    if program {
        lines.push(line("Description:", 7, 56, Description, 56, 164));
    } else if opens {
        lines.push(line("Opens with:", 7, 56, OpensWith, 74, 91));
        opens_icon = Some((56, 56));
        buttons.push((Part::Change, 170, 54, "&Change..."));
    }
    lines.extend([
        line("Location:", 7, 80, Location, 56, 164),
        line("Size:", 7, 96, Size, 56, 164),
        line("Size on disk:", 7, 112, OnDisk, 56, 164),
        line("Created:", 7, 136, Created, 56, 164),
        line("Modified:", 7, 152, Modified, 56, 164),
        line("Accessed:", 7, 168, Accessed, 56, 164),
    ]);
    let mut checks = vec![(Bit::ReadOnly, 56, 192, 50, "&Read-only"), (Bit::Hidden, 109, 192, 50, "&Hidden")];
    archive_or_advanced(&mut checks, &mut buttons, (162, 192), (170, 190));
    General { height: 215, name: Some((56, 11, 164)), count_at: None, separators: vec![32, 72, 128, 184], lines, attributes_y: 192, checks, buttons, opens_icon }
}

/// What the person asked for that the platform carries out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// OK (then close) or Apply: the steps of `plan::plan`; `kept`: a folder's Read-only change
    /// is left out (`plan::folder_read_only_kept`: the window says so).
    Apply { steps: Vec<Step>, close: bool, kept: bool },
    Close,
    /// A control drawn as the original but not built yet (its name for the message).
    NotBuilt(&'static str),
}

/// The window.
pub struct FileProps {
    pub era: Era,
    pub subject: Subject,
    /// The count of a folder's contents (or several items' with folders) so far.
    pub counted: Option<Counted>,
    pub page: usize,
    pub boxes: Boxes,
    /// The boxes as last applied (or as opened): Apply's plan is made against them.
    pub applied: Boxes,
    /// Which boxes opened mixed (they go through mixed again when clicked).
    opened_mixed: [bool; 4],
    /// 2000's name box.
    pub name: Edit,
    /// Something was changed since the window opened: Apply stays usable (as on the PCs).
    pub changed: bool,
    /// The window is waiting for an OK or Apply being carried out: nothing more is asked.
    pub busy: bool,
    pub focus: Part,
    pub pressed: Option<Part>,
    pub keys: bool,
    pub active: bool,
    caret_on: bool,
    /// The Version page's chosen item.
    pub version_row: usize,
    copy: Option<String>,
    font: Option<Font>,
    parts: Vec<(Part, Rect)>,
    /// "<name> Properties" (the title bar, the task button).
    title: String,
}

impl FileProps {
    /// The window as it opens: the General page, the focus on Read-only (all three looks).
    /// `by_keyboard`: opened with a key (2000 shows its focus and access keys only then).
    pub fn new(era: Era, subject: Subject, by_keyboard: bool) -> FileProps {
        let attrs: Vec<u32> = match &subject {
            Subject::One(f) => vec![f.attrs],
            Subject::Several(s) => s.items.iter().map(|i| i.1).collect(),
        };
        let boxes = Boxes::of(&attrs);
        let opened_mixed = Bit::ALL.map(|b| boxes.get(b) == Tri::Mixed);
        let name = match &subject {
            Subject::One(f) => Edit::new(&f.shown),
            Subject::Several(_) => Edit::new(""),
        };
        let mut w = FileProps {
            era,
            subject,
            counted: None,
            page: 0,
            boxes,
            applied: boxes,
            opened_mixed,
            name,
            changed: false,
            busy: false,
            focus: Part::Check(Bit::ReadOnly),
            pressed: None,
            keys: by_keyboard || era.always_shows_keys(),
            active: true,
            caret_on: true,
            version_row: 0,
            copy: None,
            font: None,
            parts: Vec::new(),
            title: String::new(),
        };
        w.title = w.title_text();
        w.lay_out();
        w
    }

    pub fn pages(&self) -> Vec<Page> {
        let mut pages = vec![Page::General];
        if matches!(&self.subject, Subject::One(f) if f.version.is_some()) {
            pages.push(Page::Version);
        }
        pages
    }

    pub fn current(&self) -> Page {
        self.pages().get(self.page).copied().unwrap_or(Page::General)
    }

    /// The title: "<name> Properties"; several "<first>, ... Properties".
    pub fn title_text(&self) -> String {
        match &self.subject {
            Subject::One(f) => words::title(&f.shown, false),
            Subject::Several(s) => words::title(&s.first, true),
        }
    }

    /// The tallest page of the sheet (its window's size follows it) and whether the window is 2000's
    /// wider one (a file's or several files' sheet carried docprop's Summary page there).
    fn page_rect(&self) -> Rect {
        let h = self.pages().iter().map(|p| if *p == Page::Version { 200 } else { general(self.era, &self.subject).height }).max().unwrap_or(200);
        // 2000's sheets were all 443 high (its Summary and Security pages are 215 units).
        let h = if self.era == Era::Win2000 { h.max(215) } else { h };
        let p = du(ORIGIN, 0, 0, 227, h);
        let wide = self.era == Era::Win2000 && !matches!(&self.subject, Subject::One(f) if f.folder);
        Rect::new(ORIGIN.0 - 4, ORIGIN.1 - 2, p.w + 8 + if wide { 3 } else { 0 }, p.h + 6)
    }

    fn the_size(&self) -> (i32, i32) {
        let p = self.page_rect();
        (p.right() + 9, p.bottom() + 39)
    }

    fn buttons(&self) -> [(Part, Rect, &'static str); 3] {
        let p = self.page_rect();
        let y = p.bottom() + 6;
        let apply = p.right() - 75;
        [(Part::Ok, Rect::new(apply - 162, y, 75, 23), "OK"), (Part::Cancel, Rect::new(apply - 81, y, 75, 23), "Cancel"), (Part::Apply, Rect::new(apply, y, 75, 23), "&Apply")]
    }

    fn tabs(&self, font: &Font) -> Vec<Rect> {
        let mut x = TAB_X;
        self.pages()
            .iter()
            .map(|p| {
                let w = font.measure(page_title(*p)) + 2 * TAB_PAD;
                let r = Rect::new(x, TAB_Y, w, TAB_H);
                x += w;
                r
            })
            .collect()
    }

    fn lay_out(&mut self) {
        let mut parts = Vec::new();
        let (w, _) = self.the_size();
        let (help, close) = dialog::title_button_rects(w);
        parts.extend([(Part::TitleHelp, help), (Part::TitleClose, close)]);
        if let Some(font) = &self.font {
            let page = self.page;
            for (i, t) in self.tabs(font).into_iter().enumerate() {
                parts.push((Part::Tab(i), if i == page { Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 2) } else { t }));
            }
        }
        match self.current() {
            Page::General => {
                let g = general(self.era, &self.subject);
                if let Some((x, y, w)) = g.name
                    && self.era == Era::Win2000
                {
                    parts.push((Part::Name, du(ORIGIN, x, y, w, 14)));
                }
                for &(bit, x, y, w, _) in &g.checks {
                    parts.push((Part::Check(bit), du(ORIGIN, x, y, w, 10)));
                }
                for &(part, x, y, _) in &g.buttons {
                    parts.push((part, du(ORIGIN, x, y, 50, 14)));
                }
            }
            Page::Version => {
                for (i, y) in [10, 29, 48].into_iter().enumerate() {
                    parts.push((Part::VersionField(i), du(ORIGIN, 54, y, 150, 12)));
                }
                let list = self.version_list();
                let n = self.version().map_or(0, |v| v.items.len());
                for i in 0..n {
                    let r = Rect::new(list.x + 2, list.y + 2 + i as i32 * 13, list.w - 4, 13);
                    if r.bottom() <= list.bottom() - 2 {
                        parts.push((Part::VersionRow(i), r));
                    }
                }
                parts.push((Part::VersionList, list));
                parts.push((Part::VersionValue, du(ORIGIN, 105, 94, 106, 89)));
            }
        }
        parts.extend(self.buttons().into_iter().map(|(p, r, _)| (p, r)));
        self.parts = parts;
    }

    fn version(&self) -> Option<&Version> {
        match &self.subject {
            Subject::One(f) => f.version.as_ref(),
            Subject::Several(_) => None,
        }
    }

    /// The list box: the template's whole height (LBS_NOINTEGRALHEIGHT in its style).
    fn version_list(&self) -> Rect {
        du(ORIGIN, 16, 94, 84, 89)
    }

    fn part_rect(&self, part: Part) -> Option<Rect> {
        self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r)
    }

    /// Goes to page `page`, the focus on its tab (as a click on it does).
    pub fn show_page(&mut self, page: usize) {
        let n = self.pages().len();
        self.page = page % n;
        self.focus = Part::Tab(self.page);
        self.pressed = None;
        self.lay_out();
    }

    fn opened_mixed(&self, bit: Bit) -> bool {
        self.opened_mixed[Bit::ALL.iter().position(|&b| b == bit).unwrap_or(0)]
    }

    /// A box clicked (or its key): it moves on, and Apply becomes usable.
    fn toggle(&mut self, bit: Bit) {
        if !self.box_enabled(bit) {
            return;
        }
        let next = plan::next(self.boxes.get(bit), self.opened_mixed(bit));
        self.boxes.set(bit, next);
        self.changed = true;
    }

    /// System is always grayed (95, 98: it could not be changed here).
    fn box_enabled(&self, bit: Bit) -> bool {
        bit != Bit::System && !self.busy
    }

    /// The items OK and Apply act on, each with its attribute word as last read.
    pub fn items(&self) -> Vec<(String, u32)> {
        match &self.subject {
            Subject::One(f) => vec![(f.id.clone(), if f.folder { f.attrs | plan::FOLDER } else { f.attrs })],
            Subject::Several(s) => s.items.clone(),
        }
    }

    /// 2000's name box changed: the one item's new name.
    pub fn renamed_to(&self) -> Option<(String, String)> {
        match &self.subject {
            Subject::One(f) if self.era == Era::Win2000 && self.name.text != f.shown => Some((f.id.clone(), self.name.text.clone())),
            _ => None,
        }
    }

    /// What OK (`close`) or Apply would do now.
    pub fn asked_apply(&self, close: bool) -> Asked {
        let items = self.items();
        Asked::Apply {
            steps: plan::plan(&items, self.applied, self.boxes, self.renamed_to()),
            close,
            kept: plan::folder_read_only_kept(&items, self.applied, self.boxes),
        }
    }

    /// The platform carried out what was asked and read the items again: the window shows what is
    /// now true (`attrs` per item; a rename's new id and name). Apply stays usable.
    pub fn applied_now(&mut self, attrs: &[(String, u32)], renamed: Option<(String, String)>) {
        match &mut self.subject {
            Subject::One(f) => {
                if let Some(&(_, a)) = attrs.iter().find(|(i, _)| *i == f.id) {
                    f.attrs = a;
                }
                if let Some((id, shown)) = renamed {
                    f.id = id;
                    f.shown = shown.clone();
                    self.name = Edit::new(&shown);
                }
            }
            Subject::Several(s) => {
                for item in &mut s.items {
                    if let Some(&(_, a)) = attrs.iter().find(|(i, _)| *i == item.0) {
                        item.1 = a;
                    }
                }
            }
        }
        let now: Vec<u32> = self.items().iter().map(|i| i.1).collect();
        let read = Boxes::of(&now);
        // A box left mixed stays mixed; every other shows what is now true.
        for bit in Bit::ALL {
            if self.boxes.get(bit) != Tri::Mixed || read.get(bit) != Tri::Mixed {
                self.boxes.set(bit, read.get(bit));
            }
        }
        self.applied = read;
        self.busy = false;
        self.title = self.title_text();
    }

    fn value(&self, field: Field, font: &Font, width: i32) -> String {
        let era = self.era;
        let counted = self.counted;
        match &self.subject {
            Subject::One(f) => match field {
                Field::Type => f.type_name.clone(),
                Field::Location => words::location(era, &f.parent, font, width),
                Field::Size | Field::OnDisk | Field::Contains if f.folder => match counted {
                    // While nothing is counted yet, the lines are empty (98's `folder-windows-counting-1`).
                    Some(c) if c.done || c.files + c.folders > 0 => match field {
                        Field::Size => words::size_line(era, c.bytes, c.on_disk),
                        Field::OnDisk => words::on_disk_line(c.on_disk),
                        _ => words::contains(c.files, c.folders),
                    },
                    _ => String::new(),
                },
                Field::Size => words::size_line(era, f.size, f.on_disk),
                Field::OnDisk => words::on_disk_line(f.on_disk),
                Field::Contains => String::new(),
                Field::ShortName => f.short_name.clone(),
                Field::Created => f.created.as_ref().map_or_else(|| "(unknown)".into(), |s| words::date_line(era, s, false)),
                Field::Modified => f.modified.as_ref().map_or_else(|| "(unknown)".into(), |s| words::date_line(era, s, false)),
                Field::Accessed => f.accessed.as_ref().map_or_else(|| "(unknown)".into(), |s| words::date_line(era, s, true)),
                Field::OpensWith => f.opens_with.as_ref().map(|o| o.0.clone()).unwrap_or_default(),
                Field::Description => f.description.clone().unwrap_or_default(),
            },
            Subject::Several(s) => match field {
                Field::Type => words::several_type(s.shared_type.as_deref()),
                Field::Location => words::several_location(era, s.shared_folder.as_deref()),
                Field::Size => counted.map(|c| words::size_line(era, c.bytes, c.on_disk)).unwrap_or_default(),
                Field::OnDisk => counted.map(|c| words::on_disk_line(c.on_disk)).unwrap_or_default(),
                _ => String::new(),
            },
        }
    }

    fn count_line(&self) -> String {
        match (&self.subject, self.counted) {
            (Subject::Several(_), Some(c)) => words::contains(c.files, c.folders),
            _ => String::new(),
        }
    }

    fn icon(&self) -> Option<&Icon> {
        match &self.subject {
            Subject::One(f) => f.icon.as_ref(),
            Subject::Several(s) => s.icon.as_ref(),
        }
    }

    /// The framed (default) button: the focused push button, else OK.
    fn default_button(&self) -> Part {
        if self.focus.is_button() && self.enabled(self.focus) { self.focus } else { Part::Ok }
    }

    fn focus_shown(&self) -> bool {
        self.keys && self.active
    }

    fn paint_general(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        let g = general(self.era, &self.subject);
        if let Some(icon) = self.icon() {
            crate::colors16::draw_picture(fb, theme, icon, ORIGIN.0 + 11, ORIGIN.1 + 11);
        }
        if let Some((x, y, w)) = g.name {
            let r = du(ORIGIN, x, y, w, 14);
            if self.era == Era::Win2000 {
                let inner = dialog::well(fb, r, c);
                let focused = self.focus == Part::Name && self.active;
                // The text a row below the box's inner edge (the capture: ink of "R" from y 74).
                let text_y = inner.y + 1;
                crate::edit::paint_line(fb, font, &self.name, inner.x + 1, text_y, inner.w - 2, focused, self.caret_on, c);
            } else {
                let shown = match &self.subject {
                    Subject::One(f) => f.shown.clone(),
                    Subject::Several(_) => String::new(),
                };
                draw_clipped(fb, font, r.x, r.y, &shown, c.text, r);
            }
        }
        if let Some((x, y)) = g.count_at {
            let r = du(ORIGIN, x, y, 172, 10);
            font.draw(fb, r.x, r.y, &self.count_line(), c.text);
        }
        for &y in &g.separators {
            // Etched: the shadow row one shorter, the light row under it whole and closing its
            // right end (the captures).
            // 318 pixels: x 24..341 (the static's 320 less Windows' 2-pixel etched frame's end).
            let r = du(ORIGIN, 7, y, 213, 1);
            let r = Rect::new(r.x, r.y, r.w - 2, 2);
            fb.hline(r.x, r.y, r.w - 1, c.shadow);
            fb.set(r.right() - 1, r.y, c.highlight);
            fb.hline(r.x, r.y + 1, r.w, c.highlight);
        }
        for l in &g.lines {
            let lr = du(ORIGIN, l.x, l.y, 40, 9);
            font.draw(fb, lr.x, lr.y, l.label, c.text);
            let mut vr = du(ORIGIN, l.vx, l.y, l.vw, 10);
            if l.field == Field::OpensWith {
                // The program's name stands after its picture (ink from 120, the notes), not at the
                // template's 74 units.
                vr = Rect::new(du(ORIGIN, 56, 0, 0, 0).x + 22, vr.y, vr.right() - (du(ORIGIN, 56, 0, 0, 0).x + 22), vr.h);
            }
            let text = self.value(l.field, font, vr.w - 2);
            draw_clipped(fb, font, vr.x, vr.y, &text, c.text, Rect::new(vr.x, vr.y, vr.w, font.height + 2));
        }
        if let (Some((x, y)), Subject::One(f)) = (g.opens_icon, &self.subject)
            && let Some((_, Some(icon))) = &f.opens_with
        {
            let r = du(ORIGIN, x, y, 11, 10);
            crate::colors16::draw_picture(fb, theme, icon, r.x, r.y);
        }
        let ar = du(ORIGIN, 7, g.attributes_y, 32, 9);
        font.draw(fb, ar.x, ar.y, "Attributes:", c.text);
        for &(bit, x, y, w, label) in &g.checks {
            let r = du(ORIGIN, x, y, w, 10);
            let (bx, by) = (r.x, r.y + (r.h - 13) / 2);
            let enabled = self.box_enabled(bit);
            let state = self.boxes.get(bit);
            tri_box(fb, c, bx, by, state, self.pressed == Some(Part::Check(bit)), enabled);
            let tx = bx + CHECK_TEXT_X + dialog::label_dx(c);
            if enabled {
                font.draw_label(fb, (tx, by), label, i32::MAX, c.text, self.keys);
            } else {
                font.draw_label(fb, (tx + 1, by + 1), label, i32::MAX, c.etch, self.keys);
                font.draw_label(fb, (tx, by), label, i32::MAX, c.shadow, self.keys);
            }
            if self.focus == Part::Check(bit) && self.focus_shown() {
                let w = font.measure_label(label);
                dialog::focus_dots(fb, Rect::new(tx - 1, by - 1, w + 2, font.height + 3), (bx, by - 1), c.text);
            }
        }
    }

    fn paint_version(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        let Some(v) = self.version() else { return };
        for (i, (label, y, text)) in
            [("File version:", 10, &v.file_version), ("Description:", 29, &v.description), ("Copyright:", 48, &v.copyright)].into_iter().enumerate()
        {
            let lr = du(ORIGIN, 7, y, 44, 8);
            font.draw(fb, lr.x, lr.y, label, c.text);
            let r = du(ORIGIN, 54, y, 150, 12);
            let focused = self.focus == Part::VersionField(i) && self.active;
            let (x, ty) = (r.x + 1, r.y + (r.h - font.height) / 2);
            if focused {
                // Tabbed into: its text selected, as Windows' edit box does.
                let w = font.measure(text);
                fb.fill(Rect::new(x, ty, w.min(r.w - 1), font.height), c.menu_highlight);
                draw_clipped(fb, font, x, ty, text, c.menu_highlight_text, r);
            } else {
                draw_clipped(fb, font, x, ty, text, c.text, r);
            }
        }
        // The frame's top line runs through the middle of its title's line.
        let g = du(ORIGIN, 7, 70, 212, 122);
        crate::properties::group_box(fb, c, font, Rect::new(g.x, g.y + 6, g.w, g.h - 6), "Other version information", false);
        let l1 = du(ORIGIN, 16, 84, 51, 8);
        font.draw(fb, l1.x, l1.y, "Item name:", c.text);
        let l2 = du(ORIGIN, 106, 84, 92, 8);
        font.draw(fb, l2.x, l2.y, "Value:", c.text);
        let list = self.version_list();
        let inner = dialog::well(fb, list, c);
        fb.fill(inner, rgb_white());
        for (i, (name, _)) in v.items.iter().enumerate() {
            let r = Rect::new(inner.x, inner.y + i as i32 * 13, inner.w, 13);
            if r.bottom() > inner.bottom() {
                break;
            }
            let sel = i == self.version_row;
            if sel {
                fb.fill(r, c.menu_highlight);
            }
            draw_clipped(fb, font, r.x + 2, r.y, name, if sel { c.menu_highlight_text } else { c.text }, r);
            if sel && self.focus == Part::VersionList && self.focus_shown() {
                dialog::focus_dots(fb, r, (r.x, r.y), c.menu_highlight_text);
            }
        }
        let value = du(ORIGIN, 105, 94, 106, 89);
        let vin = dialog::well(fb, value, c);
        let text = v.items.get(self.version_row).map(|i| i.1.as_str()).unwrap_or("");
        let text_w = vin.w - 16 - 4;
        for (k, row) in dialog::wrap(font, text, text_w).iter().enumerate() {
            let y = vin.y + 1 + k as i32 * font.height;
            if y + font.height > vin.bottom() {
                break;
            }
            font.draw(fb, vin.x + 2, y, row, c.text);
        }
        disabled_bar(fb, c, Rect::new(vin.right() - 16, vin.y, 16, vin.h), (0, 0));
    }

    fn paint_window(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let font = page_font(self.era, fonts);
        let held = |part: Part| self.pressed == Some(part);
        let buttons = TitleButtons {
            help: self.part_rect(Part::TitleHelp).map(|r| (r, held(Part::TitleHelp))),
            close: self.part_rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))),
        };
        dialog::window_frame(fb, theme, fonts, self.era, &self.title, &buttons);
        let tabs = self.tabs(font);
        let page_r = self.page_rect();
        let pages = self.pages();
        for (i, &t) in tabs.iter().enumerate() {
            if i != self.page {
                crate::properties::tab(fb, c, t);
                font.draw(fb, t.x + TAB_PAD, t.y + 3, page_title(pages[i]), c.text);
            }
        }
        crate::properties::page_frame(fb, c, page_r);
        if let Some(&t) = tabs.get(self.page) {
            let drawn = Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 3);
            crate::properties::front_tab(fb, c, drawn);
            if !c.luna {
                let from = drawn.x.max(page_r.x + 2);
                fb.fill(Rect::new(from, page_r.y + 1, drawn.right() - from, 1), c.face);
            }
            font.draw(fb, t.x + TAB_PAD, drawn.y + 3, page_title(pages[self.page]), c.text);
            if self.focus == Part::Tab(self.page) && self.focus_shown() {
                dialog::focus_dots(fb, t.inset(1, 1, 1, 1), (0, 0), c.text);
            }
        }
        match self.current() {
            Page::General => self.paint_general(fb, theme, font),
            Page::Version => self.paint_version(fb, theme, font),
        }
        let g = general(self.era, &self.subject);
        let framed = self.default_button();
        let page_buttons: Vec<(Part, Rect, &'static str)> = if self.current() == Page::General {
            g.buttons.iter().map(|&(p, x, y, l)| (p, du(ORIGIN, x, y, 50, 14), l)).collect()
        } else {
            Vec::new()
        };
        for (part, r, label) in page_buttons.into_iter().chain(self.buttons()) {
            let focused = self.focus == part && self.focus_shown();
            dialog::push_button(fb, theme, font, r, label, framed == part, held(part), focused, self.enabled(part), self.keys);
        }
    }

    /// The access key `ch` of the page shown: the part it reaches.
    fn access_part(&self, ch: char) -> Option<Part> {
        let ch = ch.to_ascii_lowercase();
        if self.current() != Page::General {
            return None;
        }
        let g = general(self.era, &self.subject);
        let key_of = |label: &str| crate::text::split_access_key(label).1.and_then(|k| crate::text::split_access_key(label).0.chars().nth(k)).map(|c| c.to_ascii_lowercase());
        g.checks
            .iter()
            .find(|&&(_, _, _, _, l)| key_of(l) == Some(ch))
            .map(|&(b, ..)| Part::Check(b))
            .or_else(|| g.buttons.iter().find(|&&(_, _, _, l)| key_of(l) == Some(ch)).map(|&(p, ..)| p))
            .or_else(|| (ch == 'a' && self.enabled(Part::Apply)).then_some(Part::Apply))
    }

    /// What activating `part` asks of the platform (the host calls it from `Hosted::activate`).
    pub fn asked(&self, part: Part) -> Option<Asked> {
        match part {
            Part::Ok => Some(self.asked_apply(true)),
            Part::Apply => Some(self.asked_apply(false)),
            Part::Cancel | Part::TitleClose => Some(Asked::Close),
            Part::Change => Some(Asked::NotBuilt("Change...")),
            Part::Advanced => Some(Asked::NotBuilt("Advanced...")),
            _ => None,
        }
    }
}

/// The picture of several items (SHELL32's 133). The sheet shows the same picture in all three
/// looks: 98's and 2000's captures (`win98-`, `win2000-multi-3-files-general`) are pixel for pixel
/// 95's 32x32 picture, which is used for all three (98's sheet of file pictures does not carry it,
/// and 2000's sheet's "shell32-133" is another of its images, 192 pixels off the capture).
pub fn several_picture(_era: Era, depth: crate::colors16::Depth) -> Option<Icon> {
    crate::file_kinds::named(Era::Win95, depth, "shell32-133", false)
}

/// The pages' letters: MS Sans Serif 8 in all three looks. 2000's templates name "MS Shell Dlg",
/// and its sheets drew them in MS Sans Serif, not Tahoma (measured: `win2000-file-text-general`
/// differs in 479 pixels drawn so, 3,545 in Tahoma), as its Folder Options; its title bar is the
/// look's own (Tahoma bold).
fn page_font<'a>(era: Era, fonts: &Fonts<'a>) -> &'a Font {
    if era == Era::Win2000 { crate::text::ms_sans_serif() } else { fonts.regular }
}

/// A page's tab title.
fn page_title(page: Page) -> &'static str {
    match page {
        Page::General => "General",
        Page::Version => "Version",
    }
}

fn rgb_white() -> u32 {
    0xFFFF_FFFF
}

/// Draws `text` at (x, y), clipped to `clip` (a read-only box shows what fits and cuts the rest at
/// its edge, as 2000's Location box).
fn draw_clipped(fb: &mut Framebuffer, font: &Font, x: i32, y: i32, text: &str, color: u32, clip: Rect) {
    if clip.w <= 0 || clip.h <= 0 {
        return;
    }
    let mut part = Framebuffer::new(clip.w, clip.h, 0);
    part.blit_part(fb, clip, 0, 0);
    font.draw(&mut part, x - clip.x, y - clip.y, text, color);
    fb.blit(&part, clip.x, clip.y);
}

/// A check box in three states: the mixed one drawn as Windows' indeterminate box, its inside
/// dotted and its check mark gray (PROVISIONAL: no capture showed one).
fn tri_box(fb: &mut Framebuffer, c: &Colors, x: i32, y: i32, state: Tri, pressed: bool, enabled: bool) {
    crate::properties::check_box(fb, c, x, y, state == Tri::On, pressed, enabled);
    if state == Tri::Mixed {
        for yy in 0..9 {
            for xx in 0..9 {
                fb.set(x + 2 + xx, y + 2 + yy, if (xx + yy) % 2 == 0 { c.highlight } else { c.face });
            }
        }
        dialog::art(fb, crate::paint::CHECK_ART, x + 3, y + 3, |b| (b == b'#').then_some(c.shadow));
    }
}

/// The scroll bar of a box that always has one while there is nothing to scroll: both arrows
/// grayed, no thumb.
fn disabled_bar(fb: &mut Framebuffer, c: &Colors, bar: Rect, origin: (i32, i32)) {
    for y in bar.y + 16..bar.bottom() - 16 {
        for x in bar.x..bar.right() {
            fb.set(x, y, if (x - origin.0 + y - origin.1).rem_euclid(2) == 1 { c.highlight } else { c.face });
        }
    }
    for (r, up) in [(Rect::new(bar.x, bar.y, 16, 16), true), (Rect::new(bar.x, bar.bottom() - 16, 16, 16), false)] {
        fb.fill(r, c.face);
        fb.frame(r, c.light, c.dark_shadow);
        fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
        for (dx, color) in [(1, c.highlight), (0, c.shadow)] {
            for row in 0..4 {
                let (w, y) = if up { (1 + 2 * row, r.y + 6 + row) } else { (7 - 2 * row, r.y + 6 + row) };
                fb.hline(r.x + 7 - (w - 1) / 2 + dx, y + dx, w, color);
            }
        }
    }
}

impl Form for FileProps {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }
    fn size(&self) -> (i32, i32) {
        self.the_size()
    }
    fn layout(&mut self, fonts: &Fonts) {
        self.font = Some(page_font(self.era, fonts).clone());
        self.lay_out();
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        self.paint_window(fb, theme, fonts);
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.parts.iter().find(|(_, r)| r.contains(x, y)).map(|&(p, _)| p)
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        self.part_rect(part)
    }
    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Apply => self.changed && !self.busy,
            Part::Ok => !self.busy,
            Part::Check(b) => self.box_enabled(b),
            _ => true,
        }
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        if !matches!(part, Part::TitleHelp | Part::TitleClose) {
            if part == Part::Name && self.focus != Part::Name {
                self.name.select_all();
            }
            self.focus = part;
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        let mut stops = Vec::new();
        match self.current() {
            Page::General => {
                let g = general(self.era, &self.subject);
                stops.extend(g.checks.iter().map(|&(b, ..)| Part::Check(b)).filter(|&p| self.enabled(p)));
                // Advanced... comes after the boxes, Change... after the name box (2000's order).
                stops.extend(g.buttons.iter().filter(|b| b.0 == Part::Advanced).map(|b| b.0));
                stops.extend([Part::Ok, Part::Cancel]);
                if self.enabled(Part::Apply) {
                    stops.push(Part::Apply);
                }
                stops.push(Part::Tab(self.page));
                if g.name.is_some() && self.era == Era::Win2000 {
                    stops.push(Part::Name);
                }
                stops.extend(g.buttons.iter().filter(|b| b.0 == Part::Change).map(|b| b.0));
            }
            Page::Version => {
                stops.extend([Part::VersionField(0), Part::VersionField(1), Part::VersionField(2), Part::VersionList, Part::VersionValue, Part::Ok, Part::Cancel]);
                if self.enabled(Part::Apply) {
                    stops.push(Part::Apply);
                }
                stops.push(Part::Tab(self.page));
            }
        }
        stops
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn show_keys(&mut self) {
        self.keys = true;
    }
    fn enter(&self) -> Part {
        self.default_button()
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }
    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if key == Key::Tab && mods.ctrl {
            let n = self.pages().len();
            let to = if mods.shift { (self.page + n - 1) % n } else { (self.page + 1) % n };
            let on_tab = matches!(self.focus, Part::Tab(_));
            self.show_page(to);
            if !on_tab {
                self.focus = match self.current() {
                    Page::General => Part::Check(Bit::ReadOnly),
                    Page::Version => Part::VersionField(0),
                };
            }
            return Some(Vec::new());
        }
        if self.focus == Part::Name {
            if let Some(done) = kit::field_key::<Part>(&mut self.name, key, mods, &mut self.copy) {
                // A changed name does not make Apply usable (`win2000-name-box-changed-apply-enabled`):
                // OK or Apply renames all the same.
                return Some(done.effects);
            }
            return None;
        }
        match (self.focus, key) {
            (Part::Tab(_), Key::Left | Key::Right) => {
                let n = self.pages().len();
                self.show_page(if key == Key::Right { self.page + 1 } else { self.page + n - 1 });
                Some(Vec::new())
            }
            (Part::VersionList, Key::Up | Key::Down | Key::Home | Key::End) => {
                let n = self.version().map_or(0, |v| v.items.len());
                if n > 0 {
                    self.version_row = match key {
                        Key::Up => self.version_row.saturating_sub(1),
                        Key::Down => (self.version_row + 1).min(n - 1),
                        Key::Home => 0,
                        _ => n - 1,
                    };
                }
                Some(Vec::new())
            }
            _ => None,
        }
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Name {
            if !ch.is_control() {
                self.name.type_char(ch);
            }
            return Vec::new();
        }
        if ch.is_alphanumeric() { self.access(ch) } else { Vec::new() }
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        self.keys = true;
        match self.access_part(ch) {
            Some(Part::Check(b)) => {
                self.focus = Part::Check(b);
                self.toggle(b);
                Vec::new()
            }
            Some(p) if self.enabled(p) => {
                self.focus = p;
                vec![Effect::Activate(p)]
            }
            _ => Vec::new(),
        }
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::Check(b) => {
                self.toggle(b);
                Vec::new()
            }
            p if p.is_button() && self.enabled(p) => vec![Effect::Activate(p)],
            _ => Vec::new(),
        }
    }
    fn press(&mut self, part: Option<Part>, x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Tab(i)) => {
                self.show_page(i);
                Press::Done
            }
            Some(Part::Name) => {
                if let (Some(font), Some(r)) = (&self.font, self.part_rect(Part::Name)) {
                    let scroll = self.name.scroll.get();
                    let at = self.name.index_at(&|_, c| font.glyph(c).advance, x - (r.x + 3) + scroll);
                    self.name.press(at, false);
                }
                self.focus = Part::Name;
                Press::Done
            }
            Some(p @ Part::Check(b)) if self.box_enabled(b) => {
                self.focus = p;
                Press::Hold(p)
            }
            Some(Part::VersionRow(i)) => {
                self.version_row = i;
                self.focus = Part::VersionList;
                Press::Done
            }
            Some(p @ (Part::VersionField(_) | Part::VersionList | Part::VersionValue)) => {
                self.focus = p;
                Press::Done
            }
            Some(p) if p.is_button() && self.enabled(p) => {
                self.focus = p;
                Press::Hold(p)
            }
            Some(p @ (Part::TitleHelp | Part::TitleClose)) => Press::Hold(p),
            Some(_) => Press::Done,
            None => Press::Nothing,
        }
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            Part::Check(b) => {
                self.toggle(b);
                Vec::new()
            }
            p if p.is_button() || matches!(p, Part::TitleClose) => vec![Effect::Activate(p)],
            _ => Vec::new(),
        }
    }
    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        if self.hit(x, y) == Some(Part::Name) {
            if let (Some(font), Some(r)) = (&self.font, self.part_rect(Part::Name)) {
                let scroll = self.name.scroll.get();
                let at = self.name.index_at(&|_, c| font.glyph(c).advance, x - (r.x + 3) + scroll);
                self.name.double_click(at);
            }
            return Some(Vec::new());
        }
        None
    }
    fn paste(&mut self, text: &str) {
        if self.focus == Part::Name {
            self.name.paste(text);
        }
    }
    fn take_copy(&mut self) -> Option<String> {
        self.copy.take()
    }
    fn pointer(&self, x: i32, y: i32) -> kit::Pointer {
        if self.hit(x, y) == Some(Part::Name) { kit::Pointer::Text } else { kit::Pointer::Arrow }
    }
    fn has_caret(&self) -> bool {
        self.focus == Part::Name
    }
    fn blink(&mut self, on: bool) {
        self.caret_on = on;
    }
    fn caret_rect(&self) -> Option<Rect> {
        if self.focus != Part::Name {
            return None;
        }
        let (font, r) = (self.font.as_ref()?, self.part_rect(Part::Name)?);
        let before: String = self.name.text.chars().take(self.name.caret).collect();
        let x = r.x + 3 + font.measure(&before) - self.name.scroll.get();
        Some(Rect::new(x, r.y + 3, 1, font.height))
    }
}

#[cfg(test)]
mod tests;
