//! The Windows 3.1 style's minimized windows (2026-12-10; decisions.md, "Windows 3.1 look"): which
//! windows show as icons on the desktop and in which order, with their pictures and titles, handed
//! to the desktop's thread (`desktop::set_win31_icons`). In 3.1 only a MINIMIZED window had an icon:
//! an open one is reached by the Task List and Alt+Tab. The order is the order the windows were
//! minimized in (3.1 put a newly minimized window in the first free place; Bevel95 keeps the icons
//! lined up from the bottom-left, so a restored window's place is taken by the next).

use std::sync::Mutex;

use bevel_core::fb::Icon;

use crate::desktop::Win31Icon;

/// The minimized windows in the order they were minimized.
static ORDER: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// What the desktop was last handed (window, title, whether it had its own picture).
static SHOWN: Mutex<Vec<(u64, String, bool)>> = Mutex::new(Vec::new());

/// The order of the icons now: `before`'s still minimized windows in their order, then the newly
/// minimized ones (in the window list's order).
pub fn order(before: &[u64], minimized: &[u64]) -> Vec<u64> {
    let mut out: Vec<u64> = before.iter().copied().filter(|w| minimized.contains(w)).collect();
    out.extend(minimized.iter().copied().filter(|w| !before.contains(w)));
    out
}

/// A program's picture as 3.1 showed it, for Bevel95's own programs that stand in for 3.1's
/// (Program Manager, File Manager, Notepad, Paintbrush, Calculator, Minesweeper, Solitaire): the
/// 3.1 program's own icon, by the program file's name.
pub fn own_picture(program_path: &str) -> Option<Icon> {
    let file = program_path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    let name = match file.as_str() {
        "progman.exe" => "program/progman",
        "folders.exe" => "program/winfile",
        "notepad.exe" if program_path.to_ascii_lowercase().contains("bevel95") => "program/notepad",
        "paint.exe" => "program/pbrush",
        "calculator.exe" => "program/calc",
        "minefield.exe" => "program/winmine",
        "solitaire.exe" => "program/sol",
        _ => return None,
    };
    bevel_core::win31::program_picture(name)
}

/// A window's picture on the 3.1 desktop: Bevel95's own program's 3.1 picture, else its own large
/// picture reduced to 3.1's 16 colors at 32 x 32, else 3.1's picture of a program without one.
pub fn picture(program_path: &str, big: Option<&Icon>) -> (Icon, bool) {
    if let Some(p) = own_picture(program_path) {
        return (p, true);
    }
    match big {
        Some(icon) => (bevel_core::win31::desktop::sixteen(&icon.downscaled(32)), true),
        None => (bevel_core::win31::program_picture("program/window").unwrap_or(Icon { width: 32, height: 32, pixels: vec![0; 1024] }), false),
    }
}

/// The bar's windows read afresh (`bar::refresh`): under the 3.1 style the minimized ones go to
/// the desktop as icons when anything about them changed. `windows`: (window, title, program
/// path, its large picture, minimized).
pub fn windows_read(windows: &[(u64, String, String, Option<Icon>, bool)]) {
    let minimized: Vec<u64> = windows.iter().filter(|w| w.4).map(|w| w.0).collect();
    let now = {
        let Ok(mut order) = ORDER.lock() else { return };
        *order = self::order(&order, &minimized);
        order.clone()
    };
    let icons: Vec<Win31Icon> = now
        .iter()
        .filter_map(|id| windows.iter().find(|w| w.0 == *id))
        .map(|(id, title, path, big, _)| {
            let (picture, own) = picture(path, big.as_ref());
            Win31Icon { window: *id, title: title.clone(), picture, own }
        })
        .collect();
    let shown: Vec<(u64, String, bool)> = icons.iter().map(|i| (i.window, i.title.clone(), i.own)).collect();
    let changed = SHOWN.lock().map(|mut s| std::mem::replace(&mut *s, shown.clone()) != shown).unwrap_or(true);
    if changed {
        crate::desktop::set_win31_icons(icons);
    }
}

/// The 3.1 style ended: nothing is remembered for the next time.
pub fn forget() {
    if let Ok(mut o) = ORDER.lock() {
        o.clear();
    }
    if let Ok(mut s) = SHOWN.lock() {
        s.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_keep_the_order_of_minimizing() {
        assert_eq!(order(&[], &[5, 3]), vec![5, 3]);
        assert_eq!(order(&[3, 5], &[5, 3, 9]), vec![3, 5, 9], "a new one goes last");
        assert_eq!(order(&[3, 5, 9], &[9, 3]), vec![3, 9], "a restored one leaves its place");
    }

    #[test]
    fn bevel95s_own_programs_show_3_1s_pictures() {
        assert!(own_picture("C:\\x\\Bevel95\\programs\\progman.exe").is_some());
        assert!(own_picture("C:\\x\\Bevel95\\programs\\folders.exe").is_some());
        assert!(own_picture("C:\\Windows\\notepad.exe").is_none(), "Windows' own Notepad keeps its own");
        assert!(own_picture("C:\\Program Files\\Other\\other.exe").is_none());
    }
}
