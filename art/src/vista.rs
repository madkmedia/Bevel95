//! Windows Vista Basic's taskbar pictures (used by `core::vista`), all from the Reference PC made
//! from the person's own disc (Windows Vista Home Premium, first release, the Windows Vista Basic
//! theme; 2026-12-09). Two kinds:
//!
//! - **Windows' own pictures**, taken as data from the PC's `aero.msstyles` (names ending `-pm`):
//!   **premultiplied**, as Windows stores them (drawn with `dst = src + dst * (255 - a) / 255`).
//! - **Cuts from the PC's captures** (opaque) where the theme's picture is not known: the page
//!   arrows of a full bar and Quick Launch's chevron, over the bar, which is the same in every
//!   column, so the cut holds anywhere on it.
//!
//! The cutting tool is `core/tests/vista_pc.rs` (`cut_vista_art`); the private list of where each
//! one came from is `private/art-inventory.md`.

use crate::{Art, Depth, Entry, Look};

const VISTA: &[Look] = &[Look::Vista];

/// One entry of Windows Vista's (True Color).
const fn vista(what: &'static str, bytes: &'static [u8]) -> Entry {
    Entry { what, looks: VISTA, depth: Depth::TrueColor, art: Art::Bytes(bytes) }
}

pub(crate) const ENTRIES: &[Entry] = &[
    // 1x30 (TaskBar part 1, picture 737): the bar, repeated across.
    vista("vista/bar", include_bytes!("../assets/vista/bar.rgba")),
    // 60x90: the orb's part inside the bar, 3 states of 30 (normal, under the pointer, pressed: also
    // while the Start menu is open), cut from the captures (the theme's picture 872 laid over the bar
    // differs in its see-through edge: Windows draws the orb as a window of its own).
    vista("vista/orb", include_bytes!("../assets/vista/orb.rgba")),
    // 134x174 premultiplied (TaskBand::Toolbar part 1, picture 897): the task button, 6 states of 29:
    // normal, under the pointer, pressed, -, in front, in front under the pointer; sizing margins 5,
    // 5, 15, 13; its first and last columns see-through.
    vista("vista/task-button-pm", include_bytes!("../assets/vista/task-button-pm.rgba")),
    // 134x29 premultiplied (TaskBand part 2, picture 735): the flashing button.
    vista("vista/task-flash-pm", include_bytes!("../assets/vista/task-flash-pm.rgba")),
    // 19x60 premultiplied (TrayNotifyHoriz::Button at 96 DPI, picture 911, and its open state 914):
    // the arrow that shows the hidden notification icons, 3 states of 20 (normal, under the pointer,
    // pressed).
    vista("vista/tray-arrow-pm", include_bytes!("../assets/vista/tray-arrow-pm.rgba")),
    vista("vista/tray-arrow-open-pm", include_bytes!("../assets/vista/tray-arrow-open-pm.rgba")),
    // 13x174 premultiplied (TaskBar::Toolbar part 1, picture 903): Quick Launch's button, 6 states of
    // 29 (the first see-through); sizing margins 6, 6, 15, 13.
    vista("vista/quick-button-pm", include_bytes!("../assets/vista/quick-button-pm.rgba")),
    // 17x90: Quick Launch's chevron over the bar, 3 states of 30 (normal, under the pointer,
    // pressed), cut from the captures.
    vista("vista/quick-chevron", include_bytes!("../assets/vista/quick-chevron.rgba")),
    // 16x13: Quick Launch's Show desktop picture, its opaque rows (the rows and columns round it are
    // the bar's own), cut from the capture of the empty bar.
    vista("vista/quick-show-desktop", include_bytes!("../assets/vista/quick-show-desktop.rgba")),
    // 17x30: the page arrows of a full bar, cut from the capture.
    vista("vista/page-arrows", include_bytes!("../assets/vista/page-arrows.rgba")),
    // 53x49 premultiplied (TaskBandGroupMenu::Toolbar part 0, picture 898): the group's dark list;
    // sizing margins 2, 3, 2, 3. 106x81 (part 1, picture 899): its entry under the pointer, 3 states
    // of 27, margins 1, 2, 1, 1.
    vista("vista/group-list-pm", include_bytes!("../assets/vista/group-list-pm.rgba")),
    vista("vista/group-list-hot-pm", include_bytes!("../assets/vista/group-list-hot-pm.rgba")),
    // 10x22 premultiplied (Tooltip part 1, picture 771): the tooltip, margins 4.
    vista("vista/tooltip-pm", include_bytes!("../assets/vista/tooltip-pm.rgba")),
    // Vista's own pictures of the popup menu where they differ from Windows 7's (Menu part 12, 14,
    // 15: pictures 857, 859, 860): the check's background 7x21, the entry under the pointer 13x84 (4
    // states of 21, margins 6, 6, 4, 4), the separator 144x6.
    vista("vista/menu-check-back-pm", include_bytes!("../assets/vista/menu-check-back-pm.rgba")),
    vista("vista/menu-hot-pm", include_bytes!("../assets/vista/menu-hot-pm.rgba")),
    vista("vista/menu-separator-pm", include_bytes!("../assets/vista/menu-separator-pm.rgba")),
];
