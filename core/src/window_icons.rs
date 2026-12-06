//! The classic pictures Bevel95 shows on task buttons instead of some of today's windows' own
//! icons, as the owner asked: Notepad's, and Explorer's for its windows (My Documents for the
//! Documents folder, My Computer for This PC and Home, the Recycle Bin's, Control Panel's, and
//! the folder window's for every other folder, Downloads included). Explorer's folder windows
//! also get their classic names (`classic_title`).
//!
//! Cut from the reference PCs' taskbars (real Windows 95, 98 and 2000, True Color; see
//! docs/theme-spec.md, "Classic icons for today's windows"): each window opened, its button
//! captured raised and pressed, the see-through pixels proven by the pressed button's
//! checkerboard. Windows 95 had no My Documents: there it is the folder window's picture.
//!
//! The pictures themselves are Windows' and kept in bevel-art (`art/src/taskbar.rs`); this
//! module chooses and draws them.

use crate::art::Look;
use crate::fb::Icon;
use crate::icons::ClassicIcon;
use crate::theme::Era;

/// Which classic picture a window gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassicWindow {
    Notepad,
    /// A folder window, for every folder without a picture of its own.
    Folder,
    MyDocuments,
    MyComputer,
    RecycleBin,
    ControlPanel,
}

impl ClassicWindow {
    /// The picture of a button holding several windows of this kind: Explorer's folder windows
    /// show a folder; Control Panel's windows have a button of their own (`own_group`) and keep
    /// Control Panel's picture.
    pub fn for_group(self) -> ClassicWindow {
        match self {
            ClassicWindow::Notepad => ClassicWindow::Notepad,
            ClassicWindow::ControlPanel => ClassicWindow::ControlPanel,
            _ => ClassicWindow::Folder,
        }
    }

    /// The button a window of this kind shares, if not its program's: the key and the name a
    /// button of several such windows shows ("2 Control Panel"). On today's Windows the Control
    /// Panel and its pages are File Explorer windows; in 95, 98 and 2000 the Control Panel was a
    /// window of its own kind with its own picture, so with grouping on its windows join a button
    /// of their own, never the folders' (2026-12-05; XP put them with Explorer's windows, and the
    /// difference is deliberate, in every look and style). The key cannot be a program's path.
    pub fn own_group(self) -> Option<(&'static str, &'static str)> {
        match self {
            ClassicWindow::ControlPanel => Some((CONTROL_PANEL_GROUP, "Control Panel")),
            _ => None,
        }
    }
}

/// The key of the button Control Panel's windows share (`ClassicWindow::own_group`).
pub const CONTROL_PANEL_GROUP: &str = "shell:control-panel";

/// Whether a shell place, given by its desktop-absolute parsing name ("::{CLSID}\..."), is the
/// Control Panel or one of its pages: one of its parts is the Control Panel's class (its category
/// view `{26EE0668-...}`, or All Control Panel Items `{21EC2020-...}`, also as a part under This
/// PC as older Windows named it). The platform reads the name from the window's shell view, never
/// from its title.
pub fn is_control_panel_place(parsing_name: &str) -> bool {
    const CONTROL_PANEL: [&str; 2] = ["::{26EE0668-A00A-44D7-9371-BEB064C98683}", "::{21EC2020-3AEA-1069-A2DD-08002B30309D}"];
    parsing_name.split('\\').any(|part| CONTROL_PANEL.iter().any(|c| part.eq_ignore_ascii_case(c)))
}

/// What the platform read of a File Explorer window's place from its shell view (never from its
/// title): the place's desktop-absolute parsing name (a folder's path, or "::{CLSID}\..." for the
/// shell's own places)
/// and the name Explorer shows for it (`SIGDN_NORMALDISPLAY`, in Windows' language).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellPlace {
    pub parsing: String,
    pub display: String,
}

/// This PC, Windows 11's Home, the Recycle Bin, and the Documents folder as a part under This PC
/// (Windows 10 and 11) or by its older id: shell class ids, the same in every language.
const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
const HOME: &str = "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}";
const RECYCLE_BIN: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
const DOCUMENTS_PARTS: [&str; 2] = ["::{D3162B92-9365-467A-956B-92703ACA08AF}", "::{A8CDFF1C-4878-43BE-B5FD-F8091C1C60D0}"];
/// The Documents library's file (its name on disk, the same in every language).
const DOCUMENTS_LIBRARY: &str = "documents.library-ms";

/// The kind of place a File Explorer window shows, decided by the place's parsing name alone (the
/// same in every language: the window's title is not looked at). `documents`: the Documents
/// folder's paths as this PC has them (`Places::documents`; display names in it never match a
/// parsing name). Control Panel by `is_control_panel_place`; This PC and Home are My Computer;
/// everything else a folder.
pub fn kind_of_place(parsing: &str, documents: &[String]) -> ClassicWindow {
    let trimmed = parsing.trim_end_matches('\\');
    let last = trimmed.rsplit('\\').next().unwrap_or("");
    if is_control_panel_place(parsing) {
        ClassicWindow::ControlPanel
    } else if trimmed.eq_ignore_ascii_case(THIS_PC) || trimmed.eq_ignore_ascii_case(HOME) {
        ClassicWindow::MyComputer
    } else if trimmed.eq_ignore_ascii_case(RECYCLE_BIN) {
        ClassicWindow::RecycleBin
    } else if documents.iter().any(|d| !d.is_empty() && d.trim_end_matches('\\').eq_ignore_ascii_case(trimmed))
        || DOCUMENTS_PARTS.iter().any(|p| last.eq_ignore_ascii_case(p))
        || (trimmed.contains('\\') && last.eq_ignore_ascii_case(DOCUMENTS_LIBRARY))
    {
        ClassicWindow::MyDocuments
    } else {
        ClassicWindow::Folder
    }
}

/// The names this Windows shows for the places that have a picture of their own (they depend
/// on its language and on where the folders are), as the platform layer read them: display
/// names, and the Documents folder's full path too (for Explorer's "full path in the title
/// bar" option).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub documents: Vec<String>,
    /// This PC, and Windows 11's Home (what Win+E opens, as My Computer was).
    pub my_computer: Vec<String>,
    pub recycle_bin: Vec<String>,
    pub control_panel: Vec<String>,
}

/// What today's Explorer adds to its folder windows' titles ("Documents - File Explorer").
/// Its Control Panel windows have none ("Programs and Features").
const EXPLORER_SUFFIX: &str = " - File Explorer";

/// The classic picture for a window of program `exe` (file name only), window class `class`
/// and title `title`, if Bevel95 has one for it. `place`: what the platform read of the window's
/// place from its shell view; when it is known, only it decides (`kind_of_place`), in any language
/// (2026-12-06). Only the view makes a window Control Panel's: a title says nothing sound about it
/// (until 2026-12-05 a title without " - File Explorer" did, which on a Windows of another language
/// made every folder window Control Panel's). Before the view is read (`None`: a window just
/// opened, or a view that cannot be read) the title is the fallback: English titles only.
pub fn classify(exe: &str, class: &str, title: &str, places: &Places, place: Option<&ShellPlace>) -> Option<ClassicWindow> {
    if exe.eq_ignore_ascii_case("notepad.exe") {
        return Some(ClassicWindow::Notepad);
    }
    // Explorer's other windows (the Run box, copy progress, ...) keep their own icons.
    if !exe.eq_ignore_ascii_case("explorer.exe") || class != "CabinetWClass" {
        return None;
    }
    if let Some(p) = place {
        return Some(kind_of_place(&p.parsing, &places.documents));
    }
    let place = title.strip_suffix(EXPLORER_SUFFIX).unwrap_or(title);
    let named = |names: &[String]| names.iter().any(|n| n.eq_ignore_ascii_case(place));
    Some(if named(&places.documents) {
        ClassicWindow::MyDocuments
    } else if named(&places.my_computer) {
        ClassicWindow::MyComputer
    } else if named(&places.recycle_bin) {
        ClassicWindow::RecycleBin
    } else {
        ClassicWindow::Folder
    })
}

/// The title Bevel95 shows for a window (same arguments as `classify`): Explorer's folder
/// windows without today's " - File Explorer", and with the classic names where the place had
/// one (My Computer for This PC and Home, as Win+E opened My Computer; My Documents; Control
/// Panel for "All Control Panel Items"). A full path (Explorer's "Display the full path in the
/// title bar") stays a path. Every other window keeps its title.
///
/// With the window's place read from its shell view (`place`, 2026-12-06): the kind is the view's
/// (`kind_of_place`), and the name is the place's own display name whenever the title begins with
/// it (then whatever Windows added after it, " - File Explorer" or its words in another language,
/// is left out), or the place's path when the title shows the full path; only otherwise, and before
/// the view is read, the title with the English ending cut.
pub fn classic_title(exe: &str, class: &str, title: &str, places: &Places, place: Option<&ShellPlace>) -> String {
    if !exe.eq_ignore_ascii_case("explorer.exe") || class != "CabinetWClass" {
        return title.to_string();
    }
    let cut = title.strip_suffix(EXPLORER_SUFFIX).unwrap_or(title);
    let starts = |name: &str| !name.is_empty() && title.len() >= name.len() && title.is_char_boundary(name.len()) && title[..name.len()].eq_ignore_ascii_case(name);
    // The name the window's own place gives, when the title shows it.
    let own_name = place.and_then(|p| {
        let path = p.parsing.contains(":\\") || p.parsing.starts_with("\\\\");
        if path && starts(&p.parsing) {
            Some(p.parsing.clone())
        } else if starts(&p.display) {
            Some(p.display.clone())
        } else {
            None
        }
    });
    let kind = classify(exe, class, title, places, place);
    if kind == Some(ClassicWindow::ControlPanel) {
        // The Control Panel itself ("Control Panel", or "All Control Panel Items" in its icon
        // view) gets its classic name; its pages keep theirs ("Programs and Features").
        let shown = own_name.unwrap_or_else(|| cut.to_string());
        let root = places.control_panel.iter().any(|n| n.eq_ignore_ascii_case(&shown));
        return if root { "Control Panel".to_string() } else { shown };
    }
    let shown = own_name.unwrap_or_else(|| cut.to_string());
    if shown.contains('\\') {
        return shown;
    }
    match kind {
        Some(ClassicWindow::MyComputer) => "My Computer".to_string(),
        Some(ClassicWindow::MyDocuments) => "My Documents".to_string(),
        _ => shown,
    }
}

/// The 16×16 picture of `kind` as `era` drew it on a task button.
pub fn icon(era: Era, kind: ClassicWindow) -> Icon {
    use ClassicWindow::*;
    let picture = match (era, kind) {
        (Era::Win95, Notepad) => &WIN95_NOTEPAD,
        // Windows 95 had no My Documents picture (Office's My Documents was a plain folder).
        // The owner wants the 95 look kept pure: no borrowing 98's.
        (Era::Win95, Folder | MyDocuments) => &WIN95_FOLDER_WINDOW,
        (Era::Win95, MyComputer) => &WIN95_MY_COMPUTER,
        (Era::Win95, RecycleBin) => &WIN95_RECYCLE_BIN,
        (Era::Win95, ControlPanel) => &WIN95_CONTROL_PANEL,
        // Windows 2000's Notepad is Windows 98's, pixel for pixel.
        (Era::Win98 | Era::Win2000, Notepad) => &WIN98_NOTEPAD,
        (Era::Win98, Folder) => &WIN98_FOLDER_WINDOW,
        (Era::Win98, MyDocuments) => &WIN98_MY_DOCUMENTS,
        (Era::Win98, MyComputer) => &WIN98_MY_COMPUTER,
        (Era::Win98, RecycleBin) => &WIN98_RECYCLE_BIN,
        (Era::Win98, ControlPanel) => &WIN98_CONTROL_PANEL,
        (Era::Win2000, Folder) => &WIN2000_FOLDER_WINDOW,
        (Era::Win2000, MyDocuments) => &WIN2000_MY_DOCUMENTS,
        (Era::Win2000, MyComputer) => &WIN2000_MY_COMPUTER,
        (Era::Win2000, RecycleBin) => &WIN2000_RECYCLE_BIN,
        (Era::Win2000, ControlPanel) => &WIN2000_CONTROL_PANEL,
    };
    picture.icon()
}

static WIN95_MY_COMPUTER: ClassicIcon = ClassicIcon::art("task/my-computer", Look::Win95);

static WIN95_RECYCLE_BIN: ClassicIcon = ClassicIcon::art("task/recycle-bin", Look::Win95);

static WIN95_NOTEPAD: ClassicIcon = ClassicIcon::art("task/notepad", Look::Win95);

static WIN95_CONTROL_PANEL: ClassicIcon = ClassicIcon::art("task/control-panel", Look::Win95);

static WIN95_FOLDER_WINDOW: ClassicIcon = ClassicIcon::art("task/folder-window", Look::Win95);

static WIN98_MY_DOCUMENTS: ClassicIcon = ClassicIcon::art("task/my-documents", Look::Win98);

static WIN98_MY_COMPUTER: ClassicIcon = ClassicIcon::art("task/my-computer", Look::Win98);

static WIN98_RECYCLE_BIN: ClassicIcon = ClassicIcon::art("task/recycle-bin", Look::Win98);

static WIN98_NOTEPAD: ClassicIcon = ClassicIcon::art("task/notepad", Look::Win98);

static WIN98_CONTROL_PANEL: ClassicIcon = ClassicIcon::art("task/control-panel", Look::Win98);

static WIN98_FOLDER_WINDOW: ClassicIcon = ClassicIcon::art("task/folder-window", Look::Win98);

static WIN2000_MY_COMPUTER: ClassicIcon = ClassicIcon::art("task/my-computer", Look::Win2000);

static WIN2000_MY_DOCUMENTS: ClassicIcon = ClassicIcon::art("task/my-documents", Look::Win2000);

static WIN2000_RECYCLE_BIN: ClassicIcon = ClassicIcon::art("task/recycle-bin", Look::Win2000);

static WIN2000_CONTROL_PANEL: ClassicIcon = ClassicIcon::art("task/control-panel", Look::Win2000);

static WIN2000_FOLDER_WINDOW: ClassicIcon = ClassicIcon::art("task/folder-window", Look::Win2000);

#[cfg(test)]
mod tests {
    use super::ClassicWindow::*;
    use super::*;

    fn places() -> Places {
        Places {
            documents: vec!["Documents".into(), r"C:\Users\someone\OneDrive\Documents".into()],
            my_computer: vec!["This PC".into(), "Home".into()],
            recycle_bin: vec!["Recycle Bin".into()],
            control_panel: vec!["All Control Panel Items".into(), "Control Panel".into()],
        }
    }

    /// A Control Panel page as the shell view gives it.
    fn cp() -> ShellPlace {
        ShellPlace { parsing: "::{26EE0668-A00A-44D7-9371-BEB064C98683}\\0".into(), display: "Programs and Features".into() }
    }

    fn at(parsing: &str, display: &str) -> ShellPlace {
        ShellPlace { parsing: parsing.into(), display: display.into() }
    }

    /// The kind of place by its parsing name alone, in any language (2026-12-06).
    #[test]
    fn places_are_told_by_their_parsing_names() {
        let docs = vec!["Dokumente".to_string(), r"C:\Users\someone\OneDrive\Documents".to_string()];
        let kind = |p: &str| kind_of_place(p, &docs);
        assert_eq!(kind(r"C:\Users\someone\OneDrive\Documents"), MyDocuments);
        assert_eq!(kind(r"c:\users\someone\onedrive\documents\"), MyDocuments);
        assert_eq!(kind("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\::{D3162B92-9365-467A-956B-92703ACA08AF}"), MyDocuments);
        assert_eq!(kind("::{031E4825-7B94-4DC3-B131-E946B44C8DD5}\\Documents.library-ms"), MyDocuments);
        assert_eq!(kind("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), MyComputer);
        assert_eq!(kind("::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}"), MyComputer);
        assert_eq!(kind("::{645FF040-5081-101B-9F08-00AA002F954E}"), RecycleBin);
        assert_eq!(kind("::{26EE0668-A00A-44D7-9371-BEB064C98683}\\0"), ControlPanel);
        // Folders: under This PC, a drive, the Documents folder's subfolders, a folder NAMED like a
        // display name or a class, Downloads.
        assert_eq!(kind("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\::{374DE290-123F-4565-9164-39C4925E467B}"), Folder);
        assert_eq!(kind(r"C:\"), Folder);
        assert_eq!(kind(r"C:\Users\someone\OneDrive\Documents\Letters"), Folder);
        assert_eq!(kind(r"C:\x\Dokumente"), Folder);
        assert_eq!(kind(r"C:\x\::{645FF040-5081-101B-9F08-00AA002F954E}"), Folder);
        assert_eq!(kind(r"C:\Users\someone\Downloads"), Folder);
        assert_eq!(kind(""), Folder);
    }

    /// A Windows in another language: the place decides the picture and the display name the text,
    /// with nothing to cut; an English Windows comes out as before.
    #[test]
    fn a_windows_in_another_language_is_read_from_the_view() {
        let p = places();
        let show = |title: &str, place: ShellPlace| {
            (classify("explorer.exe", "CabinetWClass", title, &p, Some(&place)), classic_title("explorer.exe", "CabinetWClass", title, &p, Some(&place)))
        };
        let docs = r"C:\Users\someone\OneDrive\Documents";
        assert_eq!(show("Dokumente - Datei-Explorer", at(docs, "Dokumente")), (Some(MyDocuments), "My Documents".to_string()));
        assert_eq!(show("Dieser PC - Datei-Explorer", at(THIS_PC, "Dieser PC")), (Some(MyComputer), "My Computer".to_string()));
        assert_eq!(show("Start - Datei-Explorer", at(HOME, "Start")), (Some(MyComputer), "My Computer".to_string()));
        assert_eq!(show("Papierkorb - Datei-Explorer", at(RECYCLE_BIN, "Papierkorb")), (Some(RecycleBin), "Papierkorb".to_string()));
        assert_eq!(show("Téléchargements - Explorateur de fichiers", at(r"C:\Users\x\Downloads", "Téléchargements")), (Some(Folder), "Téléchargements".to_string()));
        // The full path in the title bar: the path stays.
        assert_eq!(show(r"C:\Users\x\Downloads - Datei-Explorer", at(r"C:\Users\x\Downloads", "Downloads")), (Some(Folder), r"C:\Users\x\Downloads".to_string()));
        // A title that does not begin with the place's name (read before a navigation): the title,
        // English ending cut, as before.
        assert_eq!(show("Music - File Explorer", at(r"C:\Users\x\Downloads", "Downloads")).1, "Music");
        // English, as before.
        assert_eq!(show("Documents - File Explorer", at(docs, "Documents")), (Some(MyDocuments), "My Documents".to_string()));
        assert_eq!(show("This PC - File Explorer", at(THIS_PC, "This PC")), (Some(MyComputer), "My Computer".to_string()));
        assert_eq!(show("Home - File Explorer", at(HOME, "Home")), (Some(MyComputer), "My Computer".to_string()));
        assert_eq!(show("Recycle Bin - File Explorer", at(RECYCLE_BIN, "Recycle Bin")), (Some(RecycleBin), "Recycle Bin".to_string()));
        assert_eq!(show("Photos - 2024 - File Explorer", at(r"C:\x\Photos - 2024", "Photos - 2024")), (Some(Folder), "Photos - 2024".to_string()));
        assert_eq!(show("Programs and Features", cp()), (Some(ControlPanel), "Programs and Features".to_string()));
        assert_eq!(show("All Control Panel Items", at("::{21EC2020-3AEA-1069-A2DD-08002B30309D}", "All Control Panel Items")).1, "Control Panel");
    }

    #[test]
    fn notepad_and_explorer_windows_get_classic_pictures() {
        let p = places();
        let explorer = |title: &str| classify("explorer.exe", "CabinetWClass", title, &p, None);
        let control = |title: &str| classify("explorer.exe", "CabinetWClass", title, &p, Some(&cp()));
        assert_eq!(classify("Notepad.exe", "Notepad", "*Untitled - Notepad", &p, None), Some(Notepad));
        assert_eq!(explorer("Documents - File Explorer"), Some(MyDocuments));
        assert_eq!(explorer(r"C:\Users\someone\OneDrive\Documents - File Explorer"), Some(MyDocuments));
        assert_eq!(explorer("This PC - File Explorer"), Some(MyComputer));
        assert_eq!(explorer("Home - File Explorer"), Some(MyComputer));
        assert_eq!(explorer("Recycle Bin - File Explorer"), Some(RecycleBin));
        assert_eq!(explorer("Downloads - File Explorer"), Some(Folder));
        assert_eq!(explorer("tmp - File Explorer"), Some(Folder));
        // Control Panel's windows are known by their shell view, never by the title: a page's
        // title without " - File Explorer" alone says nothing (a folder window of a Windows of
        // another language has none either), and the view says so whatever the title.
        assert_eq!(explorer("Programs and Features"), Some(Folder));
        assert_eq!(explorer("Dokumente - Datei-Explorer"), Some(Folder));
        assert_eq!(control("Programs and Features"), Some(ControlPanel));
        assert_eq!(control("All Control Panel Items - File Explorer"), Some(ControlPanel));
        assert_eq!(control("Documents - File Explorer"), Some(ControlPanel));
        // Explorer's other windows, and other programs, keep their own icons.
        assert_eq!(classify("explorer.exe", "#32770", "Run", &p, Some(&cp())), None);
        assert_eq!(classify("chrome.exe", "Chrome_WidgetWin_1", "Documents - File Explorer", &p, None), None);
    }

    #[test]
    fn control_panel_places_are_told_by_their_parsing_names() {
        assert!(is_control_panel_place("::{26EE0668-A00A-44D7-9371-BEB064C98683}"));
        assert!(is_control_panel_place("::{26EE0668-A00A-44D7-9371-BEB064C98683}\\0"));
        assert!(is_control_panel_place("::{26ee0668-a00a-44d7-9371-beb064c98683}\\8\\::{7B81BE6A-CE2B-4676-A29E-EB907A5126C5}"));
        assert!(is_control_panel_place("::{21EC2020-3AEA-1069-A2DD-08002B30309D}"));
        assert!(is_control_panel_place("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\::{21EC2020-3AEA-1069-A2DD-08002B30309D}\\::{7007ACC7-3202-11D1-AAD2-00805FC1270E}"));
        // This PC, Home, the Recycle Bin, folders on disk and a folder named like the class.
        assert!(!is_control_panel_place("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"));
        assert!(!is_control_panel_place("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}"));
        assert!(!is_control_panel_place("::{645FF040-5081-101B-9F08-00AA002F954E}"));
        assert!(!is_control_panel_place(r"C:\Users\someone\Downloads"));
        assert!(!is_control_panel_place(r"C:\x\{26EE0668-A00A-44D7-9371-BEB064C98683}"));
        assert!(!is_control_panel_place(""));
    }

    #[test]
    fn control_panel_windows_share_a_button_of_their_own() {
        assert_eq!(ControlPanel.own_group(), Some((CONTROL_PANEL_GROUP, "Control Panel")));
        for kind in [Notepad, Folder, MyDocuments, MyComputer, RecycleBin] {
            assert_eq!(kind.own_group(), None, "{kind:?}");
        }
        // Not a program's path, which is what every other button's key is.
        assert!(!CONTROL_PANEL_GROUP.contains('\\'));
    }

    #[test]
    fn explorer_windows_get_classic_names() {
        let p = places();
        let name = |title: &str| classic_title("explorer.exe", "CabinetWClass", title, &p, None);
        let control = |title: &str| classic_title("explorer.exe", "CabinetWClass", title, &p, Some(&cp()));
        assert_eq!(name("This PC - File Explorer"), "My Computer");
        assert_eq!(name("Home - File Explorer"), "My Computer");
        assert_eq!(name("Documents - File Explorer"), "My Documents");
        assert_eq!(control("All Control Panel Items - File Explorer"), "Control Panel");
        assert_eq!(name("Recycle Bin - File Explorer"), "Recycle Bin");
        assert_eq!(name("Downloads - File Explorer"), "Downloads");
        assert_eq!(name("Photos - 2024 - File Explorer"), "Photos - 2024");
        // A full path stays a path, and Control Panel's pages keep their titles.
        assert_eq!(name(r"C:\Users\someone\OneDrive\Documents - File Explorer"), r"C:\Users\someone\OneDrive\Documents");
        assert_eq!(control("Programs and Features"), "Programs and Features");
        assert_eq!(control("All Control Panel Items"), "Control Panel");
        assert_eq!(control("Control Panel"), "Control Panel");
        // A folder window that happens to be titled so is a folder: its name stays.
        assert_eq!(name("All Control Panel Items"), "All Control Panel Items");
        // Only Explorer's folder windows: Notepad and other programs keep their titles.
        assert_eq!(classic_title("notepad.exe", "Notepad", "Untitled - Notepad", &p, None), "Untitled - Notepad");
        assert_eq!(classic_title("chrome.exe", "Chrome_WidgetWin_1", "Home - File Explorer", &p, None), "Home - File Explorer");
    }

    #[test]
    fn a_button_of_several_explorer_windows_shows_a_folder() {
        assert_eq!(MyDocuments.for_group(), Folder);
        assert_eq!(ControlPanel.for_group(), ControlPanel);
        assert_eq!(Notepad.for_group(), Notepad);
    }

    #[test]
    fn every_picture_is_16_square_and_windows_95_has_no_my_documents() {
        for era in [Era::Win95, Era::Win98, Era::Win2000] {
            for kind in [Notepad, Folder, MyDocuments, MyComputer, RecycleBin, ControlPanel] {
                let i = icon(era, kind);
                assert_eq!((i.width, i.height, i.pixels.len()), (16, 16, 256), "{era:?} {kind:?}");
            }
        }
        assert_eq!(icon(Era::Win95, MyDocuments), icon(Era::Win95, Folder));
        assert_eq!(icon(Era::Win2000, Notepad), icon(Era::Win98, Notepad));
    }
}
