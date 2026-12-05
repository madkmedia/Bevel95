//! 95's and 98's "Add/Remove Programs Properties": the property sheet of APPWIZ.CPL with its three
//! pages, drawn from the Reference PCs' dialog templates (APPWIZ.CPL's 101, SETUPX.DLL's 379 and 378,
//! dumped in `private/probes/appwiz`) and measured on their captures
//! (`vm/win9x-truecolor-appwiz-*.png`; docs/theme-spec.md, "Add/Remove Programs").
//!
//! - **Install/Uninstall**: the Install picture and sentence, "Install...", the etched line, the
//!   Uninstall picture and sentence, the sorted list of installed programs (a list box of 13-pixel
//!   rows, its height whole rows as Windows' list boxes were), "Add/Remove..." usable once a program
//!   is selected. The applet asked nothing before it started an uninstaller (the uninstallers asked
//!   their own questions), so neither does this.
//! - **Windows Setup**: Windows' optional components are not 95's or 98's on today's Windows, and a
//!   list of plausible ones would be invented. So the page is drawn as the original with its list
//!   empty (its scroll bar disabled, as Windows' empty list showed it), Have Disk... grayed, and the
//!   description box saying where today's components are chosen: Details... opens Windows' "Turn
//!   Windows features on or off" (PROVISIONAL: the line's words and Details... doing it).
//! - **Startup Disk**: as the original, "Create Disk..." grayed.
//! - OK and Cancel close; Apply stays grayed (nothing here is applied).

use crate::dialog::{self, TitleButtons};
use crate::display::form::{Bar, List, du, paint_box};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme};

pub const TITLE: &str = "Add/Remove Programs Properties";
/// The page's dialog units start here (13, 51), as in every 95 and 98 property sheet.
const ORIGIN: (i32, i32) = crate::display::form::ORIGIN;
const TAB_X: i32 = 11;
const TAB_Y: i32 = 31;
const TAB_H: i32 = 18;
const TAB_PAD: i32 = 6;
const WIDTH: i32 = 367;
/// The pages' templates are 227 dialog units wide, 225 high in 98 (its Windows Setup page) and
/// 215 in 95; the sheet is the frame (8 wider, 6 higher than the page) and 40 below it.
fn page_h(era: Era) -> i32 {
    if era == Era::Win95 { 215 } else { 225 }
}
fn page(era: Era) -> Rect {
    let p = du(ORIGIN, 0, 0, 227, page_h(era));
    Rect::new(ORIGIN.0 - 4, ORIGIN.1 - 2, p.w + 8, p.h + 6)
}
pub fn size(era: Era) -> (i32, i32) {
    (WIDTH, page(era).bottom() + 39)
}
const BOX_ROW: i32 = 13;
const SETUP_ROW: i32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Install,
    Setup,
    StartupDisk,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Install, Page::Setup, Page::StartupDisk];
    pub fn title(self) -> &'static str {
        match self {
            Page::Install => "Install/Uninstall",
            Page::Setup => "Windows Setup",
            Page::StartupDisk => "Startup Disk",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleHelp,
    TitleClose,
    Tab(usize),
    Install,
    List,
    Row(usize),
    Scroll(Bar),
    AddRemove,
    Components,
    Details,
    HaveDisk,
    CreateDisk,
    Ok,
    Cancel,
    Apply,
}

impl Part {
    fn is_button(self) -> bool {
        matches!(self, Part::Install | Part::AddRemove | Part::Details | Part::HaveDisk | Part::CreateDisk | Part::Ok | Part::Cancel | Part::Apply)
    }
}

/// The words of a look's pages (the templates' own).
struct Words {
    setup_text: &'static str,
    startup_text: &'static str,
}

fn words(era: Era) -> Words {
    if era == Era::Win95 {
        Words {
            setup_text: "To add or remove a component, click the check box. A shaded box means that only part of the component will be installed. To see what's included in a component, click Details.",
            startup_text: "If you have trouble starting Windows, you can use a startup disk to start your computer, run diagnostic programs, and fix any problems.",
        }
    } else {
        Words {
            setup_text: "To add or remove a component, select or clear the check box. If the check box is shaded, only part of the component will be installed. To see what's included in a component, click Details.",
            startup_text: "If you have trouble starting Windows 98, you can use a startup disk to start your computer, run diagnostic programs, and fix many problems.",
        }
    }
}

const INSTALL_TEXT: &str = "To install a new program from a floppy disk or CD-ROM drive, click Install.";
const UNINSTALL_TEXT: &str = "&The following software can be automatically removed by Windows. To remove a program or to modify its installed components, select it from the list and click Add/Remove.";
const STARTUP_TEXT_2: &str = "To create a startup disk, click Create Disk. You will need one floppy disk.";
/// The description box's line on the Windows Setup page (Bevel95's, PROVISIONAL).
pub const FEATURES_LINE: &str = "Windows' own components are chosen in Windows Features. To open it, click Details.";

static INSTALL_PICTURE: crate::icons::ClassicIcon = crate::icons::ClassicIcon::art("appwiz/install", crate::art::Look::Win98);
static UNINSTALL_PICTURE: crate::icons::ClassicIcon = crate::icons::ClassicIcon::art("appwiz/uninstall", crate::art::Look::Win98);
static STARTUP_PICTURE: crate::icons::ClassicIcon = crate::icons::ClassicIcon::art("appwiz/startup-disk", crate::art::Look::Win98);

/// The window as it is now.
#[derive(Clone, Debug)]
pub struct AddRemoveSheet {
    pub era: Era,
    pub page: usize,
    /// The programs the list shows (sorted), by name.
    pub names: Vec<String>,
    /// Each row's identity (where its entry was read and its key: the platform's), beside `names`:
    /// the selection follows it across a reading, and a press acts on it, never on a row number or
    /// a name (the review of 2026-12-06, finding 4).
    pub ids: Vec<String>,
    /// The identities whose uninstaller this window started and that may still run: Add/Remove...
    /// is grayed for them (finding 2).
    pub busy: Vec<String>,
    /// The selected program (none when the window opens, as Windows' list).
    pub selected: Option<usize>,
    top: usize,
    /// "Space available on disk:", as the platform read it ("775.8 MB"), or nothing.
    pub free: Option<String>,
    pub focus: Part,
    /// The last of the page's buttons that had the focus (it stays framed).
    last_button: Option<Part>,
    pub pressed: Option<Part>,
    pub show_keys: bool,
    pub screen: (i32, i32),
    parts: Vec<(Part, Rect)>,
}

impl AddRemoveSheet {
    /// The window as it opens: the Install/Uninstall page, Install... with the focus.
    pub fn new(era: Era, names: Vec<String>) -> AddRemoveSheet {
        let mut s = AddRemoveSheet {
            era,
            page: 0,
            ids: names.clone(),
            busy: Vec::new(),
            names,
            selected: None,
            top: 0,
            free: None,
            focus: Part::Install,
            last_button: Some(Part::Install),
            pressed: None,
            show_keys: era.always_shows_keys(),
            screen: (0, 0),
            parts: Vec::new(),
        };
        s.lay_out();
        s
    }

    pub fn current(&self) -> Page {
        Page::ALL[self.page]
    }

    /// The list was read (again): its rows, each its identity and name. The selection stays on its
    /// program, found by its identity, if it is still there; a program of the same name elsewhere
    /// is another program. A focus on a button that grays goes to the list.
    pub fn set_rows(&mut self, rows: Vec<(String, String)>) {
        let was = self.chosen_id().map(str::to_string);
        (self.ids, self.names) = rows.into_iter().unzip();
        self.selected = was.and_then(|id| self.ids.iter().position(|m| *m == id));
        self.busy.retain(|b| self.ids.contains(b));
        let list = self.list();
        self.top = self.top.min(list.rows.saturating_sub(list.page()));
        if !self.enabled(self.focus) {
            self.focus = Part::List;
        }
        self.lay_out();
    }

    /// The list box of the Install/Uninstall page: the template's place and width; its height as the
    /// captures show it, nine whole rows of 13 in its frame (121: the template's 88 units would give
    /// ten; the applet sizes it so, measured on both Reference PCs).
    fn list(&self) -> List {
        let r = du(ORIGIN, 7, 105, 212, 88);
        List { rect: Rect::new(r.x, r.y, r.w, 9 * BOX_ROW + 4), row_h: BOX_ROW, rows: self.names.len(), sel: self.selected.unwrap_or(usize::MAX), top: self.top }
    }

    /// The Windows Setup page's empty components list (whole rows of 18).
    fn components(&self) -> Rect {
        let r = du(ORIGIN, 7, 44, 213, 61);
        Rect::new(r.x, r.y, r.w, (r.h - 4) / SETUP_ROW * SETUP_ROW + 4)
    }

    fn tabs(&self, font: &Font) -> Vec<Rect> {
        let mut x = TAB_X;
        Page::ALL
            .iter()
            .map(|p| {
                let w = font.measure(p.title()) + 2 * TAB_PAD;
                let r = Rect::new(x, TAB_Y, w, TAB_H);
                x += w;
                r
            })
            .collect()
    }

    fn buttons(&self) -> [(Part, Rect, &'static str); 3] {
        let y = size(self.era).1 - 33;
        [(Part::Ok, Rect::new(121, y, 75, 23), "OK"), (Part::Cancel, Rect::new(202, y, 75, 23), "Cancel"), (Part::Apply, Rect::new(283, y, 75, 23), "&Apply")]
    }

    fn page_buttons(&self) -> Vec<(Part, Rect, &'static str)> {
        let o = ORIGIN;
        match (self.current(), self.era) {
            (Page::Install, _) => vec![(Part::Install, du(o, 155, 36, 64, 14), "&Install..."), (Part::AddRemove, du(o, 155, 194, 64, 14), "Add/&Remove...")],
            (Page::Setup, Era::Win95) => vec![(Part::Details, du(o, 160, 170, 53, 14), "&Details..."), (Part::HaveDisk, du(o, 165, 194, 53, 14), "&Have Disk...")],
            (Page::Setup, _) => vec![(Part::Details, du(o, 160, 180, 53, 14), "&Details..."), (Part::HaveDisk, du(o, 165, 204, 53, 14), "&Have Disk...")],
            (Page::StartupDisk, _) => vec![(Part::CreateDisk, du(o, 149, 60, 70, 14), "&Create Disk...")],
        }
    }

    fn lay_out(&mut self) {
        let mut parts = Vec::new();
        let (help, close) = dialog::title_button_rects(WIDTH);
        parts.extend([(Part::TitleHelp, help), (Part::TitleClose, close)]);
        if self.current() == Page::Install {
            let list = self.list();
            if let Some(bar) = list.scroll() {
                let r = bar.rects(list.top);
                parts.extend([
                    (Part::Scroll(Bar::Up), r.up),
                    (Part::Scroll(Bar::Down), r.down),
                    (Part::Scroll(Bar::Thumb), r.thumb),
                    (Part::Scroll(Bar::PageUp), r.page_up),
                    (Part::Scroll(Bar::PageDown), r.page_down),
                ]);
            }
            parts.extend(list.shown_rows().into_iter().map(|(i, r)| (Part::Row(i), r)));
            parts.push((Part::List, list.rect));
        }
        if self.current() == Page::Setup {
            parts.push((Part::Components, self.components()));
        }
        parts.extend(self.page_buttons().into_iter().map(|(p, r, _)| (p, r)));
        parts.extend(self.buttons().into_iter().map(|(p, r, _)| (p, r)));
        self.parts = parts;
    }

    /// The tab parts need the font: added at `layout`.
    fn lay_out_tabs(&mut self, font: &Font) {
        let page = self.page;
        let tabs: Vec<(Part, Rect)> = self
            .tabs(font)
            .into_iter()
            .enumerate()
            .map(|(i, t)| (Part::Tab(i), if i == page { Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 2) } else { t }))
            .collect();
        self.parts.retain(|(p, _)| !matches!(p, Part::Tab(_)));
        self.parts.splice(0..0, tabs);
    }

    fn part_rect(&self, part: Part) -> Option<Rect> {
        self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r)
    }

    /// Goes to page `page`, the focus on the tab (as a click on it does).
    pub fn show_page(&mut self, page: usize) {
        self.page = page % Page::ALL.len();
        self.focus = Part::Tab(self.page);
        self.pressed = None;
        self.lay_out();
    }

    fn select(&mut self, i: usize) {
        if i < self.names.len() {
            self.selected = Some(i);
            let mut list = self.list();
            list.sel = i;
            list.show_sel();
            self.top = list.top;
            self.lay_out();
        }
    }

    fn scroll_by(&mut self, delta: i32) {
        let mut list = self.list();
        list.set_top((self.top as i32 + delta).max(0) as usize);
        self.top = list.top;
        self.lay_out();
    }

    /// The selected program's place in `names`, for the host.
    pub fn chosen(&self) -> Option<usize> {
        self.selected.filter(|&i| i < self.names.len())
    }

    /// The selected program's identity: what a press acts on.
    pub fn chosen_id(&self) -> Option<&str> {
        self.chosen().and_then(|i| self.ids.get(i)).map(String::as_str)
    }

    /// Its uninstaller was started from this window and may still run (Add/Remove... grays for it;
    /// the focus on it goes to the list).
    pub fn set_busy(&mut self, busy: Vec<String>) {
        self.busy = busy;
        if !self.enabled(self.focus) {
            self.focus = Part::List;
        }
        self.lay_out();
    }

    /// The framed (default) button, which Enter presses: the focused button; else the last other
    /// button of the page that had the focus; else Install... on its page (the 98 capture
    /// `win98-truecolor-appwiz-selected`: Install... framed while the list has the focus), OK on the
    /// others. **Add/Remove... is never the default unless it has the focus** (the review of
    /// 2026-12-06, finding 1: Windows' dialog manager gives the default back when the focus leaves a
    /// push button for a control that is none, so Enter in the list never started an uninstaller).
    fn default_button(&self) -> Part {
        if self.focus.is_button() && self.enabled(self.focus) {
            return self.focus;
        }
        match self.last_button {
            Some(p) if p != Part::AddRemove && self.enabled(p) && self.page_buttons().iter().any(|(b, _, _)| *b == p) => p,
            _ if self.current() == Page::Install => Part::Install,
            _ => Part::Ok,
        }
    }

    fn focus_to(&mut self, part: Part) {
        self.focus = part;
        if part.is_button() {
            self.last_button = Some(part);
        }
    }

    fn paint_text(fb: &mut Framebuffer, font: &Font, r: Rect, text: &str, color: u32, keys: bool) {
        let plain = text.replacen('&', "", 1);
        for (i, line) in dialog::wrap(font, &plain, r.w).iter().enumerate() {
            let y = r.y + i as i32 * font.height;
            if y >= r.bottom() {
                break;
            }
            // The access key's mark sits before the first letter (the templates' only one).
            let label = if i == 0 && text.starts_with('&') { format!("&{line}") } else { line.clone() };
            font.draw_label(fb, (r.x, y), &label, i32::MAX, color, keys);
        }
    }

    fn picture(fb: &mut Framebuffer, theme: &Theme, icon: &Icon, at: Rect) {
        crate::colors16::draw_picture(fb, theme, icon, at.x, at.y);
    }

    pub fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let font = fonts.regular;
        let keys = self.show_keys;
        let held = |part: Part| self.pressed == Some(part);
        let buttons = TitleButtons {
            help: self.part_rect(Part::TitleHelp).map(|r| (r, held(Part::TitleHelp))),
            close: self.part_rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))),
        };
        dialog::window_frame(fb, theme, fonts, self.era, TITLE, &buttons);
        let tabs = self.tabs(font);
        let page_r = page(self.era);
        for (i, &t) in tabs.iter().enumerate() {
            if i != self.page {
                crate::properties::tab(fb, c, t);
                font.draw(fb, t.x + TAB_PAD, t.y + 3, Page::ALL[i].title(), c.text);
            }
        }
        crate::properties::page_frame(fb, c, page_r);
        if let Some(&t) = tabs.get(self.page) {
            let drawn = Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 3);
            crate::properties::front_tab(fb, c, drawn);
            if !c.luna {
                // Under the chosen tab the page's light inner line is not drawn (the captures: from
                // the tab's own left edge, but never over the page frame's corner).
                let from = drawn.x.max(page_r.x + 2);
                fb.fill(Rect::new(from, page_r.y + 1, drawn.right() - from, 1), c.face);
            }
            font.draw(fb, t.x + TAB_PAD, drawn.y + 3, Page::ALL[self.page].title(), c.text);
            if self.focus == Part::Tab(self.page) && keys {
                dialog::focus_dots(fb, t.inset(1, 1, 1, 1), (0, 0), c.text);
            }
        }
        let o = ORIGIN;
        let w = words(self.era);
        match self.current() {
            Page::Install => {
                Self::picture(fb, theme, &INSTALL_PICTURE.icon(), du(o, 7, 7, 18, 20));
                Self::paint_text(fb, font, du(o, 40, 7, 179, 20), INSTALL_TEXT, c.text, keys);
                let line = du(o, 7, 58, 212, 1);
                // An etched line: its shadow row one shorter, the light row under it whole and
                // closing its right end (the captures).
                fb.hline(line.x, line.y, line.w - 1, c.shadow);
                fb.set(line.right() - 1, line.y, c.highlight);
                fb.hline(line.x, line.y + 1, line.w, c.highlight);
                Self::picture(fb, theme, &UNINSTALL_PICTURE.icon(), du(o, 7, 67, 18, 20));
                Self::paint_text(fb, font, du(o, 40, 67, 180, 36), UNINSTALL_TEXT, c.text, keys);
                let list = self.list();
                let scroll_held = match self.pressed {
                    Some(Part::Scroll(b)) => Some(b),
                    _ => None,
                };
                paint_box(fb, theme, font, &list, &self.names, self.focus == Part::List && keys, scroll_held, true);
            }
            Page::Setup => {
                let (text_h, labels): (i32, &[(&str, i32)]) = if self.era == Era::Win95 {
                    (28, &[("Space required:", 108), ("Space available on disk:", 118)])
                } else {
                    (28, &[("Space used by installed components:", 108), ("Space required:", 118), ("Space available on disk:", 128)])
                };
                Self::paint_text(fb, font, du(o, 7, 7, 213, text_h), w.setup_text, c.text, keys);
                font.draw_label(fb, (du(o, 7, 34, 51, 9).x, du(o, 7, 34, 51, 9).y), "&Components:", i32::MAX, c.text, keys);
                let list = self.components();
                dialog::well(fb, list, c);
                paint_disabled_bar(fb, theme, Rect::new(list.right() - 18, list.y + 2, 16, list.h - 4), (list.x, list.y));
                let n = labels.len();
                for (i, &(label, y)) in labels.iter().enumerate() {
                    let r = du(o, 7, y, 125, 9);
                    font.draw(fb, r.x, r.y, label, c.text);
                    let value = if i + 1 == n { self.free.clone().unwrap_or_default() } else { "0.0 MB".to_string() };
                    let v = du(o, 145, y, 56, 8);
                    font.draw(fb, v.right() - font.measure(&value), v.y, &value, c.text);
                }
                let (group_y, text_y) = if self.era == Era::Win95 { (129, 140) } else { (139, 150) };
                crate::properties::group_box(fb, c, font, du(o, 7, group_y, 212, 60), "Description", keys);
                Self::paint_text(fb, font, du(o, 13, text_y, 201, 24), FEATURES_LINE, c.text, keys);
            }
            Page::StartupDisk => {
                Self::picture(fb, theme, &STARTUP_PICTURE.icon(), du(o, 7, 7, 18, 20));
                Self::paint_text(fb, font, du(o, 40, 7, 179, 26), w.startup_text, c.text, keys);
                Self::paint_text(fb, font, du(o, 40, 34, 181, 16), STARTUP_TEXT_2, c.text, keys);
            }
        }
        let framed = self.default_button();
        for (part, r, label) in self.page_buttons().into_iter().chain(self.buttons()) {
            let focused = self.focus == part && keys;
            dialog::push_button(fb, theme, font, r, label, framed == part, held(part), focused, self.enabled(part), keys);
        }
    }
}

/// The scroll bar of a list box that always has one (LBS_DISABLENOSCROLL) while it has nothing to
/// scroll: the track's checkerboard and both arrows grayed, no thumb (the 98 capture's empty list).
fn paint_disabled_bar(fb: &mut Framebuffer, theme: &Theme, bar: Rect, origin: (i32, i32)) {
    let c = &theme.colors;
    for y in bar.y + 16..bar.bottom() - 16 {
        for x in bar.x..bar.right() {
            fb.set(x, y, if (x - origin.0 + y - origin.1).rem_euclid(2) == 1 { c.highlight } else { c.face });
        }
    }
    for (r, up) in [(Rect::new(bar.x, bar.y, 16, 16), true), (Rect::new(bar.x, bar.bottom() - 16, 16, 16), false)] {
        fb.fill(r, c.face);
        fb.frame(r, c.light, c.dark_shadow);
        fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
        // The arrow etched: white one pixel down and right, the shadow color over it.
        for (dx, color) in [(1, c.highlight), (0, c.shadow)] {
            for row in 0..4 {
                let (w, y) = if up { (1 + 2 * row, r.y + 6 + row) } else { (7 - 2 * row, r.y + 6 + row) };
                fb.hline(r.x + 7 - (w - 1) / 2 + dx, y + dx, w, color);
            }
        }
    }
}

impl kit::Form for AddRemoveSheet {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }
    fn size(&self) -> (i32, i32) {
        size(self.era)
    }
    fn layout(&mut self, fonts: &Fonts) {
        self.lay_out();
        self.lay_out_tabs(fonts.regular);
    }
    fn set_screen(&mut self, x: i32, y: i32) {
        self.screen = (x, y);
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        AddRemoveSheet::paint(self, fb, theme, fonts);
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.parts.iter().find(|(_, r)| r.contains(x, y)).map(|&(p, _)| p)
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        self.part_rect(part)
    }
    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::AddRemove => self.chosen_id().is_some_and(|id| !self.busy.iter().any(|b| b == id)),
            Part::HaveDisk | Part::CreateDisk | Part::Apply | Part::Components => false,
            _ => true,
        }
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.focus_to(part);
    }
    fn tab_stops(&self) -> Vec<Part> {
        let page: &[Part] = match self.current() {
            Page::Install => &[Part::Install, Part::List, Part::AddRemove],
            Page::Setup => &[Part::Details],
            Page::StartupDisk => &[],
        };
        page.iter().copied().chain([Part::Ok, Part::Cancel, Part::Tab(self.page)]).filter(|&p| self.enabled(p)).collect()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {
        self.show_keys = true;
    }
    fn enter(&self) -> Part {
        self.default_button()
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }
    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        // Ctrl+Tab and Ctrl+Shift+Tab go through the pages, as in every property sheet.
        if key == Key::Tab && mods.ctrl {
            let n = Page::ALL.len();
            let to = if mods.shift { (self.page + n - 1) % n } else { (self.page + 1) % n };
            let focus_was_tab = matches!(self.focus, Part::Tab(_));
            self.show_page(to);
            if !focus_was_tab {
                self.focus = self.tab_stops().first().copied().unwrap_or(Part::Ok);
            }
            return Some(Vec::new());
        }
        match (self.focus, key) {
            (Part::Tab(_), Key::Left | Key::Right) => {
                let n = Page::ALL.len();
                self.show_page(if key == Key::Right { self.page + 1 } else { self.page + n - 1 });
                Some(Vec::new())
            }
            (Part::List, Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End) if !self.names.is_empty() => {
                let last = self.names.len() - 1;
                let page = self.list().page();
                let at = self.selected;
                let to = match key {
                    Key::Up => at.map_or(0, |i| i.saturating_sub(1)),
                    Key::Down => at.map_or(0, |i| (i + 1).min(last)),
                    Key::PageUp => at.map_or(0, |i| i.saturating_sub(page - 1)),
                    Key::PageDown => at.map_or(0, |i| (i + page - 1).min(last)),
                    Key::Home => 0,
                    _ => last,
                };
                self.select(to);
                Some(Vec::new())
            }
            _ => None,
        }
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::List && ch.is_alphanumeric() && !self.names.is_empty() {
            let n = self.names.len();
            let start = self.selected.map_or(0, |i| i + 1);
            if let Some(i) = (0..n).map(|k| (start + k) % n).find(|&i| self.names[i].chars().next().is_some_and(|c| c.to_lowercase().eq(ch.to_lowercase()))) {
                self.select(i);
            }
            return Vec::new();
        }
        if ch.is_alphanumeric() { self.access(ch) } else { Vec::new() }
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        self.show_keys = true;
        let target = match (self.current(), ch.to_ascii_lowercase()) {
            (Page::Install, 'i') => Some(Part::Install),
            (Page::Install, 'r') => Some(Part::AddRemove),
            (Page::Install, 't') => {
                self.focus = Part::List;
                None
            }
            (Page::Setup, 'd') => Some(Part::Details),
            (Page::Setup, 'c') => {
                self.focus = Part::Components;
                None
            }
            _ => None,
        };
        match target {
            Some(part) if self.enabled(part) => {
                self.focus_to(part);
                vec![Effect::Activate(part)]
            }
            _ => Vec::new(),
        }
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        if self.focus.is_button() { kit::activate(self, self.focus) } else { Vec::new() }
    }
    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Tab(i)) => {
                self.show_page(i);
                Press::Done
            }
            Some(Part::Row(i)) => {
                self.focus = Part::List;
                self.select(i);
                Press::Done
            }
            Some(Part::List) => {
                self.focus = Part::List;
                Press::Done
            }
            Some(Part::Scroll(b @ (Bar::Up | Bar::Down))) => {
                self.scroll_by(if b == Bar::Up { -1 } else { 1 });
                Press::Hold(Part::Scroll(b))
            }
            Some(Part::Scroll(b @ (Bar::PageUp | Bar::PageDown))) => {
                let page = self.list().page() as i32;
                self.scroll_by(if b == Bar::PageUp { -page } else { page });
                Press::Done
            }
            Some(Part::Scroll(Bar::Thumb)) => Press::Grab(Part::Scroll(Bar::Thumb), self.top as i32),
            Some(p) if p.is_button() && self.enabled(p) => {
                self.focus_to(p);
                Press::Hold(p)
            }
            Some(p @ (Part::TitleHelp | Part::TitleClose)) => Press::Hold(p),
            Some(_) => Press::Done,
            None => Press::Nothing,
        }
    }
    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        match self.hit(x, y) {
            Some(Part::Row(i)) if self.current() == Page::Install => {
                self.select(i);
                // Not while its uninstaller may still run (a second double-click does nothing).
                Some(if self.enabled(Part::AddRemove) { vec![Effect::Activate(Part::AddRemove)] } else { Vec::new() })
            }
            _ => None,
        }
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        if part.is_button() || matches!(part, Part::TitleHelp | Part::TitleClose) { vec![Effect::Activate(part)] } else { Vec::new() }
    }
    fn drag(&mut self, _part: Part, grab_y: i32, grab_top: i32, _x: i32, y: i32) -> bool {
        let Some(bar) = self.list().scroll() else { return false };
        let top = bar.dragged(grab_top, y - grab_y);
        let changed = top != self.top;
        self.top = top;
        self.lay_out();
        changed
    }
    fn wheel(&mut self, notches: i32) {
        if self.current() == Page::Install {
            self.scroll_by(-3 * notches);
        }
    }
}

/// A held scroll arrow scrolls on (the host's timer). True if the list moved.
pub fn scroll_on(s: &mut AddRemoveSheet) -> bool {
    let before = s.top;
    match s.pressed {
        Some(Part::Scroll(Bar::Up)) => s.scroll_by(-1),
        Some(Part::Scroll(Bar::Down)) => s.scroll_by(1),
        _ => {}
    }
    s.top != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(era: Era, n: usize) -> AddRemoveSheet {
        AddRemoveSheet::new(era, (0..n).map(|i| format!("Program {i:03}")).collect())
    }

    #[test]
    fn the_sheet_has_the_measured_size() {
        assert_eq!(size(Era::Win98), (367, 460));
        assert_eq!(size(Era::Win95), (367, 443));
        assert_eq!(page(Era::Win98), Rect::new(9, 49, 349, 372));
        let s = sheet(Era::Win98, 3);
        // The list: 318 wide, nine rows of 13 and its frame (the capture: 222..342).
        assert_eq!(s.list().rect, Rect::new(24, 222, 318, 121));
        assert_eq!(s.part_rect(Part::Install), Some(Rect::new(246, 110, 96, 23)));
        assert_eq!(s.part_rect(Part::Ok), Some(Rect::new(121, 427, 75, 23)));
        assert_eq!(s.components(), Rect::new(24, 123, 320, 94));
    }

    #[test]
    fn add_remove_needs_a_selected_program() {
        let mut s = sheet(Era::Win98, 3);
        assert_eq!((s.focus, s.enter()), (Part::Install, Part::Install));
        assert!(!s.enabled(Part::AddRemove));
        assert_eq!(s.tab_stops(), [Part::Install, Part::List, Part::Ok, Part::Cancel, Part::Tab(0)]);
        s.set_focus(Part::List);
        assert_eq!(s.enter(), Part::Install, "Install... stays framed, as on the Reference PC");
        s.key(Key::Down, Mods::default());
        assert_eq!(s.chosen(), Some(0));
        assert!(s.enabled(Part::AddRemove));
        s.key(Key::End, Mods::default());
        assert_eq!(s.chosen(), Some(2));
        assert_eq!(s.access('r'), vec![Effect::Activate(Part::AddRemove)]);
        // A double-click on a row is Add/Remove on it.
        let r = s.part_rect(Part::Row(1)).unwrap();
        assert_eq!(s.double_click(r.x + 5, r.y + 3), Some(vec![Effect::Activate(Part::AddRemove)]));
        assert_eq!(s.chosen(), Some(1));
        // The list read again without it: nothing is selected, Add/Remove... grays.
        s.set_rows(vec![("Program 000".into(), "Program 000".into()), ("Program 002".into(), "Program 002".into())]);
        assert_eq!(s.chosen(), None);
        assert!(!s.enabled(Part::AddRemove));
    }

    fn rows(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(i, n)| (i.to_string(), n.to_string())).collect()
    }

    /// A stray Enter never starts an uninstaller (the review of 2026-12-06, finding 1): after
    /// Add/Remove... was pressed, Enter in the list presses Install..., as Windows' dialog manager
    /// gave the default back; Add/Remove... is Enter's only while it has the focus; a reading of
    /// the list does not make it the default either.
    #[test]
    fn enter_in_the_list_never_starts_an_uninstaller() {
        let mut s = sheet(Era::Win98, 3);
        s.set_focus(Part::List);
        s.key(Key::Down, Mods::default());
        s.set_focus(Part::AddRemove);
        assert_eq!(s.enter(), Part::AddRemove, "with the focus on it, Enter is Add/Remove...");
        s.set_focus(Part::List);
        s.key(Key::Down, Mods::default());
        assert_eq!(s.enter(), Part::Install, "the focus left it: Install... is framed again");
        // A reading keeps the selection (by identity) and the focus in the list: still Install....
        let ids = s.ids.clone();
        s.set_rows(ids.iter().map(|i| (i.clone(), i.clone())).collect());
        assert_eq!(s.enter(), Part::Install);
        // A reading while the focus was on Add/Remove... whose entry is now busy: the focus goes to
        // the list, and Enter is Install....
        s.set_focus(Part::AddRemove);
        s.set_busy(vec![s.chosen_id().unwrap().to_string()]);
        assert_eq!(s.focus, Part::List);
        assert_eq!(s.enter(), Part::Install);
        s.show_page(1);
        s.set_focus(Part::Components);
        assert_eq!(s.enter(), Part::Ok, "other pages: OK");
    }

    /// While an uninstaller started from the window may still run, Add/Remove... is grayed for that
    /// entry and a double-click does nothing (finding 2); other entries stay usable.
    #[test]
    fn a_busy_entry_cannot_be_started_twice() {
        let mut s = AddRemoveSheet::new(Era::Win98, Vec::new());
        s.set_rows(rows(&[("Machine\\{A}", "Alpha"), ("User\\b", "Beta")]));
        s.set_focus(Part::List);
        s.key(Key::Down, Mods::default());
        assert_eq!(s.chosen_id(), Some("Machine\\{A}"));
        assert!(s.enabled(Part::AddRemove));
        s.set_busy(vec!["Machine\\{A}".into()]);
        assert!(!s.enabled(Part::AddRemove));
        let r = s.part_rect(Part::Row(0)).unwrap();
        assert_eq!(s.double_click(r.x + 5, r.y + 3), Some(Vec::new()));
        assert_eq!(s.access('r'), Vec::new());
        s.key(Key::Down, Mods::default());
        assert!(s.enabled(Part::AddRemove), "another entry can be started");
        // Gone from the list: no longer busy.
        s.set_rows(rows(&[("User\\b", "Beta")]));
        assert!(s.busy.is_empty());
    }

    /// The selection follows the entry's identity, never its name or row (finding 4): two entries
    /// of one name are two programs.
    #[test]
    fn the_selection_follows_the_identity_not_the_name() {
        let mut s = AddRemoveSheet::new(Era::Win98, Vec::new());
        s.set_rows(rows(&[("Machine\\{A}", "Tool"), ("User\\tool", "Tool")]));
        s.set_focus(Part::List);
        s.key(Key::End, Mods::default());
        assert_eq!(s.chosen_id(), Some("User\\tool"));
        // Read again with the rows in another order: the same entry stays selected.
        s.set_rows(rows(&[("User\\tool", "Tool"), ("Machine\\{A}", "Tool")]));
        assert_eq!((s.chosen(), s.chosen_id()), (Some(0), Some("User\\tool")));
        // Read again without it: the other "Tool" is not taken for it.
        s.set_rows(rows(&[("Machine\\{A}", "Tool")]));
        assert_eq!(s.chosen_id(), None);
    }

    #[test]
    fn ctrl_tab_goes_through_the_pages_and_their_buttons_are_as_decided() {
        let mut s = sheet(Era::Win95, 0);
        let ctrl = Mods { shift: false, ctrl: true };
        s.key(Key::Tab, ctrl);
        assert_eq!(s.current(), Page::Setup);
        assert!(s.enabled(Part::Details) && !s.enabled(Part::HaveDisk));
        assert_eq!(s.part_rect(Part::Details).map(|r| r.y), Some(du(ORIGIN, 0, 170, 1, 1).y));
        s.key(Key::Tab, ctrl);
        assert_eq!(s.current(), Page::StartupDisk);
        assert!(!s.enabled(Part::CreateDisk) && !s.enabled(Part::Apply));
        s.key(Key::Tab, Mods { shift: true, ctrl: true });
        assert_eq!(s.current(), Page::Setup);
        s.key(Key::Tab, ctrl);
        s.key(Key::Tab, ctrl);
        assert_eq!(s.current(), Page::Install);
        assert_eq!(s.escape(), Part::Cancel);
    }

    #[test]
    fn a_long_list_scrolls_and_letters_find_programs() {
        let mut s = sheet(Era::Win98, 500);
        assert!(s.list().scroll().is_some());
        s.set_focus(Part::List);
        s.key(Key::End, Mods::default());
        assert_eq!((s.chosen(), s.top), (Some(499), 491));
        s.wheel(200);
        assert_eq!(s.top, 0);
        s.names[7] = "Zebra".into();
        s.typed('z');
        assert_eq!(s.chosen(), Some(7));
    }
}
