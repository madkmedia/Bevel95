//! Adapts the shared Windows menu tracker to Hearts' menu bar and status line.

use super::Game;
use super::run;
use bevel_core::hearts::form::{HeartsWindow, Part};
use bevel_core::hearts::menu::{self, MENUS};
use bevel_winkit::kit;
use bevel_winkit::menu as native;

pub use bevel_core::hearts::menu::Command;

pub(super) fn bar(first: usize) {
    let tracker = native::MenuBar {
        count: MENUS.len(),
        title_rect: HeartsWindow::title_rect,
        menu: |form, title| (form.era, form.menu(title)),
        show_menu: |form, title| form.show_menu(title),
        back_to_bar: |form, title| form.back_to_bar(title),
        reached_by_keyboard: HeartsWindow::reached_by_keyboard,
        selection: Some(|form, title, row| {
            if let Some(i) = row
                && let Some(cmd) = menu::command_at(title, i)
            {
                form.status = cmd.status().to_string();
            }
        }),
    };
    let choice = native::track_bar::<Game>(first, tracker);
    // the native popup is gone: the bar's open state clears, or every key
    // afterwards looks like it belongs to a menu that no longer exists
    kit::update::<Game>(|game| game.form.menu_closed());
    if let Some(choice) = choice
        && let Some(command) = menu::command_at(choice.title, choice.row)
    {
        run(command, choice.keyboard);
    }
}

pub(super) fn system(at_pointer: bool, keyboard: bool) {
    native::track_window::<Game>(Part::Icon, |form| form.era, at_pointer, keyboard);
}
