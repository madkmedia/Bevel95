//! A folder window's menus: the menu bar's, the menu of its empty area, and the help text its
//! status bar shows for the highlighted entry. Windows 95's words were read from its shell32's and
//! explorer.exe's string tables (`private/probes/folders/*-strings.txt`); Windows 98's and 2000's off
//! their status bars, entry by entry (`private/probes/folders/seq/<era>/*.png`).
//!
//! Limited to what works here (as the desktop's): left out, not grayed, are File's Find, Format,
//! Print, Send To, Quick View, Backup, Sharing, Search and Work Offline, Edit's Undo, Copy To Folder
//! and Move To Folder, View's Toolbar(s), Explorer Bar, as Web Page, Small Icons, List, Details,
//! Thumbnails, Customize this Folder and (Folder) Options, the Go menu's web pages
//! and programs, the Favorites and Help menus, and 2000's Tools but for Folder Options. Entries Windows grayed for the selection
//! stay grayed (Delete and Rename on a drive; everything about the selection while nothing is
//! selected; Back, Forward and Up One Level where they cannot go). The menu on icons is the
//! desktop's (`desktop::item_menu`).
//!
//! Windows 98 and 2000 add the places: 98's Go menu and 2000's View > Go To (Back, Forward, Up One
//! Level, My Computer), and 98's File menu lists the folders from My Computer down to the one
//! shown, that one ticked.

use crate::desktop::{self, DesktopCommand, ItemKind};
use crate::desktop_icons::{Arrange, ViewMode};
use crate::paint::{EntryKind, Mark, Menu, MenuEntry};
use crate::theme::Era;

/// What a folder window's menu entry does (the platform carries it out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// What the desktop's menus do too (Open, Explore, Cut, Copy, Paste, Paste Shortcut, Create
    /// Shortcut, Delete, Rename, Properties of the selected items, New > ..., Arrange Icons > ...,
    /// Auto Arrange, Refresh).
    Shared(DesktopCommand),
    Close,
    SelectAll,
    InvertSelection,
    /// View > Status Bar: shown or not.
    StatusBar,
    /// View > Large Icons, Small Icons, List, Details (the empty area's View and 98's and 2000's
    /// Views button too): the view chosen has the menu's dot.
    View(ViewMode),
    /// The empty area's Properties: Windows' own Properties of the folder (My Computer's: the
    /// System Properties).
    FolderProperties,
    /// Backspace, Up, Up One Level: the folder one level up.
    Up,
    /// Back and Forward (98 and 2000: Alt+Left, Alt+Right).
    Back,
    Forward,
    /// The Go menu's My Computer.
    GoMyComputer,
    /// 98's File menu: the `n`th place from My Computer down to the one shown.
    Chain(u8),
    /// A command of the menu on a tree row (or a key while the tree has the keyboard), on that
    /// row's folder.
    TreeRow(DesktopCommand),
    /// 98's View > Explorer Bar > All Folders (true) and None (false); 2000's View > Explorer
    /// Bar > Folders and the Folders button switch it (`ToggleTree`).
    TreeShown(bool),
    ToggleTree,
    /// Windows 98's View > as Web Page: the web view's panel for this folder, on or off.
    WebView,
    /// Windows 2000's Tools > Folder Options...
    FolderOptions,
    /// Edit > Undo (the empty area's Undo, Ctrl+Z): the last move, copy, rename or delete taken
    /// back.
    Undo,
    /// Windows XP's Help > Help and Support Center: Windows' own help, as XP's Start menu's Help
    /// and Support opens it.
    HelpAndSupport,
    /// Windows XP's Help > About Windows: About Bevel95 (the bar's).
    AboutWindows,
    /// The Recycle Bin's Restore: the selected items back to their original places.
    Restore,
}

impl Command {
    /// Whether the command acts on the selected items: then it runs only on exactly the items its
    /// menu was opened for, and not at all when one of them went meanwhile (the third safety
    /// review of 2026-11-18, A2). Every other command (the views, Refresh, Up, Close, Paste into
    /// the folder shown, Undo, ...) runs whatever happened to the selection (the fourth review,
    /// C4: they were dropped too).
    pub fn acts_on_selection(&self) -> bool {
        match self {
            Command::Shared(c) => matches!(
                c,
                DesktopCommand::Open
                    | DesktopCommand::Explore
                    | DesktopCommand::Cut
                    | DesktopCommand::Copy
                    | DesktopCommand::CreateShortcut
                    | DesktopCommand::Delete
                    | DesktopCommand::Rename
                    | DesktopCommand::ItemProperties
                    | DesktopCommand::EmptyRecycleBin
                    | DesktopCommand::RunAsAdmin
                    | DesktopCommand::RunAsOtherUser
            ),
            Command::InvertSelection | Command::Restore => true,
            _ => false,
        }
    }

    /// Whether the command chosen from a menu is carried out: `selection_still_there` tells
    /// whether every item the menu was opened for is still there (and selected again).
    pub fn runs_after_menu(&self, selection_still_there: impl FnOnce() -> bool) -> bool {
        !self.acts_on_selection() || selection_still_there()
    }
}

/// A submenu of the folder window's menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    New,
    Arrange,
    /// Windows 2000's View > Go To.
    GoTo,
    /// 98's and 2000's View > Explorer Bar.
    ExplorerBar,
    /// The empty area's View (and 98's and 2000's Views button's menu): the four views.
    Views,
}

/// One row of a menu: what it shows and does, and the status bar's text while it is highlighted.
#[derive(Clone, Debug)]
pub struct Row {
    pub entry: MenuEntry,
    pub command: Option<Command>,
    pub sub: Option<Sub>,
    pub help: String,
}

impl Row {
    fn item(label: &str, command: Command, help: &str) -> Row {
        Row { entry: MenuEntry::item(label, None), command: Some(command), sub: None, help: help.to_string() }
    }
    fn sub(label: &str, sub: Sub, help: &str) -> Row {
        Row { entry: MenuEntry::submenu(label, None), command: None, sub: Some(sub), help: help.to_string() }
    }
    fn separator() -> Row {
        Row { entry: MenuEntry::separator(), command: None, sub: None, help: String::new() }
    }
    fn grayed(mut self, grayed: bool) -> Row {
        self.entry.disabled = grayed;
        self
    }
    fn ticked(mut self, ticked: bool) -> Row {
        self.entry.mark = ticked.then_some(Mark::Check);
        self
    }
}

/// Where the window can go (98 and 2000).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    pub back: bool,
    pub forward: bool,
    pub up: bool,
    /// The places' names from My Computer down to the one shown (98's File menu).
    pub chain: Vec<String>,
    pub at_my_computer: bool,
}

/// What the menus depend on.
#[derive(Clone, Debug)]
pub struct State {
    pub era: Era,
    /// The selected icons' kinds (empty: nothing selected).
    pub kinds: Vec<ItemKind>,
    /// A folder of files (My Computer is not: it has no New, and nothing can be pasted into it).
    pub files: bool,
    /// The clipboard holds files.
    pub can_paste: bool,
    pub status_bar: bool,
    pub auto_arrange: bool,
    pub nav: Nav,
    /// 98 and 2000: whether the tree shows (`None` in 95, whose Explorer was a window of its own
    /// kind).
    pub tree: Option<bool>,
    /// The view shown.
    pub mode: ViewMode,
    /// Windows 98: whether View > as Web Page is ticked (None in 95 and 2000, which had no such
    /// entry).
    pub web: Option<bool>,
    /// What Undo would take back: its entry and the status bar's words (None: no Undo entry).
    pub undo: Option<(String, String)>,
    /// Windows XP's folder window: XP's views (Tiles, Icons, List, Details).
    pub xp: bool,
    /// The window shows the Recycle Bin (its own File menu, Arrange Icons and menus on items:
    /// `recycle`), and whether it holds anything (Empty Recycle Bin grayed while empty).
    pub bin: bool,
    pub bin_full: bool,
}

/// The menu bar's titles (Windows 95's Help, 98's Favorites and Help, 2000's Favorites, Tools and
/// Help are left out: nothing in them works here yet).
pub fn titles(era: Era) -> &'static [&'static str] {
    match era {
        Era::Win98 => &["&File", "&Edit", "&View", "&Go"],
        // 2000's Tools for its Folder Options (Map Network Drive and Synchronize left out).
        Era::Win2000 => &["&File", "&Edit", "&View", "&Tools"],
        _ => &["&File", "&Edit", "&View"],
    }
}

/// Windows XP's folder window's titles, all six as XP had them (the survey, section 2): Tools holds
/// 2000's Folder Options only, Favorites and Help their own rows (`bar_rows`).
pub const XP_TITLES: &[&str] = &["&File", "&Edit", "&View", "F&avorites", "&Tools", "&Help"];

/// The titles of `era`'s window, or of XP's (`xp`).
pub fn titles_in(era: Era, xp: bool) -> &'static [&'static str] {
    if xp { XP_TITLES } else { titles(era) }
}

/// `title_help` of `era`'s window or XP's: XP's words for Favorites, Tools and Help were not
/// captured (none shown, PROVISIONAL; XP's status bar is off by default).
pub fn title_help_in(era: Era, xp: bool, title: usize) -> &'static str {
    if xp && title >= 3 { "" } else { title_help(era, title) }
}

/// The status bar's text while a menu bar title is selected (95: explorer.exe's strings 800 to
/// 928; 98 and 2000: their status bars).
pub fn title_help(era: Era, title: usize) -> &'static str {
    let help: &[&str] = match era {
        Era::Win95 => &[
            "Contains commands for working with the selected items.",
            "Contains commands for selecting and transferring items.",
            "Contains commands for customizing this window.",
        ],
        Era::Win98 => &[
            "Contains commands for working with the selected items.",
            "Contains Edit commands",
            "Contains commands for manipulating the view",
            "Contains commands for browsing to various pages.",
        ],
        Era::Win2000 => &[
            "Contains commands for working with the selected items.",
            "Contains edit commands.",
            "Contains commands for manipulating the view.",
        ],
    };
    help.get(title).copied().unwrap_or("")
}

use DesktopCommand as D;

/// Whether every selected icon's menu holds `c` (as the desktop's menu on icons decides).
fn offered(s: &State, c: DesktopCommand) -> bool {
    desktop::item_entries(&s.kinds).contains(&Some(c))
}

/// The rows of menu bar title `title` (`titles`).
pub fn bar_rows(s: &State, title: usize) -> Vec<Row> {
    if s.xp {
        return match title {
            0 => file_rows(s),
            1 => edit_rows(s),
            2 => view_rows(s),
            3 => favorites_rows(),
            4 => vec![Row::item("Folder &Options...", Command::FolderOptions, "")],
            _ => help_rows(),
        };
    }
    match title {
        0 => file_rows(s),
        1 => edit_rows(s),
        2 => view_rows(s),
        _ if s.era == Era::Win2000 => vec![Row::item("Folder &Options...", Command::FolderOptions, "")],
        _ => go_rows(s),
    }
}

/// A greyed row that does nothing.
fn inert(label: &str) -> Row {
    let mut entry = MenuEntry::item(label, None);
    entry.disabled = true;
    Row { entry, command: None, sub: None, help: String::new() }
}

/// XP's Favorites menu: Add to Favorites... and Organize Favorites... greyed (PROVISIONAL: Bevel95
/// keeps no favorites yet), then the favorites, which no Bevel95 folder window reads (2000's had no
/// Favorites menu): XP's "(Empty)" row, greyed, as XP showed an empty folder of them.
fn favorites_rows() -> Vec<Row> {
    vec![inert("&Add to Favorites..."), inert("&Organize Favorites..."), Row::separator(), inert("(Empty)")]
}

/// XP's Help menu: Help and Support Center and About Windows ("Is this copy of Windows legal?" is
/// left out). The status bar's words are the usual ones (XP's not captured, PROVISIONAL).
fn help_rows() -> Vec<Row> {
    vec![
        Row::item("&Help and Support Center", Command::HelpAndSupport, "Opens Help."),
        Row::separator(),
        Row::item("&About Windows", Command::AboutWindows, "Displays program information, version number, and copyright."),
    ]
}

fn file_rows(s: &State) -> Vec<Row> {
    if s.bin {
        return bin_file_rows(s);
    }
    let old = s.era == Era::Win95;
    let mut rows = Vec::new();
    // The selection's own commands first, Open in bold (the default).
    if offered(s, D::Open) {
        let mut open = Row::item("&Open", Command::Shared(D::Open), if old { "Open the selected items." } else { "Open" });
        open.entry.bold = true;
        rows.push(open);
    }
    if offered(s, D::Explore) {
        rows.push(Row::item("&Explore", Command::Shared(D::Explore), if old { "" } else { "Explore" }));
    }
    // A drive locked by BitLocker (98 and 2000: their File menu held the selection's own
    // commands, as the menu on the icon; the brief of 2026-11-21, job 4): Windows' own entry.
    if !old && offered(s, D::UnlockDrive) {
        rows.push(Row::item(crate::bitlocker::UNLOCK_LABEL, Command::Shared(D::UnlockDrive), item_help(s.era, D::UnlockDrive)));
    }
    if !rows.is_empty() {
        rows.push(Row::separator());
    }
    if s.files {
        let new_help = if s.era == Era::Win2000 { "Creates a new, empty folder." } else { "Contains commands for creating new items." };
        rows.push(Row::sub(if old { "Ne&w" } else { "&New" }, Sub::New, new_help));
        rows.push(Row::separator());
    }
    rows.push(Row::item("Create &Shortcut", Command::Shared(D::CreateShortcut), "Creates shortcuts to the selected items.").grayed(!offered(s, D::CreateShortcut)));
    rows.push(Row::item("&Delete", Command::Shared(D::Delete), "Deletes the selected items.").grayed(!offered(s, D::Delete)));
    rows.push(Row::item("Rena&me", Command::Shared(D::Rename), "Renames the selected item.").grayed(!offered(s, D::Rename)));
    rows.push(
        Row::item("P&roperties", Command::Shared(D::ItemProperties), "Displays the properties of the selected items.")
            .grayed(!offered(s, D::ItemProperties)),
    );
    rows.push(Row::separator());
    if s.era == Era::Win98 && !s.nav.chain.is_empty() {
        let last = s.nav.chain.len() - 1;
        for (i, name) in s.nav.chain.iter().enumerate().take(u8::MAX as usize) {
            rows.push(Row::item(&crate::text::escape_access_keys(name), Command::Chain(i as u8), "").ticked(i == last));
        }
        rows.push(Row::separator());
    }
    rows.push(Row::item("&Close", Command::Close, "Closes the window."));
    rows
}

/// The Recycle Bin's File menu (`*-truecolor-recycle-menu-file-*`, the same in the three looks
/// but for 98's place lines): with a selection Restore and a line first; Empty Recycle Bin (grayed
/// while the Recycle Bin is empty); Delete and Properties (grayed with nothing selected); Close.
/// Left out, not grayed: Create Shortcut and Rename (always grayed there), 98's ticked "Recycle
/// Bin" line and Work Offline.
fn bin_file_rows(s: &State) -> Vec<Row> {
    let some = !s.kinds.is_empty();
    let mut rows = Vec::new();
    if some {
        rows.push(Row::item("R&estore", Command::Restore, restore_help(s.era)));
        rows.push(Row::separator());
    }
    rows.push(Row::item("Empty Recycle &Bin", Command::Shared(D::EmptyRecycleBin), "Empties the Recycle Bin.").grayed(!s.bin_full));
    rows.push(Row::separator());
    rows.push(Row::item("&Delete", Command::Shared(D::Delete), "Deletes the selected items.").grayed(!some));
    rows.push(Row::item("P&roperties", Command::Shared(D::ItemProperties), "Displays the properties of the selected items.").grayed(!some));
    rows.push(Row::separator());
    rows.push(Row::item("&Close", Command::Close, "Closes the window."));
    rows
}

/// Restore's status bar words (95 says "location", 98 and 2000 "locations").
fn restore_help(era: Era) -> &'static str {
    if era == Era::Win95 { "Returns the selected items to their original location." } else { "Returns the selected items to their original locations." }
}

/// The menu on Recycle Bin items (`*-truecolor-recycle-rmenu-item`, `-several`): Restore,
/// Delete, Properties in bold (the default). Cut, which the originals had (a later Paste moved
/// the item out), is left out.
pub fn bin_item_rows(era: Era) -> Vec<Row> {
    let mut properties = Row::item("P&roperties", Command::Shared(D::ItemProperties), "Displays the properties of the selected items.");
    properties.entry.bold = true;
    vec![
        Row::item("R&estore", Command::Restore, restore_help(era)),
        Row::separator(),
        Row::item("&Delete", Command::Shared(D::Delete), "Deletes the selected items."),
        Row::separator(),
        properties,
    ]
}

fn edit_rows(s: &State) -> Vec<Row> {
    if s.bin {
        // Undo as everywhere; Cut, Copy and the Pastes are left out in the Recycle Bin (Cut and a
        // later Paste moved an item out there; Copy was always grayed).
        let undo = match &s.undo {
            Some((label, help)) => Row::item(label, Command::Undo, help),
            None => Row::item(crate::drag::empty_undo_label(s.era), Command::Undo, "Undoes the previous file operation.").grayed(true),
        };
        return vec![
            undo,
            Row::separator(),
            Row::item("Select &All\tCtrl+A", Command::SelectAll, "Selects all items in the window."),
            Row::item("&Invert Selection", Command::InvertSelection, "Reverses which items are selected and which are not."),
        ];
    }
    let paste = s.files && s.can_paste;
    let copy_help = if s.era == Era::Win95 {
        "Copies the selected items to the Clipboard. Use Paste to put them in the new location."
    } else {
        "Copies the selected items to the Clipboard. To put them in the new location, use the Paste command."
    };
    // Undo first, then a line (the Reference PCs): grayed while there is nothing to take back.
    let undo = match &s.undo {
        Some((label, help)) => Row::item(label, Command::Undo, help),
        None => Row::item(crate::drag::empty_undo_label(s.era), Command::Undo, "Undoes the previous file operation.").grayed(true),
    };
    vec![
        undo,
        Row::separator(),
        Row::item("Cu&t\tCtrl+X",Command::Shared(D::Cut), "Removes the selected items and copies them onto the Clipboard.").grayed(!offered(s, D::Cut)),
        Row::item("&Copy\tCtrl+C", Command::Shared(D::Copy), copy_help).grayed(!offered(s, D::Copy)),
        Row::item("&Paste\tCtrl+V", Command::Shared(D::Paste), "Inserts the items you have copied or cut into the selected location.").grayed(!paste),
        Row::item("Paste &Shortcut", Command::Shared(D::PasteShortcut), "Creates shortcuts to the items you have copied or cut into the selected location.")
            .grayed(!paste),
        Row::separator(),
        Row::item("Select &All\tCtrl+A", Command::SelectAll, "Selects all items in the window."),
        Row::item("&Invert Selection", Command::InvertSelection, "Reverses which items are selected and which are not."),
    ]
}

fn view_rows(s: &State) -> Vec<Row> {
    let status_label = if s.era == Era::Win98 { "&Status Bar" } else { "Status &Bar" };
    let mut status = Row::item(status_label, Command::StatusBar, "Shows or hides the status bar.");
    status.entry.mark = s.status_bar.then_some(Mark::Check);
    let mut rows = vec![status];
    if s.tree.is_some() {
        rows.push(Row::sub("E&xplorer Bar", Sub::ExplorerBar, ""));
    }
    // 98: as Web Page between the bars and the views (win98-truecolor-web-menu-view).
    if let Some(on) = s.web {
        rows.push(Row::separator());
        rows.push(Row::item("as &Web Page", Command::WebView, "Displays items in Web View").ticked(on));
    }
    rows.push(Row::separator());
    rows.extend(view_choices(s));
    rows.push(Row::separator());
    // Arrange Icons and Line up Icons, in My Computer too (brief 103, the survey's part 1:
    // `*-arrange-mc-large-menu-view-arrange`, `*-arrange-fa-large-menu-view-arrange`).
    rows.push(Row::sub("Arrange &Icons", Sub::Arrange, "Contains commands for arranging items in the window."));
    rows.push(line_up_row(s));
    rows.push(Row::separator());
    let refresh = match s.era {
        Era::Win95 => "Refresh item information.",
        Era::Win98 => "Refresh the contents of the current page.",
        Era::Win2000 => "Refreshes the contents of the current page.",
    };
    if s.era == Era::Win2000 {
        rows.push(Row::sub("G&o To", Sub::GoTo, "Contains commands for browsing to various pages."));
    }
    rows.push(Row::item("&Refresh", Command::Shared(D::Refresh), refresh));
    rows
}

/// Line up Icons (95: "Lin&e up Icons"; 98, 2000: "Line &Up Icons"), grey in List and Details
/// (the survey's part 1). Its status bar words: Windows 95's shell32 string 4402 (98's and 2000's
/// not captured: the same, PROVISIONAL).
fn line_up_row(s: &State) -> Row {
    let label = if s.era == Era::Win95 { "Lin&e up Icons" } else { "Line &Up Icons" };
    Row::item(label, Command::Shared(D::LineUp), "Arranges icons in a grid.").grayed(!s.mode.arranged_freely())
}

/// The four views with the dot on the one shown (the View menu, the empty area's View, the Views
/// button's menu; their help texts read off each Reference PC's status bar: `seq/<era>/*-view-menu`).
pub fn view_choices(s: &State) -> Vec<Row> {
    // XP's (the survey, section 2: Thumbnails, Tiles, Icons, List, Details; Thumbnails is not built
    // and left out; the status bar's words XP's own, PROVISIONAL: not captured).
    let xp: [(&str, ViewMode, &str); 4] = [
        ("Tile&s", ViewMode::Tiles, "Displays items by using tiles."),
        ("Ico&ns", ViewMode::Large, "Displays items by using icons."),
        ("&List", ViewMode::List, "Displays items in a list."),
        ("&Details", ViewMode::Details, "Displays information about each item in the window."),
    ];
    let classic: [(&str, ViewMode, &str); 4] = [
        ("Lar&ge Icons", ViewMode::Large, "Displays items by using large icons."),
        ("S&mall Icons", ViewMode::Small, "Displays items by using small icons."),
        ("&List", ViewMode::List, "Displays items in a list."),
        ("&Details", ViewMode::Details, "Displays information about each item in the window."),
    ];
    if s.xp { xp } else { classic }
    .into_iter()
    .map(|(label, mode, help)| {
        let mut r = Row::item(label, Command::View(mode), help);
        r.entry.mark = (s.mode == mode).then_some(Mark::Bullet);
        r
    })
    .collect()
}

/// Windows 98's Go menu and 2000's View > Go To: Back, Forward, Up One Level, My Computer.
fn go_rows(s: &State) -> Vec<Row> {
    let (back, forward) = match s.era {
        Era::Win2000 => ("Goes to the previous page.", "Goes to the next page."),
        _ => ("Goes back one step.", "Goes forward one step."),
    };
    vec![
        Row::item("&Back\tAlt+Left Arrow", Command::Back, back).grayed(!s.nav.back),
        Row::item("&Forward\tAlt+Right Arrow", Command::Forward, forward).grayed(!s.nav.forward),
        Row::item("&Up One Level", Command::Up, "Goes up one level.").grayed(!s.nav.up),
        Row::separator(),
        Row::item("My &Computer", Command::GoMyComputer, "").ticked(s.era == Era::Win2000 && s.nav.at_my_computer),
    ]
}

/// The menu of the window's empty area: Arrange Icons (a folder of files), (98 and 2000: Refresh,)
/// Paste and Paste Shortcut (grayed in My Computer, as Windows had them), New (a folder of files),
/// Properties.
/// The status bar's words for an entry of the menu on the selected icons, while it is lit (the
/// Reference PCs, `private/probes/measure17/<era>-notes.txt`, G: the shell's own help strings; Open
/// and Explore show the verb's name).
pub fn item_help(era: Era, c: D) -> &'static str {
    match c {
        D::Open => "Open",
        D::Explore => "Explore",
        D::Cut => "Removes the selected items and copies them onto the Clipboard.",
        D::Copy if era == Era::Win95 => "Copies the selected items to the Clipboard. Use Paste to put them in the new location.",
        D::Copy => "Copies the selected items to the Clipboard. To put them in the new location, use the Paste command.",
        D::Paste => "Inserts the items you have copied or cut into the selected location.",
        D::CreateShortcut => "Creates shortcuts to the selected items.",
        D::Delete => "Deletes the selected items.",
        D::Rename => "Renames the selected item.",
        D::ItemProperties => "Displays the properties of the selected items.",
        D::RunAsAdmin => crate::elevate::RUN_AS_ADMIN_HELP,
        D::RunAsOtherUser => crate::elevate::RUN_AS_OTHER_USER_HELP,
        _ => "",
    }
}

pub fn background_rows(s: &State) -> Vec<Row> {
    let paste = s.files && s.can_paste;
    // The View submenu first, a line under it (`*-view-v1-details-rmenu`, `-folder-mc-rmenu-empty`).
    // The status bar's words (measured, `private/probes/measure17`, G): 95 names what each submenu
    // holds; 98 and 2000 show nothing for the submenus and Refresh.
    let sub_help = |words: &'static str| if s.era == Era::Win95 { words } else { "" };
    let mut rows = vec![Row::sub("&View", Sub::Views, sub_help("Contains commands for customizing this window.")), Row::separator()];
    // Arrange Icons and Line up Icons, in My Computer too (brief 103, the survey's part 1:
    // `*-arrange-mc-large-rmenu`, `*-arrange-fa-large-rmenu`): 98 puts a line before Refresh,
    // 2000 none (98's and 2000's "Customize this Folder..." is left out, as in the View menu).
    rows.push(Row::sub("Arrange &Icons", Sub::Arrange, sub_help("Contains commands for arranging items in the window.")));
    rows.push(line_up_row(s));
    if s.era == Era::Win98 {
        rows.push(Row::separator());
    }
    if s.era != Era::Win95 {
        rows.push(Row::item("R&efresh", Command::Shared(D::Refresh), ""));
    }
    if rows.last().is_some_and(|r| r.entry.kind != EntryKind::Separator) {
        rows.push(Row::separator());
    }
    if s.bin {
        // The Recycle Bin's (`*-recycle-rmenu-empty`): Paste and Paste Shortcut left out (always
        // grayed there but after a Cut, which is left out); Undo; Properties: the Recycle Bin's.
        if let Some((label, help)) = &s.undo {
            rows.push(Row::item(label, Command::Undo, help));
            rows.push(Row::separator());
        }
        rows.push(Row::item("P&roperties", Command::FolderProperties, "Displays properties for this folder."));
        return rows;
    }
    rows.push(Row::item("&Paste", Command::Shared(D::Paste), "Inserts the items you have copied or cut into the selected location.").grayed(!paste));
    rows.push(
        Row::item("Paste &Shortcut", Command::Shared(D::PasteShortcut), "Creates shortcuts to the items you have copied or cut into the selected location.")
            .grayed(!paste),
    );
    // What Undo would take back, after Paste Shortcut (the Reference PCs; only while there is one).
    if let Some((label, help)) = &s.undo {
        rows.push(Row::item(label, Command::Undo, help));
    }
    rows.push(Row::separator());
    if s.files {
        rows.push(Row::sub("Ne&w", Sub::New, sub_help("Contains commands for creating new items.")));
        rows.push(Row::separator());
    }
    rows.push(Row::item("P&roperties", Command::FolderProperties, "Displays properties for this folder."));
    rows
}

/// A submenu's rows: New (Folder, Shortcut, Text Document: the desktop's), Arrange Icons (by Name,
/// Type, Size, Date, Auto Arrange: the desktop's, ticked while it is on), 2000's Go To.
pub fn sub_rows(s: &State, sub: Sub) -> Vec<Row> {
    if sub == Sub::GoTo {
        return go_rows(s);
    }
    if sub == Sub::ExplorerBar {
        return explorer_bar_rows(s);
    }
    if sub == Sub::Views {
        // 98's Views button and the empty area's View begin with as Web Page (-views-arrow-menu).
        let mut rows = Vec::new();
        if let Some(on) = s.web {
            rows.push(Row::item("as &Web Page", Command::WebView, "Displays items in Web View").ticked(on));
            rows.push(Row::separator());
        }
        rows.extend(view_choices(s));
        return rows;
    }
    if sub == Sub::Arrange {
        return arrange_rows(s);
    }
    let menu = desktop::new_menu();
    menu.entries
        .into_iter()
        .enumerate()
        .map(|(i, entry)| {
            let command = desktop::new_at(i);
            let help = match command {
                Some(D::NewFolder) => "Creates a new, empty folder.",
                Some(D::NewShortcut) => "Creates a new, empty shortcut.",
                _ => "",
            };
            Row { entry, command: command.map(Command::Shared), sub: None, help: help.to_string() }
        })
        .collect()
}

/// Arrange Icons (the survey's part 1, the same in the three looks): a folder's by Name, by
/// Type, by Size, by Date; My Computer's by Drive Letter, by Type, by Size, by Free Space (as its
/// Details headers sort: `Arrange::Name` is the drive letter, `Date` the free space); a line;
/// Auto Arrange with its check mark while on, grey in List and Details. No "by ..." entry is ever
/// marked. The status bar's words: Windows 95's shell32 strings (4656 to 4659, 5973 for free
/// space, 4401); by Drive Letter's "Sorts items alphabetically by name." is the captures' own
/// (`*-arrange-mc-large-menu-view-arrange`, the entry highlighted).
fn arrange_rows(s: &State) -> Vec<Row> {
    if s.bin {
        // The Recycle Bin's (`*-recycle-menu-view-arrange`, the same in the three looks; the
        // words Windows 95's, read off its status bar: `seq/win95/view-arrange`).
        let entries: [(&str, Arrange, &str); 5] = [
            ("by &Name", Arrange::Name, "Sorts items alphabetically by name."),
            ("by &Origin", Arrange::Origin, "Sorts items according to their original location."),
            ("by &Delete Date", Arrange::Date, "Sorts items by the date on which they were deleted."),
            ("by &Type", Arrange::Type, "Sorts items by type."),
            ("by &Size", Arrange::Size, "Sorts items by size, from smallest to largest."),
        ];
        let mut rows: Vec<Row> = entries.iter().map(|&(label, by, help)| Row::item(label, Command::Shared(D::Arrange(by)), help)).collect();
        rows.push(Row::separator());
        rows.push(
            Row::item("&Auto Arrange", Command::Shared(D::AutoArrange), "Arranges the icons automatically.")
                .ticked(s.auto_arrange)
                .grayed(!s.mode.arranged_freely()),
        );
        return rows;
    }
    let entries: [(&str, Arrange, &str); 4] = if s.files {
        [
            ("by &Name", Arrange::Name, "Sorts items alphabetically by name."),
            ("by &Type", Arrange::Type, "Sorts items by type."),
            ("by Si&ze", Arrange::Size, "Sorts items by size, from smallest to largest."),
            ("by &Date", Arrange::Date, "Sorts items by date, from oldest to most recent."),
        ]
    } else {
        [
            ("by &Drive Letter", Arrange::Name, "Sorts items alphabetically by name."),
            ("by &Type", Arrange::Type, "Sorts items by type."),
            ("by &Size", Arrange::Size, "Sorts items by size, from smallest to largest."),
            ("by &Free Space", Arrange::Date, "Sorts items by available free space"),
        ]
    };
    let mut rows: Vec<Row> = entries.iter().map(|&(label, by, help)| Row::item(label, Command::Shared(D::Arrange(by)), help)).collect();
    rows.push(Row::separator());
    rows.push(
        Row::item("&Auto Arrange", Command::Shared(D::AutoArrange), "Arranges the icons automatically.")
            .ticked(s.auto_arrange)
            .grayed(!s.mode.arranged_freely()),
    );
    rows
}

/// View > Explorer Bar, with only what works here: 98's All Folders and None (the one in effect
/// with a dot, `win98-truecolor-tree-explorer-bar-menu`), 2000's Folders (Search, Favorites,
/// History, Channels and Tip of the Day are left out).
fn explorer_bar_rows(s: &State) -> Vec<Row> {
    let shown = s.tree.unwrap_or(false);
    let dot = |r: Row, on: bool| {
        let mut r = r;
        r.entry.mark = on.then_some(Mark::Bullet);
        r
    };
    if s.era == Era::Win2000 {
        return vec![Row::item("F&olders", Command::ToggleTree, "").ticked(shown)];
    }
    vec![
        dot(Row::item("&All Folders", Command::TreeShown(true), ""), shown),
        Row::separator(),
        dot(Row::item("&None", Command::TreeShown(false), ""), !shown),
    ]
}

/// The rows as a menu to show (nothing highlighted; Windows 95 always underlined access keys,
/// 98's Explorer too; 2000 only after a key).
pub fn menu(rows: &[Row]) -> Menu {
    let mut menu = Menu::new(rows.iter().map(|r| r.entry.clone()).collect());
    menu.explorer_bold = true;
    menu.show_keys = true;
    menu
}

/// Whether row `i` opens a submenu.
pub fn opens(rows: &[Row], i: usize) -> Option<Sub> {
    rows.get(i).filter(|r| r.entry.kind == EntryKind::Submenu && !r.entry.disabled).and_then(|r| r.sub)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command that does not use the selection runs although a selected item went while its
    /// menu was open (the fourth safety review of 2026-11-18, C4: Details, Refresh, Up, Close and
    /// About were dropped); one that acts on the selection still does not.
    #[test]
    fn only_a_command_on_the_selection_needs_the_selection_it_was_opened_on() {
        let gone = || false;
        let others = [
            Command::View(ViewMode::Details),
            Command::Shared(DesktopCommand::Refresh),
            Command::Shared(DesktopCommand::Paste),
            Command::Shared(DesktopCommand::NewFolder),
            Command::Shared(DesktopCommand::Arrange(Arrange::Name)),
            Command::Up,
            Command::Back,
            Command::Close,
            Command::SelectAll,
            Command::StatusBar,
            Command::FolderProperties,
            Command::Undo,
            Command::GoMyComputer,
        ];
        for c in others {
            assert!(c.runs_after_menu(gone), "{c:?}");
        }
        for c in [DesktopCommand::Open, DesktopCommand::Delete, DesktopCommand::Rename, DesktopCommand::Cut, DesktopCommand::ItemProperties] {
            assert!(!Command::Shared(c).runs_after_menu(gone), "{c:?}");
            assert!(Command::Shared(c).runs_after_menu(|| true), "{c:?}");
        }
        // Every row of every menu of every look is one or the other, and none of the menu bar's
        // View, Go or Help rows waits for the selection.
        for era in Era::ALL {
            let state = State { era, ..state(&[ItemKind::File], true) };
            for title in 0..titles(era).len() {
                for row in bar_rows(&state, title) {
                    if let Some(c) = row.command
                        && matches!(c, Command::View(_) | Command::Up | Command::Back | Command::Forward | Command::GoMyComputer)
                    {
                        assert!(!c.acts_on_selection(), "{era:?} {c:?}");
                    }
                }
            }
        }
    }

    fn labels(rows: &[Row]) -> Vec<String> {
        rows.iter().map(|r| if r.entry.kind == EntryKind::Separator { "-".into() } else { r.entry.label.clone() }).collect()
    }

    fn state(kinds: &[ItemKind], files: bool) -> State {
        State { era: Era::Win95, kinds: kinds.to_vec(), files, can_paste: false, status_bar: true, auto_arrange: false, nav: Nav::default(), tree: None, mode: ViewMode::Large, web: None, undo: None, xp: false, bin: false, bin_full: false }
    }

    /// The Recycle Bin's menus as each look had them (`*-truecolor-recycle-menu-*`), limited to
    /// what works: File with and without a selection, Empty grayed while empty; the menu on items;
    /// Arrange Icons by Origin and by Delete Date; no Cut, Copy, Paste, Rename or New anywhere.
    #[test]
    fn the_recycle_bins_menus_are_its_own() {
        for era in [Era::Win95, Era::Win98, Era::Win2000] {
            let mut s = state(&[ItemKind::File], true);
            s.era = era;
            s.bin = true;
            s.bin_full = true;
            let file = bar_rows(&s, 0);
            assert_eq!(labels(&file), ["R&estore", "-", "Empty Recycle &Bin", "-", "&Delete", "P&roperties", "-", "&Close"], "{era:?}");
            assert_eq!(file[0].command, Some(Command::Restore));
            assert_eq!(file[0].help, if era == Era::Win95 { "Returns the selected items to their original location." } else { "Returns the selected items to their original locations." });
            s.kinds.clear();
            let none = bar_rows(&s, 0);
            assert_eq!(labels(&none), ["Empty Recycle &Bin", "-", "&Delete", "P&roperties", "-", "&Close"]);
            assert!(!none[0].entry.disabled && none[2].entry.disabled && none[3].entry.disabled);
            s.bin_full = false;
            assert!(bar_rows(&s, 0)[0].entry.disabled, "Empty grayed while empty");
            let edit = labels(&bar_rows(&s, 1));
            assert!(!edit.iter().any(|l| l.contains("Cu&t") || l.contains("&Paste") || l.contains("&Copy")), "{edit:?}");
            let arrange = labels(&sub_rows(&s, Sub::Arrange));
            assert_eq!(arrange, ["by &Name", "by &Origin", "by &Delete Date", "by &Type", "by &Size", "-", "&Auto Arrange"]);
            let item = bin_item_rows(era);
            assert_eq!(labels(&item), ["R&estore", "-", "&Delete", "-", "P&roperties"]);
            assert!(item[4].entry.bold);
            let back = labels(&background_rows(&s));
            assert!(!back.iter().any(|l| l.contains("Paste") || l.contains("Ne&w")), "{back:?}");
            assert_eq!(back.last().map(String::as_str), Some("P&roperties"));
            // Restore acts on the selection: a menu whose items went meanwhile does nothing.
            assert!(Command::Restore.acts_on_selection());
        }
    }

    #[test]
    fn the_file_menu_follows_the_selection_as_on_the_reference_pc() {
        // My Computer, nothing selected (-mc-menu-file): the selection's entries grayed, Close.
        let rows = file_rows(&state(&[], false));
        assert_eq!(labels(&rows), ["Create &Shortcut", "&Delete", "Rena&me", "P&roperties", "-", "&Close"]);
        assert!(rows[..4].iter().all(|r| r.entry.disabled));
        // A drive selected (-mc-menu-file-drive): Open (bold), Explore; Delete and Rename grayed.
        let rows = file_rows(&state(&[ItemKind::Drive], false));
        assert_eq!(labels(&rows), ["&Open", "&Explore", "-", "Create &Shortcut", "&Delete", "Rena&me", "P&roperties", "-", "&Close"]);
        assert!(rows[0].entry.bold);
        assert!(rows[4].entry.disabled && rows[5].entry.disabled && !rows[6].entry.disabled);
        // A folder in a folder of files (-c-menu-file-folder): New after the selection's entries.
        let rows = file_rows(&state(&[ItemKind::Folder], true));
        assert_eq!(labels(&rows)[..5], ["&Open", "&Explore", "-", "Ne&w", "-"]);
        // A file (-c-menu-file-file): no Explore.
        let rows = file_rows(&state(&[ItemKind::File], true));
        assert_eq!(labels(&rows)[..4], ["&Open", "-", "Ne&w", "-"]);
        // Nothing selected in a folder of files (-c-menu-file-none): New first.
        assert_eq!(labels(&file_rows(&state(&[], true)))[0], "Ne&w");
        assert_eq!(rows.last().unwrap().help, "Closes the window.");
    }

    #[test]
    fn a_locked_drive_has_unlock_drive_in_the_file_menu_of_98_and_2000() {
        for era in [Era::Win98, Era::Win2000] {
            let rows = file_rows(&State { era, ..state(&[ItemKind::LockedDrive], false) });
            assert_eq!(labels(&rows)[..4], ["&Open", "&Explore", crate::bitlocker::UNLOCK_LABEL, "-"], "{era:?}");
            assert_eq!(rows[2].command, Some(Command::Shared(DesktopCommand::UnlockDrive)));
            assert!(rows[0].entry.bold && !rows[2].entry.bold && !rows[2].entry.disabled);
            // A drive that reads, and two locked drives at once: no such entry.
            for kinds in [&[ItemKind::Drive][..], &[ItemKind::LockedDrive, ItemKind::LockedDrive]] {
                assert!(!file_rows(&State { era, ..state(kinds, false) }).iter().any(|r| r.command == Some(Command::Shared(DesktopCommand::UnlockDrive))));
            }
        }
        // Windows 95's File menu stays as its Reference PC's.
        let rows = file_rows(&state(&[ItemKind::LockedDrive], false));
        assert!(!rows.iter().any(|r| r.command == Some(Command::Shared(DesktopCommand::UnlockDrive))));
    }

    #[test]
    fn edit_view_and_the_empty_area_hold_what_works() {
        let s = State { can_paste: true, ..state(&[ItemKind::File], true) };
        let edit = edit_rows(&s);
        assert_eq!(
            labels(&edit),
            ["&Undo\tCtrl+Z", "-", "Cu&t\tCtrl+X", "&Copy\tCtrl+C", "&Paste\tCtrl+V", "Paste &Shortcut", "-", "Select &All\tCtrl+A", "&Invert Selection"]
        );
        assert!(edit[0].entry.disabled, "nothing to undo: grayed");
        assert!(edit[2..6].iter().all(|r| !r.entry.disabled));
        // My Computer: nothing to cut, nothing pasted into it.
        let edit = edit_rows(&State { can_paste: true, ..state(&[ItemKind::Drive], false) });
        assert!(edit[2..6].iter().all(|r| r.entry.disabled));
        // Something to take back: its word, enabled, its status bar text; also on the empty area.
        let step = crate::drag::Step::moved_unproven(vec![("C:\\B\\a3".into(), "C:\\A\\a3".into())]);
        let s2 = State { era: Era::Win2000, undo: Some((step.label(Era::Win2000), step.help())), ..s.clone() };
        let edit = edit_rows(&s2);
        assert_eq!(edit[0].entry.label, "&Undo Move\tCtrl+Z");
        assert!(!edit[0].entry.disabled);
        assert_eq!(edit[0].help, "Undo Move of 'a3'");
        assert!(background_rows(&s2).iter().any(|r| r.command == Some(Command::Undo)));
        assert!(!background_rows(&s).iter().any(|r| r.command == Some(Command::Undo)));
        let view = view_rows(&s);
        const VIEWS: [&str; 4] = ["Lar&ge Icons", "S&mall Icons", "&List", "&Details"];
        assert_eq!(labels(&view), [&["Status &Bar", "-"][..], &VIEWS, &["-", "Arrange &Icons", "Lin&e up Icons", "-", "&Refresh"]].concat());
        assert_eq!(view[0].entry.mark, Some(Mark::Check));
        assert_eq!(view[2].entry.mark, Some(Mark::Bullet));
        assert_eq!(view[3].entry.mark, None);
        assert_eq!(view[4].help, "Displays items in a list.");
        let details = view_rows(&State { mode: ViewMode::Details, ..s.clone() });
        assert_eq!(details[5].entry.mark, Some(Mark::Bullet), "the dot on the view shown");
        assert_eq!(details[5].command, Some(Command::View(ViewMode::Details)));
        // My Computer has Arrange Icons and Line up Icons too (brief 103).
        assert_eq!(labels(&view_rows(&state(&[], false))), [&["Status &Bar", "-"][..], &VIEWS, &["-", "Arrange &Icons", "Lin&e up Icons", "-", "&Refresh"]].concat());
        // The empty area's menu: View first (95: `*-view-v1-details-rmenu`).
        let back = background_rows(&state(&[], true));
        assert_eq!(labels(&back), ["&View", "-", "Arrange &Icons", "Lin&e up Icons", "-", "&Paste", "Paste &Shortcut", "-", "Ne&w", "-", "P&roperties"]);
        assert!(back[5].entry.disabled, "nothing on the clipboard");
        assert_eq!(labels(&sub_rows(&s, Sub::Views)), VIEWS);
        let back = background_rows(&state(&[], false));
        assert_eq!(
            labels(&back),
            ["&View", "-", "Arrange &Icons", "Lin&e up Icons", "-", "&Paste", "Paste &Shortcut", "-", "P&roperties"],
            "My Computer (`win95-truecolor-arrange-mc-large-rmenu`)"
        );
        assert_eq!(opens(&background_rows(&state(&[], true)), 0), Some(Sub::Views));
        assert_eq!(opens(&background_rows(&state(&[], true)), 2), Some(Sub::Arrange));
        assert_eq!(background_rows(&state(&[], true))[3].command, Some(Command::Shared(D::LineUp)));
        let new = sub_rows(&s, Sub::New);
        assert_eq!(new[0].command, Some(Command::Shared(D::NewFolder)));
        assert_eq!(new[0].help, "Creates a new, empty folder.");
        assert_eq!(sub_rows(&s, Sub::Arrange)[5].command, Some(Command::Shared(D::AutoArrange)));
    }

    /// Brief 103, the survey's part 1: Arrange Icons in My Computer (by Drive Letter, by Type, by
    /// Size, by Free Space) and in a folder (by Name, by Type, by Size, by Date), a line, Auto
    /// Arrange with its check mark while on; no "by ..." entry marked; Line up Icons and Auto
    /// Arrange grey in List and Details, Arrange's "by ..." never.
    #[test]
    fn arrange_icons_and_line_up_as_the_reference_pcs_have_them() {
        for era in Era::ALL {
            let mc = State { era, ..state(&[], false) };
            let rows = sub_rows(&mc, Sub::Arrange);
            assert_eq!(labels(&rows), ["by &Drive Letter", "by &Type", "by &Size", "by &Free Space", "-", "&Auto Arrange"], "{era:?}");
            assert_eq!(rows[0].command, Some(Command::Shared(D::Arrange(Arrange::Name))));
            assert_eq!(rows[3].command, Some(Command::Shared(D::Arrange(Arrange::Date))), "free space sorts as its header");
            assert_eq!(rows[0].help, "Sorts items alphabetically by name.", "`*-arrange-mc-large-menu-view-arrange`");
            assert_eq!(rows[3].help, "Sorts items by available free space");
            let folder = State { era, ..state(&[], true) };
            let rows = sub_rows(&folder, Sub::Arrange);
            assert_eq!(labels(&rows), ["by &Name", "by &Type", "by Si&ze", "by &Date", "-", "&Auto Arrange"], "{era:?}");
            assert!(rows.iter().all(|r| r.entry.mark.is_none()), "nothing marked while Auto Arrange is off");
            let on = sub_rows(&State { auto_arrange: true, ..folder.clone() }, Sub::Arrange);
            assert_eq!(on[5].entry.mark, Some(Mark::Check));
            assert!(on[..4].iter().all(|r| r.entry.mark.is_none()), "no mark on a \"by ...\" entry");
            for (mode, free) in [(ViewMode::Large, true), (ViewMode::Small, true), (ViewMode::List, false), (ViewMode::Details, false)] {
                for s in [State { mode, ..mc.clone() }, State { mode, ..folder.clone() }] {
                    let arrange = sub_rows(&s, Sub::Arrange);
                    assert!(arrange[..4].iter().all(|r| !r.entry.disabled), "{era:?} {mode:?}: by ... always");
                    assert_eq!(arrange[5].entry.disabled, !free, "{era:?} {mode:?}: Auto Arrange");
                    let view = view_rows(&s);
                    let line_up = view.iter().find(|r| r.command == Some(Command::Shared(D::LineUp))).expect("Line up Icons");
                    assert_eq!(line_up.entry.disabled, !free, "{era:?} {mode:?}: Line up Icons");
                    assert_eq!(line_up.entry.label, if era == Era::Win95 { "Lin&e up Icons" } else { "Line &Up Icons" });
                    let back = background_rows(&s);
                    assert!(back.iter().any(|r| r.command == Some(Command::Shared(D::LineUp)) && r.entry.disabled == !free));
                }
            }
        }
    }

    #[test]
    fn windows_98_has_a_go_menu_and_lists_the_way_down() {
        let nav = Nav { back: true, forward: false, up: true, chain: vec!["My Computer".into(), "(C:)".into(), "Windows".into()], at_my_computer: false };
        let s = State { era: Era::Win98, nav, ..state(&[], true) };
        assert_eq!(titles(Era::Win98), ["&File", "&Edit", "&View", "&Go"]);
        assert_eq!(title_help(Era::Win98, 3), "Contains commands for browsing to various pages.");
        // `windows-menu-file-none`: New, the selection's entries, the places (Windows ticked), Close.
        let file = file_rows(&s);
        assert_eq!(
            labels(&file),
            ["&New", "-", "Create &Shortcut", "&Delete", "Rena&me", "P&roperties", "-", "My Computer", "(C:)", "Windows", "-", "&Close"]
        );
        assert_eq!(file[9].entry.mark, Some(Mark::Check));
        assert_eq!(file[8].command, Some(Command::Chain(1)));
        let go = go_rows(&s);
        assert_eq!(labels(&go), ["&Back\tAlt+Left Arrow", "&Forward\tAlt+Right Arrow", "&Up One Level", "-", "My &Computer"]);
        assert!(!go[0].entry.disabled && go[1].entry.disabled);
        assert_eq!(
            labels(&background_rows(&s)),
            ["&View", "-", "Arrange &Icons", "Line &Up Icons", "-", "R&efresh", "-", "&Paste", "Paste &Shortcut", "-", "Ne&w", "-", "P&roperties"]
        );
    }

    /// XP's menu band: XP's six titles; Favorites greyed with its "(Empty)" row, Tools 2000's Folder
    /// Options, Help its two commands; the classic looks' titles unchanged.
    #[test]
    fn windows_xp_has_favorites_and_help() {
        let s = State { era: Era::Win2000, xp: true, ..state(&[], false) };
        assert_eq!(titles_in(Era::Win2000, true), ["&File", "&Edit", "&View", "F&avorites", "&Tools", "&Help"]);
        assert_eq!(titles_in(Era::Win2000, false), titles(Era::Win2000));
        let fav = bar_rows(&s, 3);
        assert_eq!(labels(&fav), ["&Add to Favorites...", "&Organize Favorites...", "-", "(Empty)"]);
        assert!(fav.iter().all(|r| r.command.is_none() && (r.entry.disabled || r.entry.kind == EntryKind::Separator)));
        assert_eq!(bar_rows(&s, 4)[0].command, Some(Command::FolderOptions));
        let help = bar_rows(&s, 5);
        assert_eq!(labels(&help), ["&Help and Support Center", "-", "&About Windows"]);
        assert_eq!((help[0].command, help[2].command), (Some(Command::HelpAndSupport), Some(Command::AboutWindows)));
        assert_eq!(labels(&bar_rows(&s, 0)), labels(&file_rows(&s)));
        assert_eq!((title_help_in(Era::Win2000, true, 2), title_help_in(Era::Win2000, true, 5)), (title_help(Era::Win2000, 2), ""));
    }

    #[test]
    fn windows_2000_keeps_go_to_under_view() {
        let s = State { era: Era::Win2000, nav: Nav { at_my_computer: true, ..Nav::default() }, ..state(&[], false) };
        assert_eq!(titles(Era::Win2000), ["&File", "&Edit", "&View", "&Tools"]);
        assert_eq!(bar_rows(&s, 3)[0].command, Some(Command::FolderOptions));
        let view = view_rows(&s);
        assert_eq!(
            labels(&view),
            ["Status &Bar", "-", "Lar&ge Icons", "S&mall Icons", "&List", "&Details", "-", "Arrange &Icons", "Line &Up Icons", "-", "G&o To", "&Refresh"]
        );
        assert_eq!(opens(&view, 10), Some(Sub::GoTo));
        // The empty area's: Refresh right under Line Up Icons (`win2000-truecolor-arrange-mc-large-rmenu`).
        assert_eq!(labels(&background_rows(&s)), ["&View", "-", "Arrange &Icons", "Line &Up Icons", "R&efresh", "-", "&Paste", "Paste &Shortcut", "-", "P&roperties"]);
        let go = sub_rows(&s, Sub::GoTo);
        assert_eq!(go[4].entry.mark, Some(Mark::Check), "My Computer ticked while shown");
        assert!(go[0].entry.disabled && go[2].entry.disabled);
        assert_eq!(labels(&file_rows(&s)), ["Create &Shortcut", "&Delete", "Rena&me", "P&roperties", "-", "&Close"], "no list of places");
    }
}
