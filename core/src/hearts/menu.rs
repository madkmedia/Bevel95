//! Hearts' Game and Help menus, exactly as the original's HEARTSMENU
//! resource names them (decoded from mshearts.exe at offset 123648):
//! Game: Options..., Sound, Score..., separator, Exit; Help: Help Topics,
//! separator, Quote..., About Hearts. F2 deals a new game through the
//! HEARTSACCEL resource, not through the menu.

use crate::fb::Rect;
use crate::kit::{Key, Mods};
use crate::paint::{Mark, Menu, MenuEntry};
use crate::text::Fonts;
use crate::window::{self, TitleLook};

pub const MENUS: [&str; 2] = ["&Game", "&Help"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewGame,
    Options,
    Sound,
    Score,
    Exit,
    HelpTopics,
    Quote,
    About,
}

impl Command {
    /// The text at the left of the status bar while this entry is highlighted.
    pub fn status(self) -> &'static str {
        match self {
            Self::NewGame => "Press F2 to begin with current players.",
            Self::Options => "Change Hearts options",
            Self::Sound => "Turn the card sounds on or off",
            Self::Score => "Show the score sheet",
            Self::Exit => "Exit Hearts",
            Self::HelpTopics => "Index of Hearts help topics",
            Self::Quote => "A quotation from Shakespeare",
            Self::About => "About Microsoft Hearts",
        }
    }

    fn label(self) -> &'static str {
        match self {
            // The networked game's own item, inserted at the top of the
            // Game menu at run time (the resource lacks it): "New Game"
            // with its F2 shortcut in line with the others, enabled here
            // because Bevel95 ships the networking components the
            // original gated it on.
            Self::NewGame => "&New Game\t F2",
            Self::Options => "&Options...\t F7",
            Self::Sound => "&Sound\t F8",
            Self::Score => "S&core...\t F9",
            Self::Exit => "E&xit",
            Self::HelpTopics => "&Help Topics",
            Self::Quote => "&Quote...",
            Self::About => "&About Hearts",
        }
    }
}

use Command::*;

const GAME: &[Option<Command>] =
    &[Some(NewGame), None, Some(Options), Some(Sound), Some(Score), None, Some(Exit)];
const HELP: &[Option<Command>] = &[Some(HelpTopics), None, Some(Quote), Some(About)];

fn entries(menu: usize) -> &'static [Option<Command>] {
    match menu {
        0 => GAME,
        1 => HELP,
        _ => &[],
    }
}

pub fn command_at(menu: usize, row: usize) -> Option<Command> {
    entries(menu).get(row).copied().flatten()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// The menu bar consumed the key (for example Left selected the previous title).
    Handled,
    Open(usize),
    Run(Command),
    SystemMenu,
}

/// The two titles belong to the game window; the open popup is tracked by the host.
#[derive(Clone, Debug, Default)]
pub struct MenuBar {
    titles: Vec<Rect>,
    hot: Option<usize>,
    chosen: Option<usize>,
    open: bool,
    keyboard: bool,
    keys: bool,
}

impl MenuBar {
    /// Hearts' frame is fixed-size; the caller translates the shared menu
    /// metrics by whatever offset its caption uses.
    pub fn layout(&mut self, fonts: &Fonts, dx: i32, dy: i32) {
        self.titles = window::menu_bar_layout(fonts, &MENUS);
        for r in &mut self.titles {
            r.x += dx;
            r.y += dy;
        }
    }

    pub fn title_rect(&self, menu: usize) -> Option<Rect> {
        self.titles.get(menu).copied()
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.titles.iter().position(|r| r.contains(x, y))
    }

    pub fn looks(&self) -> [TitleLook; 2] {
        std::array::from_fn(|i| match (self.chosen, self.hot) {
            (Some(chosen), _) if chosen == i => TitleLook::Chosen,
            (None, Some(hot)) if hot == i => TitleLook::Hot,
            _ => TitleLook::Plain,
        })
    }

    pub fn show_keys(&self) -> bool {
        !self.keyboard
    }

    pub fn menu(&self, index: usize, sound_on: bool) -> Menu {
        let entries = entries(index)
            .iter()
            .map(|entry| match entry {
                Some(cmd) => MenuEntry {
                    // the Sound item carries a checkmark while sound is on,
                    // the way the resource's checked state draws
                    mark: (*cmd == Sound && sound_on).then_some(Mark::Check),
                    ..MenuEntry::item(cmd.label(), None)
                },
                None => MenuEntry::separator(),
            })
            .collect();
        let mut menu = Menu::new(entries);
        menu.show_keys = !self.keyboard;
        if self.keyboard && !menu.entries.is_empty() {
            menu.hover = Some(0);
        }
        menu
    }

    pub fn hover(&mut self, x: i32, y: i32) -> bool {
        let hot = self.hit(x, y);
        std::mem::replace(&mut self.hot, hot) != hot
    }

    pub fn pointer_left(&mut self) -> bool {
        self.hot.take().is_some()
    }

    pub fn leave(&mut self) {
        self.chosen = None;
        self.open = false;
        self.keyboard = false;
        self.keys = false;
    }

    pub fn show_menu(&mut self, menu: Option<usize>) {
        if let Some(i) = menu {
            self.chosen = Some(i);
            self.open = true;
        } else {
            self.leave();
        }
    }

    /// Escape from a popup returns keyboard control to its title without reopening it.
    pub fn back_to_bar(&mut self, menu: usize) {
        self.chosen = Some(menu);
        self.open = false;
        self.keyboard = true;
        self.keys = true;
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.keyboard = keyboard;
        self.keys |= keyboard;
    }

    pub fn press(&mut self, menu: usize) -> Option<MenuAction> {
        self.leave();
        (menu < MENUS.len()).then_some(MenuAction::Open(menu))
    }

    pub fn menu_key(&mut self) {
        if self.chosen.is_some() {
            self.leave();
        } else {
            self.back_to_bar(0);
        }
    }

    /// The OS turns Alt's release into the menu-key event.
    pub fn alt_key(&mut self, key: Key) -> bool {
        if key == Key::Modifier {
            self.keys = true;
        }
        false
    }

    fn open_by_keyboard(&mut self, menu: usize) -> MenuAction {
        self.reached_by_keyboard(true);
        MenuAction::Open(menu)
    }

    pub fn access(&mut self, ch: char) -> Option<MenuAction> {
        match ch.to_ascii_lowercase() {
            'g' => Some(self.open_by_keyboard(0)),
            'h' => Some(self.open_by_keyboard(1)),
            ' ' => Some(MenuAction::SystemMenu),
            _ => None,
        }
    }

    pub fn typed(&mut self, ch: char) -> Option<MenuAction> {
        if self.chosen.is_some() && !self.open && ch.is_ascii_alphabetic() {
            self.access(ch)
        } else {
            None
        }
    }

    pub fn key(&mut self, key: Key, _mods: Mods) -> Option<MenuAction> {
        if self.open {
            return Some(MenuAction::Handled);
        }
        if let Some(i) = self.chosen {
            match key {
                Key::Left | Key::Right => self.chosen = Some((i + 1) % MENUS.len()),
                Key::Up | Key::Down | Key::Enter => return Some(self.open_by_keyboard(i)),
                Key::Modifier => {}
                Key::Other(vk) if (u16::from(b'A')..=u16::from(b'Z')).contains(&vk) => {}
                _ => self.leave(),
            }
            return Some(MenuAction::Handled);
        }
        if key != Key::Modifier {
            self.keys = false;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_match_the_originals_resource() {
        let bar = MenuBar::default();
        // the networked game's F2 item leads the menu (inserted at run
        // time, enabled here)
        assert_eq!(command_at(0, 0), Some(NewGame));
        assert_eq!(command_at(0, 1), None);
        assert_eq!(command_at(0, 2), Some(Options));
        assert_eq!(command_at(0, 3), Some(Sound));
        assert_eq!(command_at(0, 4), Some(Score));
        assert_eq!(command_at(0, 5), None);
        assert_eq!(command_at(0, 6), Some(Exit));
        assert_eq!(command_at(1, 0), Some(HelpTopics));
        assert_eq!(command_at(1, 1), None);
        assert_eq!(command_at(1, 2), Some(Quote));
        assert_eq!(command_at(1, 3), Some(About));
        // the labels carry the shortcuts as the resource writes them
        let menu = bar.menu(0, true);
        assert_eq!(menu.entries[0].label, "&New Game\t F2");
        assert_eq!(menu.entries[2].label, "&Options...\t F7");
        assert_eq!(menu.entries[3].label, "&Sound\t F8");
        // Sound carries a checkmark while sound is on, none while off
        assert!(bar.menu(0, true).entries[3].mark.is_some());
        assert!(bar.menu(0, false).entries[3].mark.is_none());
    }
}
