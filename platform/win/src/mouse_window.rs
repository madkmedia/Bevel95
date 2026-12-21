//! Mouse Properties is a regular window. Only the selected pointer artwork
//! and its sizing belong to Bevel95. Windows owns every other setting.
use std::cell::Cell;

use bevel_core::config::MouseChoices;
use bevel_core::mouse::{MouseWindow, Part};
use bevel_core::system_pointers::{self as sp, Set};

use crate::bar::{self, with_app};
use crate::kit::{self, Hosted};
use crate::{mouse_system, pointers};
use windows_sys::Win32::Foundation::HWND;

thread_local! {
    static CHOICES: Cell<MouseChoices> = Cell::new(MouseChoices::default());
}

pub fn load_choices(choices: MouseChoices) {
    CHOICES.set(choices);
}

pub fn native_size() -> bool {
    CHOICES.get().native
}

pub fn set_native_size(native: bool) {
    let mut choices = CHOICES.get();
    if choices.native != native && bar::try_save_setting(MouseChoices::SIZE_KEY, if native { "yes" } else { "no" }) {
        choices.native = native;
        CHOICES.set(choices);
    }
}

pub fn selection(set: Set, quarters: i32, sharp: bool) -> bevel_core::pointer_rule::Look {
    let choices = CHOICES.get();
    sp::selected(set, quarters, sharp, choices.scheme(set), choices.native)
}

fn current() -> Option<Set> {
    let set = with_app(|app| sp::set_for(app.era, app.bar_style))?;
    (!sp::schemes(set).is_empty()).then_some(set)
}

fn enabled() -> bool {
    sp::decide(pointers::setting(), pointers::facts()).is_on()
}

struct MouseHost {
    form: MouseWindow,
    applying: bool,
    settings: Option<HWND>,
}

/// Settings normally stays above ordinary windows. While it has opened
/// Mouse Properties, let either window come forward without losing edits.
fn settings_order(hwnd: HWND, restore: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    if Some(hwnd) != kit::hwnd::<crate::properties_window::SheetHost<true>>() {
        return false;
    }
    let place = if restore { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: only our own Settings window. Its position and size stay as they were.
    if unsafe { SetWindowPos(hwnd, place, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) } == 0 {
        crate::log::log_win32("Mouse Properties: ordering Settings");
        return false;
    }
    true
}

impl Hosted for MouseHost {
    type F = MouseWindow;

    fn form(&self) -> &MouseWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut MouseWindow {
        &mut self.form
    }

    fn activate(part: Part) {
        match part {
            Part::TitleClose | Part::Cancel => kit::close::<Self>(),
            Part::TitleHelp => crate::window_list::launch("https://support.microsoft.com/windows"),
            Part::Ok | Part::Apply => apply(part == Part::Ok),
            _ => {}
        }
    }

    fn request_close() {
        kit::close::<Self>();
    }

    fn closed(&mut self) {
        if let Some(settings) = self.settings {
            settings_order(settings, true);
        }
    }
}

pub fn open() {
    if crate::welcome_window::in_the_way() {
        return;
    }
    let Some(set) = current() else { return };
    let settings = kit::hwnd::<crate::properties_window::SheetHost<true>>().filter(|&hwnd| settings_order(hwnd, false));
    if let Some(window) = kit::hwnd::<MouseHost>() {
        kit::with::<MouseHost, _>(|host| host.settings = settings);
        crate::util::take_focus(window);
        return;
    }
    let values = mouse_system::read();
    let scheme = CHOICES.get().scheme(set);
    let Some(mut form) = with_app(|app| MouseWindow::new(set, values, scheme, &app.fonts())) else {
        if let Some(hwnd) = settings {
            settings_order(hwnd, true);
        }
        return;
    };
    form.pointers_enabled = enabled();
    let place = |w, h| {
        with_app(|app| {
            let margin = app.scale.len(44);
            let x = (app.monitor.left + margin).min(app.monitor.right - w).max(app.monitor.left);
            let y = (app.monitor.top + margin).min(app.bar_top_on_screen() - h).max(app.monitor.top);
            (x, y)
        }).unwrap_or((0, 0))
    };
    if kit::open_window(MouseHost { form, applying: false, settings }, place).is_none() {
        if let Some(hwnd) = settings {
            settings_order(hwnd, true);
        }
        crate::log::log("Mouse Properties could not be opened");
    }
}

/// Only called when the General page has applied its choices. A disabled
/// selector must never commit an earlier, unconfirmed scheme.
pub fn pointer_choice_changed() {
    if kit::hwnd::<MouseHost>().is_some() {
        let on = enabled();
        kit::update::<MouseHost>(|host| {
            host.form.pointers_enabled = on;
            if !on {
                host.form.scheme = host.form.opened_scheme;
            }
        });
    }
}

/// Do not let a pending choice from one Windows carry over into another.
pub fn look_changed() {
    let Some(old) = kit::with::<MouseHost, _>(|h| h.form.set) else { return };
    if Some(old) != current() {
        kit::close::<MouseHost>();
    } else if let Some(hwnd) = kit::hwnd::<MouseHost>() {
        let mut rect = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: query our own window into a local rectangle.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rect) };
        kit::retheme::<MouseHost>(|w, h| {
            with_app(|app| {
                let x = rect.left.min(app.monitor.right - w).max(app.monitor.left);
                let y = rect.top.min(app.bar_top_on_screen() - h).max(app.monitor.top);
                (x, y)
            }).unwrap_or((rect.left, rect.top))
        });
    }
}

fn apply(close: bool) {
    let Some(hwnd) = kit::hwnd::<MouseHost>() else { return };
    let Some((set, opened, edited, scheme)) = kit::with::<MouseHost, _>(|host| {
        if host.applying {
            return None;
        }
        host.applying = true;
        let f = &host.form;
        let changed = f.pointers_enabled && f.scheme != f.opened_scheme;
        Some((f.set, f.opened, f.edited, changed.then_some(f.scheme)))
    }).flatten() else { return };
    if current() != Some(set) {
        kit::close::<MouseHost>();
        return;
    }
    // SystemParametersInfo may synchronously notify the bar. No window
    // or application borrow may be held across any of these calls.
    let (actual, mut failed) = mouse_system::apply(opened, edited);
    let mut retry = None;
    if let Some(index) = scheme && enabled() {
        let mut choices = CHOICES.get();
        if let Some((key, name)) = choices.select(set, index) {
            if bar::try_save_setting(key, name) {
                CHOICES.set(choices);
                bar::sync_pointers();
            } else {
                failed = true;
                retry = Some(index);
            }
        }
    }
    if kit::hwnd::<MouseHost>() != Some(hwnd) {
        return;
    }
    if close && !failed {
        kit::close::<MouseHost>();
    } else {
        kit::update::<MouseHost>(|h| {
            h.applying = false;
            h.form.applied(actual, CHOICES.get().scheme(set));
            if let Some(index) = retry {
                h.form.scheme = index;
            }
        });
    }
}
