//! Outlook Express 4's New Message window in Windows 98's look (`private/probes/outlook-express/
//! notes.md`, "The New Message window"; captures `win98-truecolor-oe-new-message*`): the frame and
//! menu bar (File Edit View Insert Format Tools Compose Help), the small toolbar (Send with its name,
//! Undo, Cut, Copy, Paste and the ones that wait, greyed), the header box (To, Cc, Bcc with their
//! address cards, Subject, the grey prompts, the "e"), the body (Notepad's edit box hosted here,
//! `notepad::NotepadWindow::embed`, in the look's letters) and the status bar.
//!
//! Plain text only: 98 composed HTML by default with a formatting bar under the header; that bar is
//! not shown here and the body starts where the read window's does (decisions.md). The window keeps
//! a person's words: it knows whether they changed since they were last kept (`modified`), and its
//! Windows side asks before they go.

use std::sync::Arc;

use crate::edit::{self, Done, Edit, Op};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{self, Button, Effect, Form, Key, Mods, Pointer, Press};
use crate::notepad::text::Widths;
use crate::notepad::window::{NotepadWindow, Part as BodyPart};
use crate::paint::{Mark, Menu, MenuEntry};
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme};
use crate::window::{self, TitleButton, TitleLook};

#[cfg(test)]
use super::store::When;
use super::store::{Draft, Envelope, MessageId};

/// 98's New Message window (530 x 430 at the cascade: `new-message`).
pub const COMPOSE_WINDOW: (i32, i32) = (530, 430);
/// The smallest window (PROVISIONAL).
pub const COMPOSE_MIN: (i32, i32) = (320, 260);
/// The rebar of the small toolbar: an etched frame 26 rows high under the menu bar.
pub const SMALL_REBAR_H: i32 = 26;
/// A small toolbar button: 27 wide (Send, with its name, 56), 22 high, the picture 6 in and 3 down;
/// a separator 8 wide with its etched line 4 in (measured in `new-message` and `read-message-window`).
const SMALL_W: i32 = 27;
const SEND_W: i32 = 56;
const SMALL_SEP: i32 = 8;
/// The header box: 100 rows, a black line around, the labels' column 55 wide in dark grey.
pub const HEADER_H: i32 = 100;
const LABEL_W: i32 = 55;
/// The status bar: its parts 18 high.
const STATUS_PART_H: i32 = 18;
const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF00_0000;
const GREY_BOX: u32 = 0xFFC0_C0C0;

/// A button of the small toolbar (New Message and read windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmallTool {
    Send,
    Undo,
    Cut,
    Copy,
    Paste,
    CheckNames,
    SelectRecipients,
    InsertFile,
    Signature,
    Sign,
    Encrypt,
    Save,
    Print,
    Delete,
    Reply,
    ReplyAll,
    Forward,
    Previous,
    Next,
    AddressBook,
}

impl SmallTool {
    /// Its picture in `mail::art::small_tool`.
    pub fn picture(self) -> usize {
        self as usize
    }
}

/// A slot of a small toolbar: a button or a separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Tool(SmallTool),
    Line,
}

/// The small toolbar's buttons in `rebar` and the x of each separator's etched line.
pub fn small_tools(rebar: Rect, slots: &[Slot]) -> (Vec<(SmallTool, Rect)>, Vec<i32>) {
    let (mut x, y) = (rebar.x + 1, rebar.y + 2);
    let mut tools = Vec::new();
    let mut lines = Vec::new();
    for s in slots {
        match *s {
            Slot::Line => {
                lines.push(x + 4);
                x += SMALL_SEP;
            }
            Slot::Tool(t) => {
                let w = if t == SmallTool::Send { SEND_W } else { SMALL_W };
                tools.push((t, Rect::new(x, y, w, 22)));
                x += w;
            }
        }
    }
    (tools, lines)
}

/// Paints a small toolbar: the rebar's etched frame, the separators, each button flat at rest, raised
/// by a pixel under the pointer, pushed in while held, its picture etched grey while it cannot work;
/// Send's name after its picture. `state(t)`: (usable, under the pointer, held).
pub fn paint_small_toolbar(
    fb: &mut Framebuffer,
    theme: &Theme,
    font: &Font,
    rebar: Rect,
    slots: &[Slot],
    state: &dyn Fn(SmallTool) -> (bool, bool, bool),
) {
    let c = &theme.colors;
    fb.fill(rebar, c.face);
    fb.frame(rebar, c.shadow, c.highlight);
    fb.frame(rebar.inset(1, 1, 1, 1), c.highlight, c.shadow);
    let (tools, lines) = small_tools(rebar, slots);
    for x in lines {
        fb.vline(x, rebar.y + 4, 18, c.shadow);
        fb.vline(x + 1, rebar.y + 4, 18, c.highlight);
    }
    for (t, b) in tools {
        let (usable, hot, held) = state(t);
        let pressed = usable && held;
        if pressed {
            fb.frame(b, c.shadow, c.highlight);
        } else if usable && hot {
            fb.frame(b, c.highlight, c.shadow);
        }
        let d = i32::from(pressed);
        super::art::small_tool(fb, t.picture(), b.x + 6 + d, b.y + 3 + d, !usable);
        if t == SmallTool::Send {
            let (x, y) = (b.x + 24 + d, b.y + 4 + d);
            if usable {
                font.draw(fb, x, y, "Send", c.text);
            } else {
                font.draw(fb, x + 1, y + 1, "Send", c.highlight);
                font.draw(fb, x, y, "Send", c.shadow);
            }
        }
    }
}

/// The New Message window's toolbar (`new-message`).
pub const COMPOSE_SLOTS: [Slot; 15] = [
    Slot::Tool(SmallTool::Send),
    Slot::Line,
    Slot::Tool(SmallTool::Undo),
    Slot::Tool(SmallTool::Cut),
    Slot::Tool(SmallTool::Copy),
    Slot::Tool(SmallTool::Paste),
    Slot::Line,
    Slot::Tool(SmallTool::CheckNames),
    Slot::Tool(SmallTool::SelectRecipients),
    Slot::Line,
    Slot::Tool(SmallTool::InsertFile),
    Slot::Tool(SmallTool::Signature),
    Slot::Line,
    Slot::Tool(SmallTool::Sign),
    Slot::Tool(SmallTool::Encrypt),
];

/// The header box's black line and the labels' column; the "e" at its right.
pub fn paint_header_box(fb: &mut Framebuffer, header: Rect) {
    fb.fill(header, WHITE);
    fb.frame(header, BLACK, BLACK);
    fb.fill(Rect::new(header.x + 1, header.y + 1, LABEL_W, header.h - 2), 0xFF80_8080);
    super::art::header_logo(fb, header.right() - 35, header.y + 3);
}

/// A label of the header box, bold white, its right end at the labels' column's (`row_y`: the row's
/// text top).
pub fn paint_label(fb: &mut Framebuffer, fonts: &Fonts, header: Rect, row_y: i32, label: &str) {
    let w = fonts.bold.measure(label);
    fonts.bold.draw(fb, header.x + 52 - w, row_y, label, WHITE);
}

/// The status bar's parts (from the right: 24 and 92 wide, 2 apart, 4 from the edge; the first takes
/// the rest: `new-message`) and the size grip's corner.
pub fn status_parts(size: (i32, i32), maximized: bool) -> Vec<Rect> {
    let f = window::sizable_border(maximized);
    let y = size.1 - f - STATUS_PART_H;
    let right = size.0 - f;
    let third = Rect::new(right - 28, y, 28, STATUS_PART_H);
    let second = Rect::new(third.x - 2 - 92, y, 92, STATUS_PART_H);
    let first = Rect::new(f, y, (second.x - 2 - f).max(0), STATUS_PART_H);
    vec![first, second, third]
}

pub fn paint_status(fb: &mut Framebuffer, theme: &Theme, font: &Font, size: (i32, i32), maximized: bool, text: &str) {
    let c = &theme.colors;
    let f = window::sizable_border(maximized);
    let parts = status_parts(size, maximized);
    fb.fill(Rect::new(f, parts[0].y - 3, size.0 - 2 * f, STATUS_PART_H + 3), c.face);
    for (k, r) in parts.iter().enumerate() {
        fb.frame(*r, c.shadow, c.highlight);
        if k == 0 && !text.is_empty() {
            let mut clip = Framebuffer::new((r.w - 4).max(0), (r.h - 2).max(0), c.face);
            font.draw(&mut clip, 1, 2, text, c.text);
            fb.blit(&clip, r.x + 2, r.y + 1);
        }
    }
    if !maximized {
        // Windows' size grip over the last part's corner (`new-message`).
        let (right, bottom) = (size.0 - f, size.1 - f);
        fb.fill(Rect::new(right - 13, bottom - 13, 13, 13), c.face);
        crate::notepad::window::grip(fb, theme, Rect::new(right - 17, bottom - 17, 16, 16));
    }
}

/// A field of the header, in Tab order (To, Cc, Bcc, Subject, then the body: 98's).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    To,
    Cc,
    Bcc,
    Subject,
    Body,
}

impl Field {
    const HEADER: [Field; 4] = [Field::To, Field::Cc, Field::Bcc, Field::Subject];
    const ORDER: [Field; 5] = [Field::To, Field::Cc, Field::Bcc, Field::Subject, Field::Body];

    fn label(self) -> &'static str {
        match self {
            Field::To => "To:",
            Field::Cc => "Cc:",
            Field::Bcc => "Bcc:",
            Field::Subject => "Subject:",
            Field::Body => "",
        }
    }

    /// 98's grey prompt in an empty field without the keyboard (MSIMNUI.DLL's strings 4263, 4264,
    /// 4767, 4265).
    fn prompt(self) -> &'static str {
        match self {
            Field::To => "< click here to enter recipients >",
            Field::Cc => "< click here to enter carbon copy recipients >",
            Field::Bcc => "< click here to enter blind carbon copy recipients >",
            Field::Subject => "< click here to enter the subject >",
            Field::Body => "",
        }
    }
}

/// The window's commands (MSIMNUI.DLL's menu 11 with the entries that work, and the ones that wait
/// greyed where the toolbar has them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Send,
    Save,
    Close,
    Undo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    StatusBar,
    Attachment,
    Signature,
    RichText,
    PlainText,
    CheckNames,
    SelectRecipients,
    AddressBook,
    NewMessage,
    About,
}

impl Command {
    pub fn label(self) -> &'static str {
        use Command::*;
        match self {
            Send => "S&end Message\tAlt+S",
            Save => "&Save",
            Close => "&Close\tAlt+F4",
            Undo => "&Undo\tCtrl+Z",
            Cut => "Cu&t\tCtrl+X",
            Copy => "&Copy\tCtrl+C",
            Paste => "&Paste\tCtrl+V",
            SelectAll => "Select &All\tCtrl+A",
            StatusBar => "&Status Bar",
            Attachment => "File &Attachment...",
            Signature => "&Signature",
            RichText => "&Rich Text (HTML)",
            PlainText => "&Plain Text",
            CheckNames => "Check &Names\tCtrl+K",
            SelectRecipients => "Select &Recipients...",
            AddressBook => "Address &Book...\tCtrl+Shift+B",
            NewMessage => "&New Message\tCtrl+N",
            About => "&About Microsoft Outlook Express",
        }
    }
}

pub const TITLES: [&str; 8] = ["&File", "&Edit", "&View", "&Insert", "F&ormat", "&Tools", "&Compose", "&Help"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Do(Command),
    Line,
}

use Row::{Do, Line};

const MENUS: [&[Row]; 8] = [
    &[Do(Command::Send), Do(Command::Save), Line, Do(Command::Close)],
    &[Do(Command::Undo), Line, Do(Command::Cut), Do(Command::Copy), Do(Command::Paste), Line, Do(Command::SelectAll)],
    &[Do(Command::StatusBar)],
    &[Do(Command::Attachment), Line, Do(Command::Signature)],
    &[Do(Command::RichText), Do(Command::PlainText)],
    &[Do(Command::CheckNames), Do(Command::SelectRecipients), Do(Command::AddressBook)],
    &[Do(Command::NewMessage)],
    &[Do(Command::About)],
];

pub fn rows(title: usize) -> &'static [Row] {
    MENUS.get(title).copied().unwrap_or(&[])
}

pub fn command(rows: &[Row], row: usize) -> Option<Command> {
    match rows.get(row) {
        Some(Do(c)) => Some(*c),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Menu(usize),
    TitleMenu,
    KeyMenu,
    /// A command for the Windows side (Send, Save, Close, About...).
    Ask(Command),
    Tool(SmallTool),
    Field(Field),
    Body(BodyPart),
}

#[derive(Clone, Debug, Default)]
struct Titles {
    rects: Vec<Rect>,
    hot: Option<usize>,
    chosen: Option<usize>,
    open: bool,
    keyboard: bool,
}

/// What the person wrote, as last kept (opened, or saved as a draft): the window asks before
/// changed words go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Kept(Draft);

pub struct ComposeWindow {
    pub era: Era,
    size: (i32, i32),
    maximized: bool,
    active: bool,
    icon: Icon,
    title: String,
    titles: Titles,
    pub status_bar: bool,
    to: Edit,
    cc: Edit,
    bcc: Edit,
    subject: Edit,
    pub body: NotepadWindow,
    pub focus: Field,
    letters: Option<Arc<Font>>,
    hot: Option<SmallTool>,
    pressed: Option<Part>,
    caret_on: bool,
    copy: Option<String>,
    kept: Kept,
    /// The draft in Drafts this window edits (opened from there, or saved), and its words as saved:
    /// a later save replaces it only while it is still those words.
    pub draft: Option<(MessageId, Draft)>,
    /// Send was pressed: the window waits for the store and takes no more input.
    pub sending: bool,
    note: String,
    /// The clipboard holds text (told by the Windows side): Paste is usable.
    pub clipboard_has_text: bool,
    eat_tab: bool,
}

impl ComposeWindow {
    pub fn new(era: Era, icon: Icon, start: Draft, draft: Option<MessageId>) -> ComposeWindow {
        let mut body = NotepadWindow::new(era, icon.clone());
        body.set_whole_text(&start.body, false);
        let mut w = ComposeWindow {
            era,
            size: COMPOSE_WINDOW,
            maximized: false,
            active: true,
            icon,
            title: String::new(),
            titles: Titles::default(),
            status_bar: true,
            to: Edit::new(&start.to),
            cc: Edit::new(&start.cc),
            bcc: Edit::new(&start.bcc),
            subject: Edit::new(&start.subject),
            body,
            // A reply has its To filled: the body takes the keyboard (OE's); else To.
            focus: if start.to.is_empty() { Field::To } else { Field::Body },
            letters: None,
            hot: None,
            pressed: None,
            caret_on: true,
            copy: None,
            kept: Kept(start.clone()),
            draft: draft.map(|id| (id, start)),
            sending: false,
            note: String::new(),
            clipboard_has_text: false,
            eat_tab: false,
        };
        // Words not opened from Drafts are kept only once saved: a reply or forward is a change already.
        if w.draft.is_none() {
            w.kept = Kept(Draft::default());
        }
        w.retitle();
        w.relayout();
        w
    }

    /// What is written now.
    pub fn current(&self) -> Draft {
        Draft {
            to: self.to.text.clone(),
            cc: self.cc.text.clone(),
            bcc: self.bcc.text.clone(),
            subject: self.subject.text.clone(),
            body: self.body.whole_text(),
        }
    }

    /// Whether the words changed since they were opened or last saved.
    pub fn modified(&self) -> bool {
        self.current() != self.kept.0
    }

    /// The words `typed` were saved in Drafts as `id`; the store keeps them as `stored` (trimmed,
    /// line breaks in the fields made spaces): the window compares its own words with `typed`, and
    /// the store's copy with `stored` (the review of 2026-12-02, finding 5: comparing the store's
    /// copy with the words as typed made every later Save a second draft).
    pub fn saved(&mut self, id: MessageId, typed: Draft, stored: Draft) {
        self.kept = Kept(typed);
        self.draft = Some((id, stored));
        self.body.mark_saved();
    }

    /// 98's title: "New Message", then the subject once typed.
    fn retitle(&mut self) {
        self.title = if self.subject.text.trim().is_empty() { "New Message".into() } else { self.subject.text.clone() };
    }

    pub fn set_size(&mut self, size: (i32, i32), maximized: bool) {
        self.size = (size.0.max(COMPOSE_MIN.0), size.1.max(COMPOSE_MIN.1));
        self.maximized = maximized;
        self.relayout();
    }

    pub fn set_era(&mut self, era: Era) {
        self.era = era;
    }

    pub fn set_note(&mut self, note: &str) {
        self.note = note.to_string();
    }

    fn border(&self) -> i32 {
        window::sizable_border(self.maximized)
    }

    pub fn rebar(&self) -> Rect {
        let f = self.border();
        Rect::new(f, f + window::CLIENT_Y_WITH_MENU - window::FRAME, self.size.0 - 2 * f, SMALL_REBAR_H)
    }

    pub fn header(&self) -> Rect {
        let r = self.rebar();
        Rect::new(r.x + 1, r.bottom() + 4, r.w - 2, HEADER_H)
    }

    /// The body's edit box: under the header (3 face rows between, as the read window's), down to
    /// the status bar (3 rows above it).
    pub fn body_box(&self) -> Rect {
        let h = self.header();
        let bottom = if self.status_bar {
            status_parts(self.size, self.maximized)[0].y - 3
        } else {
            self.size.1 - self.border()
        };
        Rect::new(h.x, h.bottom() + 3, h.w, (bottom - h.bottom() - 3).max(20))
    }

    /// A header field's box (shown with the keyboard): To, Cc and Bcc after their cards, Subject from
    /// the labels' column.
    pub fn field_box(&self, f: Field) -> Rect {
        let h = self.header();
        let k = Field::HEADER.iter().position(|&g| g == f).unwrap_or(0) as i32;
        let x = if f == Field::Subject { h.x + 57 } else { h.x + 75 };
        Rect::new(x, h.y + 16 + 20 * k, (h.right() - 67 - x).max(20), 18)
    }

    fn relayout(&mut self) {
        let unit = match &self.letters {
            Some(f) => Widths::Letters(f.clone()),
            None => Widths::Cells,
        };
        let b = self.body_box();
        self.body.embed(b, unit);
    }

    fn edit(&self, f: Field) -> Option<&Edit> {
        match f {
            Field::To => Some(&self.to),
            Field::Cc => Some(&self.cc),
            Field::Bcc => Some(&self.bcc),
            Field::Subject => Some(&self.subject),
            Field::Body => None,
        }
    }

    fn edit_mut(&mut self, f: Field) -> Option<&mut Edit> {
        match f {
            Field::To => Some(&mut self.to),
            Field::Cc => Some(&mut self.cc),
            Field::Bcc => Some(&mut self.bcc),
            Field::Subject => Some(&mut self.subject),
            Field::Body => None,
        }
    }

    fn set_field(&mut self, f: Field) {
        if self.focus != f {
            self.focus = f;
            if let Some(e) = self.edit_mut(f) {
                e.select_all();
            }
        }
        self.body.set_active(self.active && f == Field::Body);
    }

    // ---- Commands.

    pub fn enabled(&self, c: Command) -> bool {
        use Command::*;
        if self.sending {
            return matches!(c, About | StatusBar);
        }
        let sel = match self.edit(self.focus) {
            Some(e) => e.has_selection(),
            None => self.body.has_selection(),
        };
        match c {
            Send | Save | Close | SelectAll | StatusBar | NewMessage | About => true,
            // Grey while the clipboard holds no text (98's: `new-message`).
            Paste => self.clipboard_has_text,
            Undo => match self.edit(self.focus) {
                Some(e) => e.can_undo(),
                None => self.body.history.can_undo(),
            },
            Cut | Copy => sel,
            // Not built yet or not connected (greyed, never dead).
            Attachment | Signature | RichText | PlainText | CheckNames | SelectRecipients | AddressBook => false,
        }
    }

    pub fn checked(&self, c: Command) -> bool {
        match c {
            Command::StatusBar => self.status_bar,
            Command::PlainText => true,
            _ => false,
        }
    }

    fn tool_command(t: SmallTool) -> Option<Command> {
        match t {
            SmallTool::Send => Some(Command::Send),
            SmallTool::Undo => Some(Command::Undo),
            SmallTool::Cut => Some(Command::Cut),
            SmallTool::Copy => Some(Command::Copy),
            SmallTool::Paste => Some(Command::Paste),
            SmallTool::CheckNames => Some(Command::CheckNames),
            SmallTool::SelectRecipients => Some(Command::SelectRecipients),
            _ => None,
        }
    }

    fn tool_enabled(&self, t: SmallTool) -> bool {
        Self::tool_command(t).is_some_and(|c| self.enabled(c))
    }

    /// Carries out a command of the window itself; the rest go to the Windows side.
    pub fn command(&mut self, c: Command) -> Vec<Effect<Part>> {
        if !self.enabled(c) {
            return Vec::new();
        }
        let op = match c {
            Command::Undo => Op::Undo,
            Command::Cut => Op::Cut,
            Command::Copy => Op::Copy,
            Command::Paste => Op::Paste,
            Command::SelectAll => Op::SelectAll,
            Command::StatusBar => {
                self.status_bar = !self.status_bar;
                self.relayout();
                return Vec::new();
            }
            _ => return vec![Effect::Activate(Part::Ask(c))],
        };
        self.field_op(op)
    }

    /// An edit operation on the field with the keyboard.
    fn field_op(&mut self, op: Op) -> Vec<Effect<Part>> {
        if self.focus == Field::Body {
            let c = match op {
                Op::Undo => crate::notepad::menus::Command::Undo,
                Op::Cut => crate::notepad::menus::Command::Cut,
                Op::Copy => crate::notepad::menus::Command::Copy,
                Op::Paste => crate::notepad::menus::Command::Paste,
                Op::Clear => crate::notepad::menus::Command::Delete,
                _ => crate::notepad::menus::Command::SelectAll,
            };
            return map_effects(self.body.command(c));
        }
        let f = self.focus;
        let Some(e) = self.edit_mut(f) else { return Vec::new() };
        let done = e.apply(op, false);
        self.after_edit(done)
    }

    fn after_edit(&mut self, done: Done) -> Vec<Effect<Part>> {
        self.retitle();
        match done {
            Done::Copy(s) => {
                self.copy = Some(s);
                vec![Effect::Copy]
            }
            Done::Paste => vec![Effect::Paste],
            _ => Vec::new(),
        }
    }

    // ---- Menus (as the main window's).

    pub fn menu_rows(&self, title: usize) -> &'static [Row] {
        rows(title)
    }

    pub fn rows_menu(&self, rows: &[Row]) -> Menu {
        let entries = rows
            .iter()
            .map(|row| match *row {
                Line => MenuEntry::separator(),
                Do(c) => {
                    let mut e = MenuEntry::item(c.label(), None);
                    e.disabled = !self.enabled(c);
                    if self.checked(c) {
                        e.mark = Some(if c == Command::PlainText { Mark::Bullet } else { Mark::Check });
                    }
                    e
                }
            })
            .collect();
        let mut m = Menu::new(entries);
        m.show_keys = true;
        if self.titles.keyboard {
            m.hover = (0..m.entries.len()).find(|&i| m.entries[i].choosable());
        }
        m
    }

    pub fn title_rect(&self, i: usize) -> Option<Rect> {
        self.titles.rects.get(i).copied()
    }

    pub fn show_menu(&mut self, title: Option<usize>) {
        match title {
            Some(i) => {
                self.titles.chosen = Some(i);
                self.titles.open = true;
            }
            None => self.leave_menus(),
        }
    }

    pub fn back_to_bar(&mut self, i: usize) {
        self.titles.chosen = Some(i);
        self.titles.open = false;
        self.titles.keyboard = true;
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.titles.keyboard = keyboard;
    }

    fn leave_menus(&mut self) {
        self.titles.chosen = None;
        self.titles.open = false;
        self.titles.keyboard = false;
    }

    fn title_looks(&self) -> Vec<TitleLook> {
        (0..TITLES.len())
            .map(|i| match (self.titles.chosen, self.titles.hot) {
                (Some(c), _) if c == i => TitleLook::Chosen,
                (None, Some(h)) if h == i => TitleLook::Hot,
                _ => TitleLook::Plain,
            })
            .collect()
    }

    fn open_by_key(&mut self, i: usize) -> Vec<Effect<Part>> {
        self.reached_by_keyboard(true);
        vec![Effect::Activate(Part::Menu(i))]
    }

    // ---- Painting.

    fn paint_fields(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let h = self.header();
        paint_header_box(fb, h);
        for (k, &f) in Field::HEADER.iter().enumerate() {
            let b = self.field_box(f);
            let ty = b.y + 1;
            paint_label(fb, fonts, h, ty, f.label());
            if f != Field::Subject {
                super::art::card(fb, h.x + 58, h.y + 17 + 20 * k as i32);
            }
            let e = self.edit(f).expect("a header field");
            let focused = self.focus == f && !self.sending;
            if focused {
                fb.frame(b, GREY_BOX, GREY_BOX);
                edit::paint_line(fb, fonts.regular, e, b.x + 1, ty, b.w - 2, self.active, self.caret_on, c);
            } else if e.is_empty() {
                fonts.regular.draw(fb, b.x + 1, ty, f.prompt(), c.shadow);
            } else {
                edit::paint_line(fb, fonts.regular, e, b.x + 1, ty, b.w - 2, false, false, c);
            }
        }
    }

    fn field_at(&self, x: i32, y: i32) -> Option<Field> {
        let h = self.header();
        Field::HEADER.into_iter().find(|&f| {
            let b = self.field_box(f);
            Rect::new(h.x + LABEL_W + 1, b.y - 1, h.w - LABEL_W - 40, 20).contains(x, y)
        })
    }

    fn text_x(&self, f: Field) -> i32 {
        self.field_box(f).x + 1
    }

    fn index_at(&self, f: Field, x: i32) -> usize {
        let (Some(e), Some(font)) = (self.edit(f), self.letters.as_ref()) else { return 0 };
        e.index_at_in(font, x - self.text_x(f))
    }
}

/// The body's effects as the window's.
fn map_effects(v: Vec<Effect<BodyPart>>) -> Vec<Effect<Part>> {
    v.into_iter()
        .map(|e| match e {
            Effect::Activate(p) => Effect::Activate(Part::Body(p)),
            Effect::Capture => Effect::Capture,
            Effect::Release => Effect::Release,
            Effect::MoveWindow => Effect::MoveWindow,
            Effect::Close => Effect::Close,
            Effect::Paste => Effect::Paste,
            Effect::Copy => Effect::Copy,
            Effect::FieldMenu => Effect::FieldMenu,
            Effect::FieldMenuKey => Effect::FieldMenuKey,
        })
        .collect()
}

fn map_press(p: Press<BodyPart>) -> Press<Part> {
    match p {
        Press::Hold(b) => Press::Hold(Part::Body(b)),
        Press::Grab(b, v) => Press::Grab(Part::Body(b), v),
        Press::Act(b) => Press::Act(Part::Body(b)),
        Press::Done => Press::Done,
        Press::Nothing => Press::Done,
    }
}

fn button_for(part: Part) -> Option<TitleButton> {
    match part {
        Part::Minimize => Some(TitleButton::Minimize),
        Part::Maximize => Some(TitleButton::Maximize),
        Part::Close => Some(TitleButton::Close),
        _ => None,
    }
}

impl Form for ComposeWindow {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }

    fn size(&self) -> (i32, i32) {
        self.size
    }

    fn layout(&mut self, fonts: &Fonts) {
        let d = self.border() - window::FRAME;
        self.titles.rects = window::menu_bar_layout(fonts, &TITLES)
            .into_iter()
            .map(|r| Rect::new(r.x + d, r.y + d, r.w, r.h))
            .collect();
        if self.letters.as_deref() != Some(fonts.regular) {
            self.letters = Some(Arc::new(fonts.regular.clone()));
        }
        self.relayout();
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let pressed = self.pressed.and_then(button_for);
        window::paint_sizable_frame(
            fb,
            theme,
            fonts,
            self.era,
            &self.title,
            &self.icon,
            self.active,
            pressed,
            self.maximized,
        );
        window::paint_menu_bar(
            fb,
            theme,
            fonts,
            self.era,
            &TITLES,
            &self.titles.rects,
            &self.title_looks(),
            true,
            self.active,
        );
        let state = |t: SmallTool| (self.tool_enabled(t), self.hot == Some(t), self.pressed == Some(Part::Tool(t)));
        paint_small_toolbar(fb, theme, fonts.regular, self.rebar(), &COMPOSE_SLOTS, &state);
        self.paint_fields(fb, theme, fonts);
        self.body.paint_editor(fb, theme);
        if self.status_bar {
            paint_status(fb, theme, fonts.regular, self.size, self.maximized, &self.note);
        }
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
        self.body.set_active(active && self.focus == Field::Body);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if let Some(i) = self.titles.rects.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Menu(i));
        }
        for p in [Part::Minimize, Part::Maximize, Part::Close] {
            if self.rect(p).is_some_and(|r| r.contains(x, y)) {
                return Some(p);
            }
        }
        let f = self.border();
        if Rect::new(f + 2, f + 1, 16, 16).contains(x, y) {
            return Some(Part::Icon);
        }
        if self.rebar().contains(x, y) {
            return small_tools(self.rebar(), &COMPOSE_SLOTS)
                .0
                .into_iter()
                .find(|(_, r)| r.contains(x, y))
                .map(|(t, _)| Part::Tool(t));
        }
        if let Some(fd) = self.field_at(x, y) {
            return Some(Part::Field(fd));
        }
        if self.body_box().contains(x, y) {
            return Some(self.body.editor_hit(x, y).map_or(Part::Field(Field::Body), Part::Body));
        }
        None
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        if let Some(b) = button_for(part) {
            return Some(window::sizable_button_rect(self.size.0, self.maximized, b));
        }
        match part {
            Part::Menu(i) => self.title_rect(i),
            Part::Tool(t) => {
                small_tools(self.rebar(), &COMPOSE_SLOTS).0.into_iter().find(|(u, _)| *u == t).map(|(_, r)| r)
            }
            Part::Field(f) if f != Field::Body => Some(self.field_box(f)),
            Part::Field(_) => Some(self.body_box()),
            Part::Body(b) => self.body.rect(b),
            _ => None,
        }
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Tool(t) => self.tool_enabled(t),
            _ => !self.sending,
        }
    }
    fn focus(&self) -> Part {
        Part::Field(self.focus)
    }
    fn set_focus(&mut self, part: Part) {
        if let Part::Field(f) = part {
            self.set_field(f);
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        Field::ORDER.iter().map(|&f| Part::Field(f)).collect()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
        if let Some(Part::Body(b)) = part {
            self.body.set_pressed(Some(b));
        } else {
            self.body.set_pressed(None);
        }
    }
    fn show_keys(&mut self) {}
    fn enter(&self) -> Part {
        Part::Field(self.focus)
    }
    fn escape(&self) -> Part {
        Part::Field(self.focus)
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.sending {
            return Some(Vec::new());
        }
        if let Some(i) = self.titles.chosen.filter(|_| !self.titles.open) {
            let n = TITLES.len();
            match key {
                Key::Left => self.titles.chosen = Some((i + n - 1) % n),
                Key::Right => self.titles.chosen = Some((i + 1) % n),
                Key::Up | Key::Down | Key::Enter => return Some(self.open_by_key(i)),
                Key::Modifier => {}
                _ => self.leave_menus(),
            }
            return Some(Vec::new());
        }
        let letter = |c: u8| key == Key::Other(u16::from(c));
        if mods.ctrl && letter(b'N') {
            return Some(self.command(Command::NewMessage));
        }
        if mods.ctrl && letter(b'S') {
            return Some(self.command(Command::Save));
        }
        if mods.ctrl && mods.shift && letter(b'B') {
            return Some(Vec::new());
        }
        if mods.ctrl && letter(b'K') {
            return Some(Vec::new());
        }
        // Tab: the next field in 98's order (in the body Tab types a tab, as OE's body did; Shift+Tab
        // goes back to Subject: PROVISIONAL).
        if key == Key::Tab && !mods.ctrl {
            if self.focus == Field::Body && !mods.shift {
                return self.body.key(key, mods).map(map_effects);
            }
            let at = Field::ORDER.iter().position(|&f| f == self.focus).unwrap_or(0);
            let n = Field::ORDER.len();
            let next = Field::ORDER[if mods.shift { (at + n - 1) % n } else { (at + 1) % n }];
            self.set_field(next);
            // The tab character that follows the key is not typed where the keyboard went.
            self.eat_tab = true;
            return Some(Vec::new());
        }
        if key != Key::Modifier {
            self.eat_tab = false;
        }
        if self.focus == Field::Body {
            return self.body.key(key, mods).map(map_effects);
        }
        let Key::Other(vk) = key else {
            return match key {
                Key::Left | Key::Right | Key::Home | Key::End => {
                    let vk = match key {
                        Key::Left => 0x25,
                        Key::Right => 0x27,
                        Key::Home => 0x24,
                        _ => 0x23,
                    };
                    let f = self.focus;
                    let done = self.edit_mut(f).and_then(|e| e.key(vk, mods.shift, mods.ctrl));
                    done.map(|d| self.after_edit(d))
                }
                Key::Delete => {
                    let f = self.focus;
                    let done = self.edit_mut(f).and_then(|e| e.key(0x2E, mods.shift, mods.ctrl));
                    done.map(|d| self.after_edit(d))
                }
                // Enter in a header field goes on to the next (PROVISIONAL), Down too; Up back.
                Key::Enter | Key::Down => {
                    let at = Field::ORDER.iter().position(|&f| f == self.focus).unwrap_or(0);
                    self.set_field(Field::ORDER[(at + 1).min(4)]);
                    Some(Vec::new())
                }
                Key::Up => {
                    let at = Field::ORDER.iter().position(|&f| f == self.focus).unwrap_or(0);
                    self.set_field(Field::ORDER[at.saturating_sub(1)]);
                    Some(Vec::new())
                }
                _ => None,
            };
        };
        let f = self.focus;
        let done = self.edit_mut(f).and_then(|e| e.key(vk, mods.shift, mods.ctrl))?;
        Some(self.after_edit(done))
    }

    fn alt_key_with_mods(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        // Alt+S: Send Message (98's accelerator).
        if key == Key::Other(u16::from(b'S')) {
            return Some(self.command(Command::Send));
        }
        None
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.sending {
            return Vec::new();
        }
        if self.titles.chosen.is_some() && !self.titles.open && ch.is_ascii_alphabetic() {
            return self.access(ch);
        }
        if std::mem::take(&mut self.eat_tab) && ch == '\t' {
            return Vec::new();
        }
        if self.focus == Field::Body {
            return map_effects(self.body.typed(ch));
        }
        let f = self.focus;
        if let Some(e) = self.edit_mut(f)
            && e.type_char(ch)
        {
            self.retitle();
        }
        Vec::new()
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let lower = ch.to_ascii_lowercase();
        match TITLES.iter().position(|t| t.to_ascii_lowercase().contains(&format!("&{lower}"))) {
            Some(i) => self.open_by_key(i),
            None if ch == ' ' => vec![Effect::Activate(Part::KeyMenu)],
            None => Vec::new(),
        }
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn menu_key(&mut self) -> Vec<Effect<Part>> {
        if self.titles.chosen.is_some() {
            self.leave_menus();
        } else {
            self.back_to_bar(0);
        }
        Vec::new()
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        let before = self.hot;
        self.hot = if self.rebar().contains(x, y) {
            small_tools(self.rebar(), &COMPOSE_SLOTS)
                .0
                .into_iter()
                .find(|(t, r)| r.contains(x, y) && self.tool_enabled(*t))
                .map(|(t, _)| t)
        } else {
            None
        };
        before != self.hot
    }

    fn pointer_left(&mut self) -> bool {
        self.hot.take().is_some()
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        if self.field_at(x, y).is_some() || self.body.editor_rects().area.contains(x, y) {
            Pointer::Text
        } else {
            Pointer::Arrow
        }
    }

    fn mouse_mods(&mut self, mods: Mods) {
        self.body.mouse_mods(mods);
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        self.leave_menus();
        if self.sending {
            return Press::Done;
        }
        match part {
            Some(p @ (Part::Minimize | Part::Maximize | Part::Close)) => Press::Hold(p),
            Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
            Some(p @ Part::Tool(t)) if self.tool_enabled(t) => Press::Hold(p),
            Some(Part::Field(Field::Body)) => {
                self.set_field(Field::Body);
                Press::Done
            }
            Some(Part::Field(f)) => {
                self.focus = f;
                self.body.set_active(false);
                let at = self.index_at(f, x);
                if let Some(e) = self.edit_mut(f) {
                    e.press(at, false);
                }
                Press::Grab(Part::Field(f), 0)
            }
            Some(Part::Body(b)) => {
                self.set_field(Field::Body);
                map_press(self.body.press(Some(b), x, y))
            }
            None => Press::Nothing,
            Some(_) => Press::Done,
        }
    }

    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            Part::Minimize | Part::Maximize | Part::Close => vec![Effect::Activate(part)],
            Part::Tool(t) => Self::tool_command(t).map_or_else(Vec::new, |c| self.command(c)),
            Part::Body(b) => map_effects(self.body.release(b)),
            _ => Vec::new(),
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        match self.hit(x, y) {
            Some(Part::Field(f)) if f != Field::Body => {
                let at = self.index_at(f, x);
                if let Some(e) = self.edit_mut(f) {
                    e.double_click(at);
                }
                Some(Vec::new())
            }
            Some(Part::Body(_)) => self.body.double_click(x, y).map(map_effects),
            Some(Part::Icon) => Some(vec![Effect::Close]),
            None if kit::TITLE_ROWS.contains(&y) => Some(vec![Effect::Activate(Part::Maximize)]),
            _ => None,
        }
    }

    fn drag(&mut self, part: Part, grab_y: i32, value: i32, x: i32, y: i32) -> bool {
        match part {
            Part::Field(f) if f != Field::Body => {
                let at = self.index_at(f, x);
                if let Some(e) = self.edit_mut(f) {
                    let before = e.caret;
                    e.drag(at);
                    return before != e.caret;
                }
                false
            }
            Part::Body(b) => self.body.drag(b, grab_y, value, x, y),
            _ => false,
        }
    }

    fn dropped(&mut self, part: Part, x: i32, y: i32) -> Vec<Effect<Part>> {
        match part {
            Part::Body(b) => map_effects(self.body.dropped(b, x, y)),
            _ => Vec::new(),
        }
    }

    fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
        if button != Button::Right || down || self.sending {
            return Vec::new();
        }
        if let Some(f) = self.field_at(x, y) {
            self.set_field(f);
            return vec![Effect::FieldMenu];
        }
        if self.body.editor_rects().area.contains(x, y) {
            self.set_field(Field::Body);
            return map_effects(self.body.button(button, down, x, y));
        }
        Vec::new()
    }

    fn wheel(&mut self, notches: i32) {
        self.body.wheel(notches);
    }

    fn paste(&mut self, text: &str) {
        if self.focus == Field::Body {
            self.body.paste(text);
            return;
        }
        let f = self.focus;
        if let Some(e) = self.edit_mut(f) {
            // One line: a pasted line break ends the field's text there (Windows' one-line edit box).
            let line = text.split(['\r', '\n']).next().unwrap_or("");
            e.paste(line);
        }
        self.retitle();
    }

    fn take_copy(&mut self) -> Option<String> {
        if self.focus == Field::Body { self.body.take_copy() } else { self.copy.take() }
    }

    fn field_menu(&self, clipboard_has_text: bool) -> Option<Menu> {
        match self.edit(self.focus) {
            Some(e) => Some(e.menu(clipboard_has_text)),
            None => self.body.field_menu(clipboard_has_text),
        }
    }

    fn field_menu_chosen(&mut self, index: usize) -> Vec<Effect<Part>> {
        if self.focus == Field::Body {
            return map_effects(self.body.field_menu_chosen(index));
        }
        match edit::menu_op(index) {
            Some(op) => self.field_op(op),
            None => Vec::new(),
        }
    }

    fn has_caret(&self) -> bool {
        self.active && !self.sending
    }

    fn blink(&mut self, on: bool) {
        self.caret_on = on;
        self.body.blink(on);
    }
}

// ---- Replies and forwards.

/// What a reply or a forward starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answering {
    Reply,
    ReplyAll,
    Forward,
}

/// "Re: " or "Fw: " before the subject, once (MSIMNUI.DLL's strings 4434 and 4435): a subject that
/// already starts with it (in any case) keeps it.
pub fn prefixed(prefix: &str, subject: &str) -> String {
    let p = prefix.trim_end();
    if subject.len() >= p.len() && subject.is_char_boundary(p.len()) && subject[..p.len()].eq_ignore_ascii_case(p) {
        subject.to_string()
    } else {
        format!("{prefix}{subject}")
    }
}

/// The new message of a Reply to Author, Reply to All or Forward: the fields filled and the original
/// below two empty lines under OE 4's "-----Original Message-----" (MSIMNUI.DLL's string 5136) with
/// its From, To, Cc, Date and Subject; a reply's text quoted with "> " (the Options' default
/// indent character; PROVISIONAL: OE 4's plain-text reply was not measured), a forward's as it was.
/// Reply to All answers the author and copies everyone it went to (there is no account here, so
/// nobody is left out as "me": PROVISIONAL).
pub fn answer_draft(how: Answering, e: &Envelope, body: &str) -> Draft {
    let mut text = String::from("\n\n-----Original Message-----\n");
    text += &format!("From: {}\nTo: {}\n", e.from, e.to);
    if !e.cc.is_empty() {
        text += &format!("Cc: {}\n", e.cc);
    }
    text += &format!("Date: {}\nSubject: {}\n\n", e.date.long(), e.subject);
    let body = body.strip_suffix('\n').unwrap_or(body);
    for line in body.split('\n') {
        if how == Answering::Forward {
            text += line;
        } else {
            text += "> ";
            text += line;
        }
        text.push('\n');
    }
    match how {
        Answering::Reply => {
            Draft { to: e.from.clone(), subject: prefixed("Re: ", &e.subject), body: text, ..Draft::default() }
        }
        Answering::ReplyAll => {
            let cc: Vec<&str> = [e.to.as_str(), e.cc.as_str()].into_iter().filter(|s| !s.trim().is_empty()).collect();
            Draft {
                to: e.from.clone(),
                cc: cc.join("; "),
                subject: prefixed("Re: ", &e.subject),
                body: text,
                ..Draft::default()
            }
        }
        Answering::Forward => Draft { subject: prefixed("Fw: ", &e.subject), body: text, ..Draft::default() },
    }
}

/// 98's question when a changed message is closed (MSIMNUI.DLL's string 4274).
pub const SAVE_QUESTION: &str = "Do you want to save changes to this message?";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::store::Flags;

    fn icon() -> Icon {
        Icon { width: 16, height: 16, pixels: vec![0; 256] }
    }

    fn window() -> ComposeWindow {
        let mut w = ComposeWindow::new(Era::Win98, icon(), Draft::default(), None);
        let font = crate::text::stored("MS Sans Serif", 11, false).expect("letters");
        let bold = crate::text::stored("MS Sans Serif", 11, true).expect("letters");
        w.layout(&Fonts { regular: &font, bold: &bold });
        w
    }

    fn type_text(w: &mut ComposeWindow, s: &str) {
        for ch in s.chars() {
            w.typed(ch);
        }
    }

    #[test]
    fn a_new_message_is_titled_then_named_by_its_subject() {
        let mut w = window();
        assert_eq!(w.title(), "New Message");
        assert_eq!(w.focus, Field::To);
        assert!(!w.modified(), "nothing written yet");
        type_text(&mut w, "Ann Smith");
        for _ in 0..3 {
            w.key(Key::Tab, Mods::default());
        }
        assert_eq!(w.focus, Field::Subject, "To, Cc, Bcc, Subject: 98's order");
        type_text(&mut w, "Hello there");
        assert_eq!(w.title(), "Hello there");
        w.key(Key::Tab, Mods::default());
        assert_eq!(w.focus, Field::Body);
        type_text(&mut w, "Line one\rLine two");
        let d = w.current();
        assert_eq!(
            (d.to.as_str(), d.subject.as_str(), d.body.as_str()),
            ("Ann Smith", "Hello there", "Line one\nLine two")
        );
        assert!(w.modified());
        // The store keeps a field trimmed (finding 5): the window's words count as kept, and the
        // store's copy is remembered as the store has it, for the next Save to replace it.
        let mut stored = d.clone();
        stored.to = format!(" {} ", stored.to).trim().to_string();
        w.saved(MessageId("Drafts/1.mail".into()), d.clone(), stored.clone());
        assert!(!w.modified(), "kept in Drafts");
        assert_eq!(w.draft, Some((MessageId("Drafts/1.mail".into()), stored)));
        type_text(&mut w, "!");
        assert!(w.modified());
    }

    #[test]
    fn the_toolbar_waits_greyed_and_edits_work() {
        let mut w = window();
        assert!(w.tool_enabled(SmallTool::Send));
        assert!(!w.tool_enabled(SmallTool::Undo), "nothing to undo");
        assert!(!w.tool_enabled(SmallTool::CheckNames) && !w.tool_enabled(SmallTool::Encrypt), "not built yet: grey");
        type_text(&mut w, "abc");
        assert!(w.tool_enabled(SmallTool::Undo));
        assert_eq!(w.command(Command::SelectAll), Vec::new());
        assert_eq!(w.command(Command::Copy), vec![Effect::Copy]);
        assert_eq!(w.take_copy().as_deref(), Some("abc"));
        assert_eq!(w.command(Command::Send), vec![Effect::Activate(Part::Ask(Command::Send))]);
        assert_eq!(
            w.alt_key_with_mods(Key::Other(u16::from(b'S')), Mods::default()),
            Some(vec![Effect::Activate(Part::Ask(Command::Send))])
        );
    }

    #[test]
    fn the_body_wraps_at_the_window_width_in_the_looks_letters() {
        let mut w = window();
        w.set_field(Field::Body);
        type_text(&mut w, &"word ".repeat(200));
        let rows = w.body.editor_rects();
        assert_eq!(rows.cell.0, 1, "pixels: proportional letters");
        assert!(w.body.whole_text().len() == 1000);
        let before = rows.area.w;
        w.set_size((700, 430), false);
        assert!(w.body.editor_rects().area.w > before, "the body follows the window's width");
    }

    #[test]
    fn replies_and_forwards_fill_the_fields_and_quote() {
        let e = Envelope {
            id: MessageId("Inbox/1.mail".into()),
            from: "Bea".into(),
            to: "You".into(),
            cc: "Cy".into(),
            subject: "Lunch".into(),
            date: When { year: 2026, month: 12, day: 1, hour: 20, minute: 53 },
            flags: Flags::default(),
        };
        let r = answer_draft(Answering::Reply, &e, "Noon?\nOr one.\n");
        assert_eq!((r.to.as_str(), r.cc.as_str(), r.subject.as_str()), ("Bea", "", "Re: Lunch"));
        assert!(r.body.starts_with("\n\n-----Original Message-----\nFrom: Bea\nTo: You\nCc: Cy\nDate: Tuesday, December 01, 2026 8:53 PM\nSubject: Lunch\n\n> Noon?\n> Or one.\n"));
        let all = answer_draft(Answering::ReplyAll, &e, "x");
        assert_eq!(all.cc, "You; Cy");
        let f = answer_draft(Answering::Forward, &Envelope { subject: "Re: Lunch".into(), ..e.clone() }, "x");
        assert_eq!((f.to.as_str(), f.subject.as_str()), ("", "Fw: Re: Lunch"));
        assert!(f.body.ends_with("\n\nx\n"), "a forward is not quoted");
        assert_eq!(prefixed("Re: ", "RE: Lunch"), "RE: Lunch", "once");
        let w = ComposeWindow::new(Era::Win98, icon(), r, None);
        assert_eq!(w.focus, Field::Body, "a reply starts in the body");
        assert!(w.modified(), "a reply not yet kept is a change");
    }
}
