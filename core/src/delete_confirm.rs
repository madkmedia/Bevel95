//! The question before the desktop deletes: each look's own "Confirm File Delete", "Confirm
//! Folder Delete" and "Confirm Multiple File Delete" windows (Explorer's, in Windows 95, 98 and
//! 2000 alike apart from the colors, fonts and pictures), measured on the Reference PCs
//! (`private/reference/refs/vm/<era>-truecolor-item-confirm-*`, numbers in docs/theme-spec.md, "Confirming a
//! delete"). Today's Windows asks nothing when a file goes to the Recycle Bin, so Bevel95 asks
//! itself; only after Yes does the platform hand the files to Windows' file machinery.
//!
//! Three window layouts, as Explorer had three dialog templates: one item (a file or a
//! shortcut, and emptying a Recycle Bin that holds one item), a folder (taller, its text 5
//! pixels further left), several items (its line lower, its buttons wider). Yes has the focus
//! and is the default; No, Esc and the title bar's X answer no.

use crate::art::{self, Look};
use crate::dialog;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, ButtonLook, Frame, TitleButton};

/// What is about to be deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// One file or shortcut to the Recycle Bin (its name as the desktop shows it).
    File(String),
    /// One folder to the Recycle Bin.
    Folder(String),
    /// Several items to the Recycle Bin.
    Several(usize),
    /// Emptying a Recycle Bin that holds this one item: deleted for good.
    EmptyOne(String),
    /// Emptying a Recycle Bin that holds this many items.
    EmptySeveral(usize),
    /// Delete on one of Quick Launch's built-in icons (its name): it only leaves the band, and
    /// comes back when Quick Launch is switched off and on again. Windows 98 asked its Confirm File
    /// Delete here (its Show Desktop was a file in the Quick Launch folder), so this is that window,
    /// with Bevel95's own words (PROVISIONAL).
    RemoveFromBand(String),
    /// A size between whole numbers chosen in the bar's Size menu or Quick Search: it is on
    /// already; Yes keeps it, No goes back. The one-item window with the look's warning picture
    /// and Bevel95's own words (PROVISIONAL).
    KeepSize,
    /// Internet Explorer's question when a page calls window.close() on a window the person opened
    /// (`core::web`): its words from IE 4's shdocvw.dll and IE 5's shdoclc.dll (the same in both,
    /// two paragraphs there, one here), in this window with the look's warning picture
    /// (PROVISIONAL: IE's own message box was not captured).
    CloseWindow,
    /// Outlook Express's question before messages are deleted for good (Deleted Items' Empty Folder, a
    /// Delete there): MSIMNUI.DLL's string 4471 (`msg-empty-deleted-items-2`), in this window with the
    /// look's warning picture (98's showed its question picture: PROVISIONAL).
    MailForever,
    /// Delete on one of Bevel95's own desktop icons (its name: My Computer, the Recycle Bin, ...):
    /// it is only taken off the desktop (GitHub issue 18, the owner's choice of 2026-12-02). The
    /// one-item window with the look's warning picture and Bevel95's own words (PROVISIONAL); the
    /// second: where they are put back (`desktop_icons::put_back_place`).
    TakeOff(String, &'static str),
    /// The same for several of Bevel95's own icons at once.
    TakeOffSeveral(usize, &'static str),
}

impl Question {
    pub fn title(&self) -> &'static str {
        match self {
            Question::File(_) | Question::EmptyOne(_) | Question::RemoveFromBand(_) => "Confirm File Delete",
            Question::Folder(_) => "Confirm Folder Delete",
            Question::Several(_) | Question::EmptySeveral(_) => "Confirm Multiple File Delete",
            Question::KeepSize | Question::TakeOff(..) | Question::TakeOffSeveral(..) => crate::about::NAME,
            Question::CloseWindow => "Microsoft Internet Explorer",
            Question::MailForever => "Outlook Express",
        }
    }

    /// The question, word for word as the Reference PCs asked it.
    pub fn text(&self) -> String {
        match self {
            Question::File(name) => format!("Are you sure you want to send '{name}' to the Recycle Bin?"),
            Question::Folder(name) => {
                format!(
                    "Are you sure you want to remove the folder '{name}' and move all its contents to the Recycle Bin?"
                )
            }
            Question::Several(n) => format!("Are you sure you want to send these {n} items to the Recycle Bin?"),
            Question::EmptyOne(name) => format!("Are you sure you want to delete '{name}'?"),
            Question::EmptySeveral(n) => format!("Are you sure you want to delete these {n} items?"),
            Question::RemoveFromBand(name) => format!("Are you sure you want to remove '{name}' from Quick Launch?"),
            Question::KeepSize => {
                "A size between whole numbers is not as sharp as a whole size. Do you want to keep this size?".into()
            }
            Question::CloseWindow => "The Web page you are viewing is trying to close the window. Do you want to close this window?".into(),
            Question::MailForever => "Are you sure you wish to permanently delete these message(s)?".into(),
            Question::TakeOff(name, place) => format!("Take '{name}' off the desktop? Nothing is deleted. You can put it back in {place}."),
            Question::TakeOffSeveral(n, place) => {
                format!("Take these {n} icons off the desktop? Nothing is deleted. You can put them back in {place}.")
            }
        }
    }

    /// Whether the question sends to the Recycle Bin (its picture under the XP style is the
    /// Recycle Bin as it is: `ConfirmWindow::bin_full`).
    pub fn to_bin(&self) -> bool {
        matches!(self.picture(), Some(0..=2))
    }

    /// Which of the four pictures (`icons.rgb`, left to right): to the Recycle Bin a file, a
    /// folder, several; deleted for good. None: the look's warning picture (`icons::WARNING`).
    fn picture(&self) -> Option<usize> {
        match self {
            Question::File(_) | Question::RemoveFromBand(_) => Some(0),
            Question::Folder(_) => Some(1),
            Question::Several(_) => Some(2),
            Question::EmptyOne(_) | Question::EmptySeveral(_) => Some(3),
            Question::KeepSize | Question::CloseWindow | Question::MailForever | Question::TakeOff(..) | Question::TakeOffSeveral(..) => None,
        }
    }

    fn layout(&self) -> &'static Layout {
        match self {
            Question::File(_)
            | Question::EmptyOne(_)
            | Question::RemoveFromBand(_)
            | Question::KeepSize
            | Question::CloseWindow
            | Question::MailForever
            | Question::TakeOff(..)
            | Question::TakeOffSeveral(..) => &ONE,
            Question::Folder(_) => &FOLDER,
            Question::Several(_) | Question::EmptySeveral(_) => &SEVERAL,
        }
    }
}

/// One of Explorer's three dialog templates, in window pixels (frame included).
struct Layout {
    size: (i32, i32),
    /// The text's first line (its 13-pixel row) and where lines wrap.
    text: (i32, i32),
    text_right: i32,
    yes: Rect,
    no: Rect,
}

const ICON_AT: (i32, i32) = (18, 38);
const ONE: Layout = Layout {
    size: (419, 133),
    text: (65, 38),
    text_right: 400,
    yes: Rect::new(239, 96, 80, 23),
    no: Rect::new(326, 96, 80, 23),
};
const FOLDER: Layout = Layout {
    size: (419, 152),
    text: (60, 38),
    text_right: 400,
    yes: Rect::new(239, 115, 80, 23),
    no: Rect::new(326, 115, 80, 23),
};
const SEVERAL: Layout = Layout {
    size: (419, 135),
    text: (65, 45),
    text_right: 400,
    yes: Rect::new(224, 96, 87, 23),
    no: Rect::new(318, 96, 87, 23),
};

const ICONS_95: &[u8] = art::bytes("confirm/delete-icons", Look::Win95);
const ICONS_98: &[u8] = art::bytes("confirm/delete-icons", Look::Win98);
const ICONS_2000: &[u8] = art::bytes("confirm/delete-icons", Look::Win2000);
const XP_FOR_GOOD: art::Pic = art::pic_exactly::<{ 32 * 32 * 4 }>("xp/confirm-delete-for-good", Look::WinXp);

/// XP's picture `k` (XP SP3's Confirm File Delete, Confirm Folder Delete and Confirm Multiple File
/// Delete, 2026-12-08): what goes to the Recycle Bin shows the Recycle Bin as it is, full or empty;
/// what is deleted for good shell32's 161.
fn xp_picture(k: usize, bin_full: bool) -> Icon {
    use crate::xp_icons::{XpIcon, icon};
    match k {
        3 => crate::luna::icon_of(XP_FOR_GOOD, 32),
        _ => icon(if bin_full { XpIcon::RecycleFull } else { XpIcon::RecycleEmpty }, 32),
    }
}

/// Picture `k` of the look's four (cut from the Reference PCs over the dialog's face color).
fn picture(era: Era, k: usize) -> Icon {
    let bytes = match era {
        Era::Win95 => ICONS_95,
        Era::Win98 => ICONS_98,
        Era::Win2000 => ICONS_2000,
    };
    let mut pixels = Vec::with_capacity(32 * 32);
    for y in 0..32 {
        for x in 0..32 {
            let i = (y * 128 + k * 32 + x) * 3;
            pixels
                .push(0xFF00_0000 | u32::from(bytes[i]) << 16 | u32::from(bytes[i + 1]) << 8 | u32::from(bytes[i + 2]));
        }
    }
    Icon { width: 32, height: 32, pixels }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Yes,
    No,
    Close,
}

/// The window: the question, Yes and No.
pub struct ConfirmWindow {
    pub era: Era,
    pub question: Question,
    /// Whether the Recycle Bin holds anything, for XP's picture (`Question::to_bin`).
    pub bin_full: bool,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    /// How much taller than its template the box is (`layout`): 0 unless the question's lines would
    /// reach its buttons (a very long name), then the buttons and the bottom move down by that much
    /// so no line is cut or covered (2026-12-09).
    taller: i32,
}

/// The gap kept between the question's last line and the buttons when the box grows.
const ABOVE_BUTTONS: i32 = 6;

impl ConfirmWindow {
    /// `by_keyboard`: opened by a key (Del), so Windows 2000 underlines the access keys from the
    /// start (95 and 98 always did).
    pub fn new(era: Era, question: Question, by_keyboard: bool) -> ConfirmWindow {
        ConfirmWindow {
            era,
            question,
            bin_full: false,
            focus: Part::Yes,
            pressed: None,
            active: true,
            keys: era.always_shows_keys() || by_keyboard,
            taller: 0,
        }
    }
}

impl Form for ConfirmWindow {
    type Part = Part;

    fn title(&self) -> &str {
        self.question.title()
    }
    fn size(&self) -> (i32, i32) {
        let (w, h) = self.question.layout().size;
        (w, h + self.taller)
    }
    fn layout(&mut self, fonts: &Fonts) {
        // The template's size as measured; taller only when the lines would reach the buttons.
        let l = self.question.layout();
        let lines = dialog::wrap(fonts.regular, &self.question.text(), l.text_right - l.text.0).len() as i32;
        self.taller = (l.text.1 + 13 * lines + ABOVE_BUTTONS - l.yes.y).max(0);
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let l = self.question.layout();
        let close = ButtonLook {
            button: TitleButton::Close,
            rect: window::title_button_rect(l.size.0, TitleButton::Close),
            pressed: self.pressed == Some(Part::Close),
            enabled: true,
        };
        window::paint_frame(
            fb,
            theme,
            fonts,
            &Frame { era: self.era, title: self.title(), active: self.active, icon: None, buttons: &[close] },
        );
        match self.question.picture() {
            Some(k) if theme.colors.luna => fb.draw_icon(&xp_picture(k, self.bin_full), ICON_AT.0, ICON_AT.1),
            Some(k) => crate::colors16::draw_picture(fb, theme, &picture(self.era, k), ICON_AT.0, ICON_AT.1),
            // XP's own warning under the XP style (luna_controls::draw_warning).
            None => crate::luna_controls::draw_warning(fb, theme, ICON_AT.0, ICON_AT.1),
        }
        let font = fonts.regular;
        for (n, line) in dialog::wrap(font, &self.question.text(), l.text_right - l.text.0).iter().enumerate() {
            font.draw(fb, l.text.0, l.text.1 + 13 * n as i32, line, theme.colors.text);
        }
        for (part, label) in [(Part::Yes, "&Yes"), (Part::No, "&No")] {
            let focused = self.focus == part;
            dialog::push_button(
                fb,
                theme,
                font,
                self.rect(part).unwrap_or_default(),
                label,
                focused,
                self.pressed == Some(part),
                self.active && self.keys && focused,
                true,
                self.keys,
            );
        }
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        let l = self.question.layout();
        let down = |r: Rect| Rect::new(r.x, r.y + self.taller, r.w, r.h);
        Some(match part {
            Part::Yes => down(l.yes),
            Part::No => down(l.no),
            Part::Close => window::title_button_rect(l.size.0, TitleButton::Close),
        })
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Yes, Part::No, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }
    fn enabled(&self, _: Part) -> bool {
        true
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        if part != Part::Close {
            self.focus = part;
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Yes, Part::No]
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
        self.focus
    }
    fn escape(&self) -> Part {
        Part::No
    }
    fn key(&mut self, key: Key, _: Mods) -> Option<Vec<Effect<Part>>> {
        // The arrows go from button to button, as in Windows' dialogs.
        if matches!(key, Key::Left | Key::Right | Key::Up | Key::Down) {
            self.focus = if self.focus == Part::Yes { Part::No } else { Part::Yes };
            Some(Vec::new())
        } else {
            None
        }
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match ch.to_ascii_lowercase() {
            'y' => vec![Effect::Activate(Part::Yes)],
            'n' => vec![Effect::Activate(Part::No)],
            _ => Vec::new(),
        }
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        self.access(ch)
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        vec![Effect::Activate(self.focus)]
    }
    fn press(&mut self, part: Option<Part>, _: i32, _: i32) -> Press<Part> {
        let Some(part) = part else { return Press::Nothing };
        self.set_focus(part);
        Press::Hold(part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-09 (the check after Hearts' cut question): the delete questions keep their measured
    /// templates, and a name so long that its lines would reach the buttons (Windows allows 255
    /// characters) makes the box taller instead of cutting or covering a line, in every look.
    #[test]
    fn a_long_name_never_reaches_the_buttons() {
        use crate::text::Font;
        let ms = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let tahoma = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        let spaced: String = std::iter::repeat_n("Wide words", 26).collect::<Vec<_>>().join(" ").chars().take(255).collect();
        let solid: String = "W".repeat(255);
        for (era, font) in [(Era::Win95, &ms), (Era::Win98, &ms), (Era::Win2000, &tahoma)] {
            let fonts = Fonts { regular: font, bold: font };
            for name in ["New Text Document", spaced.as_str(), solid.as_str()] {
                for q in [Question::File(name.into()), Question::Folder(name.into()), Question::EmptyOne(name.into()), Question::RemoveFromBand(name.into())] {
                    let template = q.layout().size;
                    let l = q.layout();
                    let mut w = ConfirmWindow::new(era, q, false);
                    w.layout(&fonts);
                    let lines = dialog::wrap(font, &w.question.text(), l.text_right - l.text.0).len() as i32;
                    let yes = w.rect(Part::Yes).unwrap();
                    assert!(l.text.1 + 13 * lines + ABOVE_BUTTONS <= yes.y, "{era:?}: {lines} lines reach the buttons");
                    assert!(yes.y + yes.h + (l.size.1 - l.yes.y - l.yes.h) <= w.size().1, "the buttons inside the box");
                    if name.len() < 30 {
                        assert_eq!(w.size(), template, "{era:?}: a short name keeps the measured box");
                    } else {
                        assert!(w.size().1 > template.1, "{era:?}: 255 characters did reach the buttons in the template");
                    }
                }
            }
        }
    }

    #[test]
    fn each_question_has_its_windows_title_and_words() {
        let q = Question::File("Test text".into());
        assert_eq!(q.title(), "Confirm File Delete");
        assert_eq!(q.text(), "Are you sure you want to send 'Test text' to the Recycle Bin?");
        assert_eq!(Question::Folder("A".into()).title(), "Confirm Folder Delete");
        assert_eq!(
            Question::Folder("A".into()).text(),
            "Are you sure you want to remove the folder 'A' and move all its contents to the Recycle Bin?"
        );
        assert_eq!(Question::Several(2).title(), "Confirm Multiple File Delete");
        assert_eq!(Question::Several(2).text(), "Are you sure you want to send these 2 items to the Recycle Bin?");
        assert_eq!(Question::EmptyOne("x".into()).title(), "Confirm File Delete");
        assert_eq!(Question::EmptyOne("x".into()).text(), "Are you sure you want to delete 'x'?");
        assert_eq!(Question::EmptySeveral(3).text(), "Are you sure you want to delete these 3 items?");
        // Delete on a Quick Launch icon of Bevel95's own: the one-file window, the icon's name in it.
        let q = Question::RemoveFromBand("Show Desktop".into());
        assert_eq!(q.title(), "Confirm File Delete");
        assert_eq!(q.text(), "Are you sure you want to remove 'Show Desktop' from Quick Launch?");
        assert_eq!(ConfirmWindow::new(Era::Win98, q, false).size(), (419, 133));
        // A size between whole numbers from the bar's Size menu: keep it or go back.
        let q = Question::KeepSize;
        assert_eq!(q.title(), "Bevel95");
        assert_eq!(q.text(), "A size between whole numbers is not as sharp as a whole size. Do you want to keep this size?");
        assert_eq!((q.picture(), ConfirmWindow::new(Era::Win2000, q, false).size()), (None, (419, 133)));
    }

    #[test]
    fn yes_has_the_focus_and_no_is_the_way_out() {
        for era in Era::ALL {
            let mut w = ConfirmWindow::new(era, Question::Several(2), false);
            assert_eq!(w.focus(), Part::Yes, "{era:?}: the Reference PCs opened with Yes focused");
            assert_eq!(w.enter(), Part::Yes);
            assert_eq!(w.escape(), Part::No);
            assert_eq!(w.access('n'), vec![Effect::Activate(Part::No)]);
            assert_eq!(w.access('Y'), vec![Effect::Activate(Part::Yes)]);
            w.key(Key::Right, Mods::default());
            assert_eq!(w.enter(), Part::No);
            assert_eq!(w.keys, era != Era::Win2000, "2000 underlines once a key was used");
        }
    }

    #[test]
    fn the_three_layouts_are_the_reference_pcs() {
        let size = |q: Question| ConfirmWindow::new(Era::Win98, q, true).size();
        assert_eq!(size(Question::File("a".into())), (419, 133));
        assert_eq!(size(Question::Folder("a".into())), (419, 152));
        assert_eq!(size(Question::EmptySeveral(4)), (419, 135));
        let w = ConfirmWindow::new(Era::Win95, Question::Several(2), true);
        assert_eq!(w.rect(Part::No), Some(Rect::new(318, 96, 87, 23)));
        assert_eq!(w.hit(320, 100), Some(Part::No));
        for era in Era::ALL {
            for k in 0..4 {
                assert_eq!(picture(era, k).pixels.len(), 32 * 32);
            }
        }
        assert_eq!(ICONS_95.len(), 128 * 32 * 3);
    }
}
