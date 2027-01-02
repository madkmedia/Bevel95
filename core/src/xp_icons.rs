//! Windows XP's own icons for the XP folder window's file area (XP folder windows, step 3): the
//! places, folders, drives and the kinds of file the survey proved (`private/probes/xp-folders/notes.md`,
//! section 11), each from the owner's XP file at its native sizes (16, 32, 48; My Computer, My
//! Documents and Control Panel also 24). A size that is not native is the next larger shrunk by
//! area (`xp4::resample`, the Start menu's rule).

use crate::art::Look;
use crate::fb::Icon;

/// What an XP icon shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum XpIcon {
    Folder,
    MyComputer,
    MyDocuments,
    ControlPanel,
    MyNetworkPlaces,
    RecycleEmpty,
    RecycleFull,
    DriveFloppy,
    DriveFixed,
    DriveCd,
    /// A text file (shell32 152).
    Text,
    /// A file of no known kind (shell32 1).
    Unknown,
    /// A program (user32 100).
    Program,
    /// Windows Explorer (explorer.exe's icon 101).
    WindowsExplorer,
    /// The open folder (shell32 5): a selected folder in the Folders tree.
    FolderOpen,
    /// The Desktop (shell32 35).
    Desktop,
    /// A removable drive (shell32 8), a network drive (10), the 5.25-inch floppy (6).
    DriveRemovable,
    DriveNetwork,
    Drive525,
    /// Printers and Faxes (shell32 138).
    Printers,
    /// A local area and a dial-up connection (netshell 1918 under 1903 or 1902).
    ConnectionLan,
    ConnectionDialUp,
    /// XP's shortcut arrow (shell32 30; 16 and 32 only, 4-bit).
    ShortcutArrow,
    /// XP's own picture for a kind of file: an index into `xp_kinds::KINDS`.
    Kind(u8),
    /// XP's program pictures for Bevel95's own programs (2026-12-02): calc.exe, winmine.exe, sol.exe
    /// (the survey's cuts), notepad.exe 2, iexplore.exe 32528 (the Start menu's Internet row),
    /// msimn.exe 2 (its E-mail row).
    Calculator,
    Minesweeper,
    Solitaire,
    Notepad,
    InternetExplorer,
    OutlookExpress,
    /// XP's Paint (mspaint.exe 2, 2026-12-03).
    Paint,
    /// Show Desktop on XP's Quick Launch (explorer.exe 103: its Show Desktop.scf names
    /// explorer.exe,3).
    ShowDesktop,
}

/// XP's picture of a drive of `kind`.
pub fn drive(kind: crate::folder::art::DriveKind) -> XpIcon {
    use crate::folder::art::DriveKind as D;
    match kind {
        D::Floppy => XpIcon::DriveFloppy,
        D::Floppy525 => XpIcon::Drive525,
        D::Removable => XpIcon::DriveRemovable,
        D::Network => XpIcon::DriveNetwork,
        D::CdRom => XpIcon::DriveCd,
        D::Fixed | D::RamDisk => XpIcon::DriveFixed,
    }
}

macro_rules! sizes {
    ($($size:literal => $key:literal),* $(,)?) => {
        &[$(($size, const { crate::art::pic($key, Look::WinXp) })),*]
    };
}

const FOLDER: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/folder-16", 32 => "xp4/icon/folder-32", 48 => "xp4/icon/folder-48"];
const MY_COMPUTER: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/my-computer-16", 24 => "xp4/icon/my-computer-24", 32 => "xp4/icon/my-computer-32", 48 => "xp4/icon/my-computer-48"];
const MY_DOCUMENTS: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/my-documents-16", 24 => "xp4/icon/my-documents-24", 32 => "xp4/icon/my-documents-32", 48 => "xp4/icon/my-documents-48"];
const CONTROL_PANEL: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/control-panel-16", 24 => "xp4/icon/control-panel-24", 32 => "xp4/icon/control-panel-32", 48 => "xp4/icon/control-panel-48"];
const NETWORK: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/my-network-places-16", 32 => "xp4/icon/my-network-places-32", 48 => "xp4/icon/my-network-places-48"];
const BIN_EMPTY: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/recycle-bin-empty-16", 32 => "xp4/icon/recycle-bin-empty-32", 48 => "xp4/icon/recycle-bin-empty-48"];
const BIN_FULL: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/recycle-bin-full-16", 32 => "xp4/icon/recycle-bin-full-32", 48 => "xp4/icon/recycle-bin-full-48"];
const FLOPPY: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/drive-floppy-16", 32 => "xp4/icon/drive-floppy-32", 48 => "xp4/icon/drive-floppy-48"];
const FIXED: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/drive-fixed-16", 32 => "xp4/icon/drive-fixed-32", 48 => "xp4/icon/drive-fixed-48"];
const CD: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/drive-cd-16", 32 => "xp4/icon/drive-cd-32", 48 => "xp4/icon/drive-cd-48"];
const TEXT: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/file-text-16", 32 => "xp4/icon/file-text-32", 48 => "xp4/icon/file-text-48"];
const UNKNOWN: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/file-unknown-16", 32 => "xp4/icon/file-unknown-32", 48 => "xp4/icon/file-unknown-48"];
const PROGRAM: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/file-program-16", 32 => "xp4/icon/file-program-32", 48 => "xp4/icon/file-program-48"];
const EXPLORER: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/windows-explorer-16", 32 => "xp4/icon/windows-explorer-32", 48 => "xp4/icon/windows-explorer-48"];
const FOLDER_OPEN: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/folder-open-16", 32 => "xp4/icon/folder-open-32", 48 => "xp4/icon/folder-open-48"];
const DESKTOP: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/task-desktop-16", 32 => "xp4/icon/desktop-32", 48 => "xp4/icon/desktop-48"];
const REMOVABLE: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/drive-removable-16", 32 => "xp4/icon/drive-removable-32", 48 => "xp4/icon/drive-removable-48"];
const NET_DRIVE: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/drive-network-16", 32 => "xp4/icon/drive-network-32", 48 => "xp4/icon/drive-network-48"];
const FLOPPY_525: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/drive-525-16", 32 => "xp4/icon/drive-525-32", 48 => "xp4/icon/drive-525-48"];
const PRINTERS: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/printers-16", 32 => "xp4/icon/printers-32", 48 => "xp4/icon/printers-48"];
const LAN: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/connection-lan-16", 32 => "xp4/icon/connection-lan-32", 48 => "xp4/icon/connection-lan-48"];
const DIAL_UP: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/connection-dial-up-16", 32 => "xp4/icon/connection-dial-up-32", 48 => "xp4/icon/connection-dial-up-48"];
const ARROW: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/shortcut-arrow-16", 32 => "xp4/icon/shortcut-arrow-32"];
const CALCULATOR: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/calculator-16", 32 => "xp4/icon/calculator-32", 48 => "xp4/icon/calculator-48"];
const MINESWEEPER: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/minesweeper-16", 32 => "xp4/icon/minesweeper-32", 48 => "xp4/icon/minesweeper-48"];
const SOLITAIRE: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/solitaire-16", 32 => "xp4/icon/solitaire-32", 48 => "xp4/icon/solitaire-48"];
const NOTEPAD: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/notepad-16", 32 => "xp4/icon/notepad-32", 48 => "xp4/icon/notepad-48"];
const INTERNET: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/internet-16", 32 => "xp4/icon/internet-32", 48 => "xp4/icon/internet-48"];
const E_MAIL: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/e-mail-16", 32 => "xp4/icon/e-mail-32", 48 => "xp4/icon/e-mail-48"];
const PAINT: &[(i32, crate::art::Pic)] = sizes![16 => "xp4/icon/paint-16", 32 => "xp4/icon/paint-32", 48 => "xp4/icon/paint-48"];
const SHOW_DESKTOP: &[(i32, crate::art::Pic)] =
    sizes![16 => "xp4/icon/show-desktop-16", 32 => "xp4/icon/show-desktop-32", 48 => "xp4/icon/show-desktop-48"];

/// XP's own picture for one of Bevel95's own programs (`file`, as in `programs::OWN_PROGRAMS`), or
/// `None` where XP's is not among the pictures cut (since 2026-12-03 every one of them is).
pub fn own_program(file: &str) -> Option<XpIcon> {
    Some(match file.to_ascii_lowercase().as_str() {
        "folders.exe" => XpIcon::WindowsExplorer,
        "calculator.exe" => XpIcon::Calculator,
        "minefield.exe" => XpIcon::Minesweeper,
        "solitaire.exe" => XpIcon::Solitaire,
        "notepad.exe" => XpIcon::Notepad,
        "explorer-web.exe" => XpIcon::InternetExplorer,
        "mail.exe" => XpIcon::OutlookExpress,
        "paint.exe" => XpIcon::Paint,
        _ => return None,
    })
}

/// `what` at `n` square: a native size as it is, else the next larger shrunk by area (above 48
/// the 48 enlarged smoothly).
pub fn icon(what: XpIcon, n: i32) -> Icon {
    let all = match what {
        XpIcon::Folder => FOLDER,
        XpIcon::MyComputer => MY_COMPUTER,
        XpIcon::MyDocuments => MY_DOCUMENTS,
        XpIcon::ControlPanel => CONTROL_PANEL,
        XpIcon::MyNetworkPlaces => NETWORK,
        XpIcon::RecycleEmpty => BIN_EMPTY,
        XpIcon::RecycleFull => BIN_FULL,
        XpIcon::DriveFloppy => FLOPPY,
        XpIcon::DriveFixed => FIXED,
        XpIcon::DriveCd => CD,
        XpIcon::Text => TEXT,
        XpIcon::Unknown => UNKNOWN,
        XpIcon::Program => PROGRAM,
        XpIcon::WindowsExplorer => EXPLORER,
        XpIcon::FolderOpen => FOLDER_OPEN,
        XpIcon::Desktop => DESKTOP,
        XpIcon::DriveRemovable => REMOVABLE,
        XpIcon::DriveNetwork => NET_DRIVE,
        XpIcon::Drive525 => FLOPPY_525,
        XpIcon::Printers => PRINTERS,
        XpIcon::ConnectionLan => LAN,
        XpIcon::ConnectionDialUp => DIAL_UP,
        XpIcon::ShortcutArrow => ARROW,
        XpIcon::Kind(k) => crate::xp_kinds::KINDS.get(usize::from(k)).map_or(UNKNOWN, |e| e.1),
        XpIcon::Calculator => CALCULATOR,
        XpIcon::Minesweeper => MINESWEEPER,
        XpIcon::Solitaire => SOLITAIRE,
        XpIcon::Notepad => NOTEPAD,
        XpIcon::InternetExplorer => INTERNET,
        XpIcon::OutlookExpress => E_MAIL,
        XpIcon::Paint => PAINT,
        XpIcon::ShowDesktop => SHOW_DESKTOP,
    };
    let (size, bytes) = all.iter().copied().find(|&(s, _)| s >= n).unwrap_or(all[all.len() - 1]);
    let native = crate::luna::icon_of(bytes, size);
    if size == n { native } else { crate::xp4::resample(&native, n, n) }
}

/// `icon` with XP's shortcut arrow over it (at any size of `icon`).
pub fn with_arrow(mut icon: Icon) -> Icon {
    let arrow = self::icon(XpIcon::ShortcutArrow, icon.width);
    for (p, a) in icon.pixels.iter_mut().zip(&arrow.pixels) {
        if a >> 24 != 0 {
            *p = *a;
        }
    }
    icon
}

/// Which XP icon `small` is, pixel for pixel at its own size (`None`: not one of XP's own).
pub fn which(small: &Icon) -> Option<XpIcon> {
    if small.width != small.height || !(16..=48).contains(&small.width) {
        return None;
    }
    let named = [
        XpIcon::Folder,
        XpIcon::MyComputer,
        XpIcon::MyDocuments,
        XpIcon::ControlPanel,
        XpIcon::MyNetworkPlaces,
        XpIcon::RecycleEmpty,
        XpIcon::RecycleFull,
        XpIcon::DriveFloppy,
        XpIcon::DriveFixed,
        XpIcon::DriveCd,
        XpIcon::Text,
        XpIcon::Unknown,
        XpIcon::Program,
        XpIcon::WindowsExplorer,
        XpIcon::FolderOpen,
        XpIcon::Desktop,
        XpIcon::DriveRemovable,
        XpIcon::DriveNetwork,
        XpIcon::Drive525,
        XpIcon::Printers,
        XpIcon::Calculator,
        XpIcon::Minesweeper,
        XpIcon::Solitaire,
        XpIcon::Notepad,
        XpIcon::InternetExplorer,
        XpIcon::OutlookExpress,
    ];
    let kinds = (0..crate::xp_kinds::KINDS.len()).filter_map(|k| u8::try_from(k).ok()).map(XpIcon::Kind);
    named.into_iter().chain(kinds).find(|&k| icon(k, small.width).pixels == small.pixels)
}

/// The same XP picture as `small` made `n` square (XP's larger picture averaged to the box: the
/// smooth way above size 1), or `None` when `small` is not one of XP's own (it stays enlarged with
/// the window). For the painters of XP's small pictures: the caption, the address bar and its list,
/// the tabs.
pub fn bigger(small: &Icon, n: i32) -> Option<Icon> {
    which(small).map(|k| icon(k, n))
}

/// XP's icon for a file of `name` the look drew by its kind:a text file (the survey's shell32 152)
/// and a program (user32 100); every other kind the 2000 look draws by a fixed picture gets XP's
/// picture of the same resource where the owner's XP has it (`xp_kinds`; the bitmap's is shimgvw 2,
/// as XP showed it). `None`: XP has no such picture in Bevel95 (the 2000 look's stays, PROVISIONAL).
pub fn for_file(name: &str, program: bool) -> Option<XpIcon> {
    if program {
        return Some(XpIcon::Program);
    }
    // The last ending of the name only (a Recycle Bin item's id carries its Date Deleted after a
    // `|`: `file_kinds::ending_of_id`).
    let ending = crate::file_kinds::ending_of_id(name)?;
    if ending == "txt" {
        return Some(XpIcon::Text);
    }
    let picture = match crate::file_kinds::known(crate::theme::Era::Win2000, &ending)?.1 {
        crate::file_kinds::Shown::Fixed(p) | crate::file_kinds::Shown::OwnOrFixed(p) => p,
        _ => return None,
    };
    crate::xp_kinds::KINDS.iter().position(|e| e.0 == picture).and_then(|i| u8::try_from(i).ok()).map(XpIcon::Kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_its_native_sizes() {
        let kinds = (0..crate::xp_kinds::KINDS.len()).map(|k| XpIcon::Kind(k as u8));
        let named = [
            XpIcon::Folder,
            XpIcon::DriveFixed,
            XpIcon::Text,
            XpIcon::Unknown,
            XpIcon::Program,
            XpIcon::MyComputer,
            XpIcon::WindowsExplorer,
            XpIcon::MyDocuments,
            XpIcon::FolderOpen,
            XpIcon::Desktop,
            XpIcon::DriveRemovable,
            XpIcon::DriveNetwork,
            XpIcon::Drive525,
            XpIcon::Printers,
            XpIcon::ShortcutArrow,
            XpIcon::Calculator,
            XpIcon::Minesweeper,
            XpIcon::Solitaire,
            XpIcon::Notepad,
            XpIcon::InternetExplorer,
            XpIcon::OutlookExpress,
        ];
        for what in named.into_iter().chain(kinds) {
            for n in [16, 32, 48] {
                let i = icon(what, n);
                assert_eq!((i.width, i.height), (n, n), "{what:?} {n}");
                assert!(i.pixels.iter().any(|p| p >> 24 != 0), "{what:?} {n} is not empty");
            }
        }
        assert_eq!(icon(XpIcon::Folder, 24).width, 24, "shrunk from 32");
        assert_eq!(for_file("Notes.TXT", false), Some(XpIcon::Text));
        assert_eq!(for_file("Tool.exe", true), Some(XpIcon::Program));
        assert_eq!(for_file("unheard.xyz", false), None);
    }

    /// The 2000 look's kinds of file get XP's picture of the same resource (the bitmap shimgvw 2);
    /// a kind XP has no picture of in Bevel95 keeps the 2000 look's.
    #[test]
    fn the_2000_kinds_get_xps_pictures() {
        let named = |ending: &str| match for_file(&format!("a.{ending}"), false) {
            Some(XpIcon::Kind(k)) => Some(crate::xp_kinds::KINDS[usize::from(k)].0),
            _ => None,
        };
        assert_eq!(named("ini"), Some("shell32-151"));
        assert_eq!(named("dll"), Some("shell32-154"));
        assert_eq!(named("bat"), Some("shell32-153"));
        assert_eq!(named("hlp"), Some("shell32-24"));
        assert_eq!(named("fon"), Some("shell32-155"));
        assert_eq!(named("bmp"), Some("mspaint-2"), "the bitmap: XP's shimgvw 2 under the 2000 look's name");
        assert_eq!(named("avi"), None, "quartz is not among the owner's XP files read");
    }

    /// A small picture is known as XP's own pixel for pixel, and made larger from XP's own.
    #[test]
    fn a_small_xp_picture_is_found_again() {
        use crate::folder::art::DriveKind;
        assert_eq!(which(&icon(XpIcon::MyComputer, 16)), Some(XpIcon::MyComputer));
        assert_eq!(which(&icon(drive(DriveKind::Removable), 16)), Some(XpIcon::DriveRemovable));
        assert_eq!(bigger(&icon(XpIcon::Folder, 16), 32).map(|i| i.pixels), Some(icon(XpIcon::Folder, 32).pixels));
        let not_xp = Icon { width: 16, height: 16, pixels: vec![0xFF12_3456; 256] };
        assert_eq!(which(&not_xp), None);
        assert_eq!(drive(DriveKind::Network), XpIcon::DriveNetwork);
        assert_eq!(drive(DriveKind::RamDisk), XpIcon::DriveFixed);
    }
}
