//! Mouse Properties. All changes stay here until the host receives Apply or OK.
//! The double-click sample measures presses against the pending interval,
//! including two ordinary presses which Windows doesn't yet call a double-click.
use crate::dialog;
use crate::droplist::{DropList, ListPart, Shown};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::scroll::ScrollBar;
use crate::system_pointers::{self as pointers, Role, Set};
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme};
use std::time::{Duration, Instant};
use system::Values;

mod paint;
mod pictures;
pub mod system;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Buttons,
    Pointers,
    Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleHelp,
    TitleClose,
    Tab(Page),
    Ok,
    Cancel,
    Apply,
    Hand(bool),
    Test,
    DoubleClick,
    Swap,
    Precision,
    Scheme,
    Roles,
    List(ListPart),
    Speed,
    Trails,
    Length,
    Snap,
    Shadow,
    Acceleration(usize),
}

const SIZE: (i32, i32) = (404, 448);
const PAGES: [Page; 3] = [Page::Buttons, Page::Pointers, Page::Motion];
const OPTIONS: [(Part, Rect); 3] = [
    (Part::Ok, Rect::new(158, 415, 75, 23)),
    (Part::Cancel, Rect::new(239, 415, 75, 23)),
    (Part::Apply, Rect::new(320, 415, 75, 23)),
];
const ROLES: [(&str, Option<Role>); 15] = [
    ("Normal Select", Some(Role::Arrow)),
    ("Help Select", Some(Role::Help)),
    ("Working In Background", Some(Role::AppStarting)),
    ("Busy", Some(Role::Wait)),
    ("Precision Select", Some(Role::Cross)),
    ("Text Select", Some(Role::IBeam)),
    ("Handwriting", None),
    ("Unavailable", Some(Role::No)),
    ("Vertical Resize", Some(Role::SizeNs)),
    ("Horizontal Resize", Some(Role::SizeWe)),
    ("Diagonal Resize 1", Some(Role::SizeNwse)),
    ("Diagonal Resize 2", Some(Role::SizeNesw)),
    ("Move", Some(Role::SizeAll)),
    ("Alternate Select", Some(Role::Up)),
    ("Link Select", Some(Role::Hand)),
];

pub struct MouseWindow {
    pub set: Set,
    pub pointers_enabled: bool,
    pub opened: Values,
    pub edited: Values,
    pub opened_scheme: usize,
    pub scheme: usize,
    tabs: Vec<(Page, Rect)>,
    page: Page,
    focus: Part,
    held: Option<Part>,
    keys: bool,
    screen: (i32, i32),
    last_click: Option<(Instant, i32, i32)>,
    box_open: bool,
    length: u32,
    drop: Option<Shown>,
    role: usize,
    top: usize,
}

impl MouseWindow {
    pub fn new(set: Set, values: Values, scheme: usize, fonts: &Fonts) -> Self {
        let mut window = Self {
            set,
            pointers_enabled: true,
            opened: values,
            edited: values,
            scheme,
            opened_scheme: scheme,
            tabs: Vec::new(),
            page: Page::Buttons,
            focus: Part::Ok,
            held: None,
            keys: matches!(set, Set::Win95 | Set::Win98),
            screen: (0, 0),
            last_click: None,
            box_open: false,
            length: 7,
            drop: None,
            role: 0,
            top: 0,
        };
        window.applied(values, scheme);
        window.layout(fonts);
        window.select(Page::Buttons);
        window
    }

    pub fn applied(&mut self, actual: Values, scheme: usize) {
        self.opened = actual;
        self.edited = actual;
        self.scheme = scheme.min(self.schemes().len().saturating_sub(1));
        self.opened_scheme = self.scheme;
        if let Some(n @ 2..) = actual.trails {
            self.length = n;
        }
        if self.focus == Part::Apply {
            self.focus = Part::Ok;
        }
    }

    pub fn changed(&self) -> bool {
        self.opened != self.edited || self.opened_scheme != self.scheme
    }

    fn era(&self) -> Era {
        match self.set {
            Set::Win95 => Era::Win95,
            Set::Win98 => Era::Win98,
            _ => Era::Win2000,
        }
    }

    fn schemes(&self) -> &'static [&'static str] {
        pointers::schemes(self.set)
    }

    fn roles(&self) -> &'static [(&'static str, Option<Role>)] {
        &ROLES[..if self.set == Set::Win95 { 14 } else { 15 }]
    }

    fn role_bar(&self) -> ScrollBar {
        let r = self.role_list().inset(2, 2, 2, 2);
        ScrollBar { bar: Rect::new(r.right() - 16, r.y, 16, r.h), total: self.roles().len(), page: (r.h / 34) as usize }
    }

    fn choose_role(&mut self, i: usize) {
        let bar = self.role_bar();
        self.role = i.min(bar.total - 1);
        self.top = self.top.min(self.role).max((self.role + 1).saturating_sub(bar.page));
    }

    fn list(&self) -> DropList {
        let r = self.scheme_field();
        DropList::new(r.x, r.bottom(), r.w, self.schemes().len().min(if self.set == Set::WinXp { 20 } else { 18 }))
    }

    fn toggle_list(&mut self) {
        if self.drop.is_some() {
            self.close_open_list(true);
        } else if self.enabled(Part::Scheme) {
            self.focus = Part::Scheme;
            self.drop = Some(Shown::open(&self.list(), self.schemes().len(), Some(self.scheme)));
        }
    }

    fn pick(&mut self, i: usize) {
        let list = self.list();
        if let Some(drop) = &mut self.drop {
            drop.select(&list, i);
        } else {
            self.scheme = i;
        }
    }

    fn first_control(&self) -> Part {
        self.controls().into_iter().map(|(part, _)| part).find(|&part| self.is_stop(part)).unwrap_or(Part::Ok)
    }

    pub fn select(&mut self, page: Page) {
        self.page = page;
        self.drop = None;
        self.held = None;
        self.last_click = None;
        self.focus = self.first_control();
    }

    fn cycle(&mut self, back: bool, stay: bool) {
        if let Some(page) = kit::step(&PAGES, self.page, back) {
            self.select(page);
            if stay {
                self.focus = Part::Tab(page);
            }
        }
    }

    fn test_at(&mut self, now: Instant, x: i32, y: i32) {
        let Some(ms) = self.edited.double_click else { return };
        if let Some((time, px, py)) = self.last_click
            && now.saturating_duration_since(time) <= Duration::from_millis(u64::from(ms))
            && (x - px).abs() <= 2
            && (y - py).abs() <= 2
        {
            self.box_open = !self.box_open;
            self.last_click = None;
        } else {
            self.last_click = Some((now, x, y));
        }
    }

    fn modern(&self) -> bool {
        matches!(self.set, Set::Win2000 | Set::WinXp)
    }
    fn role_list(&self) -> Rect {
        if self.modern() { Rect::new(24, 176, 356, 184) } else { Rect::new(24, 155, 356, 208) }
    }
    fn scheme_field(&self) -> Rect {
        Rect::new(33, 85, 248, 21)
    }

    fn controls(&self) -> Vec<(Part, Rect)> {
        use Part::*;
        let mut controls = match self.page {
            Page::Buttons if self.set == Set::WinXp => vec![
                (Swap, Rect::new(33, 79, 209, 23)),
                (DoubleClick, Rect::new(108, 244, 117, 26)),
                (Test, Rect::new(310, 214, 59, 60)),
            ],
            Page::Motion if self.set == Set::WinXp => vec![
                (Speed, Rect::new(105, 103, 120, 26)),
                (Precision, Rect::new(76, 137, 227, 16)),
                (Snap, Rect::new(76, 186, 273, 28)),
                (Trails, Rect::new(76, 256, 288, 21)),
                (Length, Rect::new(105, 277, 120, 26)),
            ],
            Page::Buttons => {
                let (speed, test) =
                    if self.set == Set::Win2000 { ((70, 332), (291, 300)) } else { ((64, 285), (268, 285)) };
                vec![
                    (Hand(false), Rect::new(33, 87, 99, 15)),
                    (Hand(true), Rect::new(133, 87, 99, 15)),
                    (DoubleClick, Rect::new(speed.0, speed.1, 153, 26)),
                    (Test, Rect::new(test.0, test.1, 80, 85)),
                ]
            }
            Page::Pointers => {
                let mut controls = vec![(Scheme, self.scheme_field()), (Roles, self.role_list())];
                if self.modern() {
                    controls.push((Shadow, Rect::new(24, 366, 150, 20)));
                }
                controls
            }
            Page::Motion if self.set == Set::Win2000 => vec![
                (Speed, Rect::new(139, 108, 120, 26)),
                (Acceleration(0), Rect::new(66, 222, 50, 16)),
                (Acceleration(1), Rect::new(148, 222, 42, 16)),
                (Acceleration(2), Rect::new(219, 222, 60, 16)),
                (Acceleration(3), Rect::new(298, 222, 45, 16)),
                (Snap, Rect::new(88, 283, 273, 21)),
            ],
            Page::Motion => vec![
                (Speed, Rect::new(126, 93, 201, 26)),
                (Trails, Rect::new(97, 176, 123, 21)),
                (Length, Rect::new(126, 205, 201, 26)),
            ],
        };
        controls.extend(OPTIONS);
        controls
    }

    fn acceleration(&self) -> usize {
        acceleration_index(self.edited.acceleration.unwrap_or_default())
    }

    fn is_stop(&self, part: Part) -> bool {
        self.enabled(part)
            && match part {
                Part::Hand(left) => self.edited.swapped == Some(left),
                Part::Acceleration(i) => i == self.acceleration(),
                Part::Test => false,
                _ => true,
            }
    }

    fn activate(&mut self, part: Part) -> Vec<Effect<Part>> {
        if !self.enabled(part) {
            return Vec::new();
        }
        use Part::*;
        match part {
            Hand(left) => self.edited.swapped = Some(left),
            Swap => self.edited.swapped = self.edited.swapped.map(|on| !on),
            Precision => {
                if let Some([a, b, n]) = self.edited.acceleration {
                    self.edited.acceleration =
                        Some(self.opened.acceleration.filter(|raw| (raw[2] != 0) == (n == 0)).unwrap_or([
                            a,
                            b,
                            i32::from(n == 0),
                        ]));
                }
            }
            Shadow => self.edited.shadow = self.edited.shadow.map(|on| !on),
            Snap => self.edited.snap = self.edited.snap.map(|on| !on),
            Trails => {
                self.edited.trails = Some(if self.edited.trails.is_some_and(|n| n > 1) {
                    self.opened.trails.filter(|&n| n <= 1).unwrap_or(0)
                } else {
                    self.length
                });
            }
            Acceleration(i) => {
                self.edited.acceleration =
                    Some(self.opened.acceleration.filter(|&a| acceleration_index(a) == i).unwrap_or(ACCELERATION[i]));
            }
            Scheme => self.toggle_list(),
            Ok | Cancel | Apply | TitleHelp | TitleClose => return kit::activate(self, part),
            _ => {}
        }
        Vec::new()
    }

    /// Vertical scroll actions work alike in the role viewer and open scheme list.
    fn scroll_bar(&self) -> (ScrollBar, usize) {
        match self.drop {
            Some(drop) => (self.list().scroll_bar(self.schemes().len()), drop.top),
            None => (self.role_bar(), self.top),
        }
    }
    fn set_top(&mut self, top: usize) {
        if let Some(drop) = &mut self.drop {
            drop.top = top;
        } else {
            self.top = top;
        }
    }
    fn scroll(&mut self, delta: i32) {
        let (bar, top) = self.scroll_bar();
        self.set_top((top as i32 + delta).clamp(0, bar.total.saturating_sub(bar.page) as i32) as usize);
    }

    fn on_list(&self, x: i32, y: i32) -> ListPart {
        let (bar, top) = self.scroll_bar();
        if bar.total > bar.page && bar.bar.contains(x, y) {
            let r = bar.rects(top);
            for (rect, p) in [
                (r.up, ListPart::Up),
                (r.down, ListPart::Down),
                (r.thumb, ListPart::Thumb),
                (r.page_up, ListPart::PageUp),
                (r.page_down, ListPart::PageDown),
            ] {
                if rect.contains(x, y) {
                    return p;
                }
            }
        }
        let (rect, h) = if self.drop.is_some() {
            (self.list().frame.inset(1, 1, 1, 1), 13)
        } else {
            (self.role_list().inset(2, 2, 2, 2), 34)
        };
        if rect.contains(x, y) {
            let i = top + ((y - rect.y) / h) as usize;
            if i < bar.total.min(top + bar.page) {
                return ListPart::Row(i);
            }
        }
        ListPart::Frame
    }
    fn list_press(&mut self, part: ListPart) -> Press<Part> {
        let (bar, top) = self.scroll_bar();
        match part {
            ListPart::Up => self.scroll(-1),
            ListPart::Down => self.scroll(1),
            ListPart::PageUp => self.scroll(-(bar.page as i32)),
            ListPart::PageDown => self.scroll(bar.page as i32),
            ListPart::Thumb => return Press::Grab(Part::List(part), top as i32),
            ListPart::Row(i) => {
                if self.drop.is_some() {
                    self.pick(i);
                    self.close_open_list(true);
                } else {
                    self.focus = Part::Roles;
                    self.choose_role(i);
                }
            }
            ListPart::Frame => {}
        }
        Press::Done
    }
}

const ACCELERATION: [[i32; 3]; 4] = [[0, 0, 0], [7, 0, 1], [4, 12, 2], [4, 6, 2]];
fn acceleration_index([_, threshold, level]: [i32; 3]) -> usize {
    match level {
        0 => 0,
        1 => 1,
        _ if threshold > 6 => 2,
        _ => 3,
    }
}
fn move_to(key: Key, old: usize, last: usize, page: usize) -> Option<usize> {
    Some(match key {
        Key::Home => 0,
        Key::End => last,
        Key::Up | Key::Left => old.saturating_sub(1),
        Key::Down | Key::Right => (old + 1).min(last),
        Key::PageUp => old.saturating_sub(page),
        Key::PageDown => (old + page).min(last),
        _ => return None,
    })
}
// A thumb represents a stop, not an instruction to overwrite an off-stop
// value. Returning it to the opening stop restores the exact raw reading.
const XP_DOUBLE: &[u32] = &[900, 830, 760, 700, 640, 580, 500, 400, 300, 200, 100];
const DOUBLE: &[u32] = &[900, 850, 800, 750, 700, 650, 600, 550, 500, 450, 400, 350, 300, 250, 200, 150, 100];
const NINE_X: &[u32] = &[1, 4, 7, 10, 13, 16, 20];
const NT: &[u32] = &[1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20];
const LENGTHS: &[u32] = &[2, 3, 4, 5, 6, 7];

fn nearest(stops: &[u32], value: u32) -> usize {
    stops.iter().enumerate().min_by_key(|(_, n)| n.abs_diff(value)).map_or(0, |(i, _)| i)
}

impl MouseWindow {
    fn slider(&self, p: Part) -> Option<(&'static [u32], u32)> {
        match p {
            Part::DoubleClick => {
                Some((if self.set == Set::WinXp { XP_DOUBLE } else { DOUBLE }, self.edited.double_click.unwrap_or(500)))
            }
            Part::Speed => Some((if self.modern() { NT } else { NINE_X }, self.edited.speed.unwrap_or(10))),
            Part::Length => Some((LENGTHS, self.length)),
            _ => None,
        }
    }
    fn set_stop(&mut self, p: Part, i: usize) {
        let Some((stops, _)) = self.slider(p) else { return };
        let value = |first: Option<u32>| first.filter(|&v| nearest(stops, v) == i).unwrap_or(stops[i]);
        match p {
            Part::DoubleClick => {
                self.edited.double_click = Some(value(self.opened.double_click));
                self.last_click = None;
            }
            Part::Speed => self.edited.speed = Some(value(self.opened.speed)),
            Part::Length => {
                self.length = value(self.opened.trails.filter(|&v| v > 1));
                self.edited.trails = Some(self.length);
            }
            _ => {}
        }
    }

    fn slide_to(&mut self, part: Part, x: i32) {
        if let Some((stops, _)) = self.slider(part)
            && self.enabled(part)
            && let Some(r) = self.rect(part)
        {
            let span = r.w - 27;
            let i = ((x - r.x - 13).clamp(0, span) * (stops.len() as i32 - 1) + span / 2) / span;
            self.set_stop(part, i as usize);
        }
    }
    fn point(&self, part: Part, r: Rect) -> i32 {
        let (stops, n) = self.slider(part).unwrap();
        let i = nearest(stops, n) as i32;
        let steps = stops.len() as i32 - 1;
        r.x + 13 + (i * (r.w - 27) + steps / 2) / steps
    }
    fn arrow(&mut self, key: Key) -> bool {
        if !self.enabled(self.focus) {
            return false;
        }
        if let Some((stops, n)) = self.slider(self.focus) {
            if let Some(i) = move_to(key, nearest(stops, n), stops.len() - 1, 2) {
                self.set_stop(self.focus, i);
                return true;
            }
            return false;
        }
        match self.focus {
            Part::Scheme => {
                let i = self.drop.and_then(|s| s.selected).unwrap_or(self.scheme);
                if let Some(j) = move_to(key, i, self.schemes().len() - 1, self.list().rows) {
                    self.pick(j);
                    return true;
                }
            }
            Part::Roles => {
                let bar = self.role_bar();
                if let Some(j) = move_to(key, self.role, bar.total - 1, bar.page) {
                    self.choose_role(j);
                    return true;
                }
            }
            part if matches!(key, Key::Left | Key::Up | Key::Right | Key::Down) => {
                let back = matches!(key, Key::Left | Key::Up);
                let next = match part {
                    Part::Tab(_) => {
                        self.cycle(back, true);
                        return true;
                    }
                    Part::Hand(b) => Part::Hand(!b),
                    Part::Acceleration(i) => Part::Acceleration((i + if back { 3 } else { 1 }) % 4),
                    _ => return false,
                };
                self.focus = next;
                self.activate(next);
                return true;
            }
            _ => {}
        }
        false
    }

    fn shortcut(&self, ch: char) -> Option<Part> {
        use Part::*;
        if self.set == Set::WinXp && self.page != Page::Pointers {
            return match (self.page, ch.to_ascii_lowercase()) {
                (_, 'a') => Some(Apply),
                (Page::Buttons, 's') => Some(Swap),
                (Page::Buttons, 'd') => Some(DoubleClick),
                (Page::Motion, 'c') => Some(Speed),
                (Page::Motion, 'e') => Some(Precision),
                (Page::Motion, 'u') => Some(Snap),
                (Page::Motion, 'd') => Some(Trails),
                _ => None,
            };
        }
        let nt = self.modern();
        match (self.page, ch.to_ascii_lowercase()) {
            (_, 'a') => Some(Apply),
            (Page::Buttons, 'r') => Some(Hand(false)),
            (Page::Buttons, 'l') => Some(Hand(true)),
            (Page::Buttons, 'b') if !nt => Some(Hand(self.edited.swapped.unwrap_or(false))),
            (Page::Buttons, 'd') if !nt => Some(DoubleClick),
            (Page::Buttons, 'p') if nt => Some(DoubleClick),
            (Page::Pointers, 's') => Some(Scheme),
            (Page::Pointers, 'c') if nt => Some(Roles),
            (Page::Pointers, 'e') if nt => Some(Shadow),
            (Page::Motion, 's') => Some(Speed),
            (Page::Motion, 'o' | 't') if !nt => Some(Trails),
            (Page::Motion, 'd') if nt => Some(Snap),
            (Page::Motion, c) if nt => "nlmh".find(c).map(Acceleration),
            _ => None,
        }
    }
}

impl Form for MouseWindow {
    type Part = Part;
    fn title(&self) -> &str {
        "Mouse Properties"
    }
    fn size(&self) -> (i32, i32) {
        SIZE
    }
    fn layout(&mut self, fonts: &Fonts) {
        let mut x = 11;
        self.tabs.clear();
        for page in PAGES {
            let w = self.font(fonts).measure(page.title(self.set)) + 12;
            self.tabs.push((page, Rect::new(x, 31, w, 18)));
            x += w;
        }
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        self.draw(fb, theme, fonts);
    }
    fn drop_rect(&self) -> Option<Rect> {
        self.drop.map(|_| self.list().frame)
    }
    fn paint_drop(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        if let Some(drop) = self.drop {
            self.draw_list(fb, theme, self.font(fonts), drop);
        }
    }
    fn set_screen(&mut self, x: i32, y: i32) {
        self.screen = (x, y);
    }
    fn list_is_open(&self) -> bool {
        self.drop.is_some()
    }
    fn close_open_list(&mut self, take: bool) {
        if let Some(drop) = self.drop.take()
            && take
            && let Some(i) = drop.selected
        {
            self.scheme = i;
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if let Some(r) = self.drop_rect() {
            return r.contains(x, y).then(|| Part::List(self.on_list(x, y)));
        }
        for part in [Part::TitleClose, Part::TitleHelp] {
            if self.rect(part)?.contains(x, y) {
                return Some(part);
            }
        }
        for &(p, _) in &self.tabs {
            if self.rect(Part::Tab(p))?.contains(x, y) {
                return Some(Part::Tab(p));
            }
        }
        if self.page == Page::Pointers && self.role_list().contains(x, y) {
            return Some(Part::List(self.on_list(x, y)));
        }
        self.controls().into_iter().find(|(_, r)| r.contains(x, y)).map(|(part, _)| part)
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        match part {
            Part::TitleHelp => Some(dialog::title_button_rects(SIZE.0).0),
            Part::TitleClose => Some(dialog::title_button_rects(SIZE.0).1),
            Part::Tab(p) => self
                .tabs
                .iter()
                .find(|(page, _)| *page == p)
                .map(|&(_, r)| if p == self.page { r.inset(-2, -2, -2, 0) } else { r }),
            _ => self.controls().into_iter().find(|(p, _)| *p == part).map(|(_, r)| r),
        }
    }
    fn enabled(&self, part: Part) -> bool {
        use Part::*;
        match part {
            Apply => self.changed(),
            Hand(_) | Swap => self.edited.swapped.is_some(),
            DoubleClick | Test => self.edited.double_click.is_some(),
            Speed => self.edited.speed.is_some(),
            Length => self.edited.trails.is_some_and(|n| n > 1),
            Trails => self.edited.trails.is_some(),
            Precision => self.edited.acceleration.is_some(),
            Acceleration(i) => i < 4 && self.edited.acceleration.is_some(),
            Shadow => self.edited.shadow.is_some(),
            Snap => self.edited.snap.is_some(),
            Scheme => self.pointers_enabled && !self.schemes().is_empty(),
            _ => true,
        }
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, p: Part) {
        self.focus = p;
    }
    fn tab_stops(&self) -> Vec<Part> {
        std::iter::once(Part::Tab(self.page))
            .chain(self.controls().into_iter().map(|(p, _)| p).filter(|&p| self.is_stop(p)))
            .collect()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.held = part;
    }
    fn show_keys(&mut self) {
        self.keys = true;
    }
    fn enter(&self) -> Part {
        match self.focus {
            Part::Cancel | Part::Apply if self.enabled(self.focus) => self.focus,
            _ => Part::Ok,
        }
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }
    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if key == Key::Tab && mods.ctrl && self.drop.is_none() {
            self.cycle(mods.shift, false);
        } else if self.focus == Part::Scheme && key == Key::F4 {
            self.toggle_list();
        } else if !self.arrow(key) {
            return None;
        }
        Some(Vec::new())
    }
    fn alt_key(&mut self, key: Key) -> bool {
        if self.focus == Part::Scheme && matches!(key, Key::Up | Key::Down) {
            self.toggle_list();
            return true;
        }
        false
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Scheme && self.enabled(self.focus) && !ch.is_control() {
            let names = self.schemes();
            let current = self.drop.and_then(|s| s.selected).unwrap_or(self.scheme);
            if let Some(i) = (1..=names.len())
                .map(|step| (step + current) % names.len())
                .find(|&i| names[i].starts_with(|c: char| c.eq_ignore_ascii_case(&ch)))
            {
                self.pick(i);
            }
        }
        Vec::new()
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        if let Some(part) = self.shortcut(ch)
            && self.enabled(part)
        {
            self.focus = part;
            if part != Part::Scheme {
                return self.activate(part);
            }
        }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        self.activate(self.focus)
    }
    fn hot_area(&self, x: i32, y: i32) -> Option<Rect> {
        if self.set != Set::WinXp {
            return None;
        }
        self.hit(x, y).and_then(|p| self.rect(p))
    }
    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        if self.drop.is_some() {
            if let Some(Part::List(p)) = part {
                return self.list_press(p);
            }
            self.close_open_list(false);
            return Press::Done;
        }
        let Some(p) = part.filter(|&p| self.enabled(p)) else { return Press::Nothing };
        if p != Part::Test {
            self.last_click = None;
        }
        match p {
            Part::List(p) => return self.list_press(p),
            Part::Tab(page) => {
                self.select(page);
                self.focus = p;
            }
            Part::Scheme => self.toggle_list(),
            Part::Test => self.test_at(Instant::now(), x, y),
            p if self.slider(p).is_some() => {
                self.focus = p;
                let r = self.rect(p).unwrap();
                let delta = x - self.point(p, r);
                if delta.abs() > 5 {
                    self.slide_to(p, x);
                }
                return Press::Grab(p, if delta.abs() > 5 { 0 } else { delta });
            }
            _ => {
                if !matches!(p, Part::TitleClose | Part::TitleHelp) {
                    self.focus = p;
                }
                return Press::Hold(p);
            }
        }
        Press::Done
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        self.activate(part)
    }
    fn hover(&mut self, x: i32, y: i32) -> bool {
        if let Some(Shown { selected, .. }) = self.drop
            && let Some(Part::List(ListPart::Row(i))) = self.hit(x, y)
            && selected != Some(i)
        {
            self.pick(i);
            return true;
        }
        false
    }
    fn drag(&mut self, part: Part, grab_y: i32, grab: i32, x: i32, y: i32) -> bool {
        if part == Part::List(ListPart::Thumb) {
            let (bar, _) = self.scroll_bar();
            self.set_top(bar.dragged(grab, y - grab_y));
        } else {
            self.slide_to(part, x - grab);
        }
        true
    }
    fn wheel(&mut self, n: i32) {
        if self.drop.is_some() || self.focus == Part::Roles {
            self.scroll(-n * 3);
        } else if n != 0 && (self.focus == Part::Scheme || self.slider(self.focus).is_some()) {
            self.arrow(if n > 0 { Key::Up } else { Key::Down });
        }
    }
    fn set_active(&mut self, active: bool) {
        if !active {
            self.drop = None;
            self.last_click = None;
        }
    }
}
