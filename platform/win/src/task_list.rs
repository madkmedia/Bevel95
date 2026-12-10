//! Windows 3.1's Task List under the 3.1 style (2026-12-10; `bevel_core::win31::task_list`): opened
//! by Ctrl+Esc (centred) and by a double-click on the empty desktop (round the pointer), as 3.1's
//! TASKMAN.EXE. Switch To brings the chosen window forward (a minimized one restored); End Task asks
//! it to close (WM_SYSCOMMAND SC_CLOSE: the program may ask to save; nothing is ever forced);
//! Cascade and Tile are Windows' own arranging (CascadeWindows, TileWindows) of the listed windows
//! that are not minimized, the bottom row of icons left free as 3.1 left it; Arrange Icons lines the
//! desktop's icons up (they are always lined up under the 3.1 style: it repaints them).

use std::ptr::{null, null_mut};

use bevel_core::win31::task_list::{Part, TaskList};
use bevel_winkit::kit::{self as wkit, Hosted};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{CascadeWindows, MDITILE_VERTICAL, TileWindows};

use crate::bar::with_app;
use crate::kit;
use crate::log::log;
use crate::window_list;

/// The window, while it is open, with the windows it lists (the same order as the titles).
pub struct TaskListHost {
    form: TaskList,
    windows: Vec<u64>,
    /// Each listed window remembered whole (`win31::target_of`): Switch To and End Task act only on
    /// the same window (the review's finding 10).
    targets: Vec<Option<bevel_core::win31::session::Target>>,
}

impl Hosted for TaskListHost {
    type F = TaskList;
    fn form(&self) -> &TaskList {
        &self.form
    }
    fn form_mut(&mut self) -> &mut TaskList {
        &mut self.form
    }
    fn activate(part: Part) {
        activate(part);
    }
}

/// The windows the Task List lists: those the bar would show buttons for, the one in front first,
/// and their titles. Bevel95's own Task List is never among them.
fn listed() -> Vec<(u64, String)> {
    let front = window_list::foreground() as u64;
    let mut out: Vec<(u64, String)> = window_list::taskbar_windows().into_iter().map(|h| (h as u64, window_list::title(h))).collect();
    if let Some(i) = out.iter().position(|(h, _)| *h == front) {
        let first = out.remove(i);
        out.insert(0, first);
    }
    out
}

/// Opens the Task List: centred (`at` None), or round the point `at` (screen pixels); open already,
/// it comes forward with its list read afresh.
pub fn open(at: Option<(i32, i32)>) {
    let windows = listed();
    let titles = windows.iter().map(|(_, t)| t.clone()).collect();
    let targets = windows.iter().map(|(h, _)| crate::win31::target_of(*h)).collect();
    let host = TaskListHost { form: TaskList::new(titles), windows: windows.iter().map(|(h, _)| *h).collect(), targets };
    let Some((monitor, scale)) = with_app(|app| (app.monitor, app.scale)) else { return };
    let opened = kit::open(host, |w, h| {
        let sw = monitor.right - monitor.left;
        let sh = monitor.bottom - monitor.top;
        let (x, y) = match at {
            None => ((sw - w) / 2, (sh - h) / 2),
            Some((px, py)) => (px - monitor.left - w / 2, py - monitor.top - h / 2),
        };
        (monitor.left + x.clamp(0, (sw - w).max(0)), monitor.top + y.clamp(0, (sh - h).max(0)))
    });
    match opened {
        Some(hwnd) => {
            crate::util::take_focus(hwnd);
            log(&format!("Task List opened ({} windows)", windows.len()));
        }
        None => log("Task List: its window could not be made"),
    }
    let _ = scale;
}

/// Closes the Task List.
pub fn close() {
    wkit::close::<TaskListHost>();
}

/// Whether it is open.
pub fn is_open() -> bool {
    wkit::hwnd::<TaskListHost>().is_some()
}

fn activate(part: Part) {
    let chosen = wkit::with::<TaskListHost, _>(|h| (h.windows.get(h.form.selected).copied(), h.targets.get(h.form.selected).copied().flatten(), h.windows.clone()));
    let Some((chosen, target, all)) = chosen else { return };
    // Only the same window as listed: one gone, or a handle now another program's, gets nothing.
    let chosen = chosen.filter(|_| crate::win31::still(target));
    match part {
        Part::Cancel => close(),
        Part::SwitchTo | Part::List => {
            close();
            if let Some(w) = chosen {
                window_list::activate(w as HWND);
            }
        }
        Part::EndTask => {
            close();
            if let Some(w) = chosen {
                window_list::window_command(w as HWND, bevel_core::window_menu::WindowCommand::Close);
            }
        }
        Part::Cascade | Part::Tile => {
            close();
            arrange(part == Part::Tile, &all);
        }
        Part::ArrangeIcons => {
            close();
            crate::desktop::win31_arrange();
        }
    }
}

/// Cascades or tiles the windows that are open (not minimized) on the main screen, leaving the
/// bottom row of icons free when there are icons.
fn arrange(tile: bool, all: &[u64]) {
    let open: Vec<HWND> = all.iter().map(|&w| w as HWND).filter(|&w| window_list::exists(w) && !window_list::is_minimized(w)).collect();
    let icons = all.iter().any(|&w| window_list::is_minimized(w as HWND));
    let Some((monitor, scale)) = with_app(|app| (app.monitor, app.scale)) else { return };
    let row = if icons { scale.len(bevel_core::win31::desktop::SCREEN_BOTTOM_Y) } else { 0 };
    let rect = RECT { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom - row };
    if open.is_empty() {
        return;
    }
    // SAFETY: the handle array outlives the call and its length is passed; the rectangle is ours.
    let done = unsafe {
        if tile {
            TileWindows(null_mut(), MDITILE_VERTICAL, &rect, open.len() as u32, open.as_ptr())
        } else {
            CascadeWindows(null_mut(), 0, &rect, open.len() as u32, open.as_ptr())
        }
    };
    if done == 0 {
        log(&format!("Task List: Windows arranged none of {} windows", open.len()));
    }
    let _ = null::<RECT>();
}
