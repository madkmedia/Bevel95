//! The right-click menu on an item of the Start menu (GitHub issue 95): each Windows' own entries, in
//! its own words, order and groups, read off the Reference PCs (docs/theme-spec.md, "The menu on a
//! Start menu item"). Windows 95 and 3.1 had none, so those looks have none (`Look::of`).
//!
//! An entry shows only when it does what it says (`Works`, found by the platform for the very item
//! under the pointer): never grayed, never one that does nothing. So a program without a shortcut
//! file (a Store app, one of Bevel95's own) has no Delete or Rename, and an item with nothing left has
//! no menu. Left out in every look: Send To, Quick View, Find/Search, Sort by Name (no order of the
//! person's own is kept, the menu is always by name), Share, Restore previous versions, Include in
//! library, Show on Desktop, Manage, Map/Disconnect Network Drive; XP's Run as... (another user's
//! password through a shortcut is not reliable on today's Windows); Pin to Start Menu in Vista and 7
//! (their menus here have no pinned part); Remove from this list.
//!
//! The menu's words pass through `tr`; its access keys are the PCs' for 98, 2000 and XP and
//! PROVISIONAL for Vista and 7 (their menus showed none to a mouse).

pub mod rename;

use crate::fb::Rect;
use crate::language::tr;
use crate::paint::{Menu, MenuEntry};
use crate::scale::Scale;
use crate::theme::{BarStyle, Era};

/// Whose menu it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Win98,
    Win2000,
    Xp,
    Vista,
    Seven,
}

impl Look {
    pub const ALL: [Look; 5] = [Look::Win98, Look::Win2000, Look::Xp, Look::Vista, Look::Seven];

    /// The look's menu; `None` where that Windows' Start menu had none: 95 (a right click only lit the
    /// entry) and 3.1.
    pub fn of(era: Era, style: BarStyle) -> Option<Look> {
        match style {
            BarStyle::Xp => Some(Look::Xp),
            BarStyle::Vista => Some(Look::Vista),
            BarStyle::Seven => Some(Look::Seven),
            BarStyle::Classic => match era {
                Era::Win95 => None,
                Era::Win98 => Some(Look::Win98),
                Era::Win2000 => Some(Look::Win2000),
            },
            _ => None,
        }
    }

    /// Vista's and 7's All Programs opens its folders in place: a folder's default is Expand.
    fn in_place(self) -> bool {
        matches!(self, Look::Vista | Look::Seven)
    }
}

/// What was right-clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A program of the Programs menu (All Programs).
    Program,
    /// A folder of it; `open`: opened in place now (Vista, 7).
    Folder { open: bool },
    /// XP's pinned programs, above the line.
    Pinned,
    /// The programs started most often (XP, Vista, 7).
    Often,
    /// The right column: a folder of the person's (Documents, Pictures, Music).
    Documents,
    /// The right column: the person's own name (Vista, 7).
    Person,
    /// The right column: (My) Computer.
    Computer,
    /// The right column: Control Panel.
    ControlPanel,
}

/// What an entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// A folder of Vista's or 7's All Programs opened or closed in place, as a click does.
    Expand,
    /// As a click on the item; on a folder of the Programs menu: a folder window of it.
    Open,
    OpenAllUsers,
    Explore,
    ExploreAllUsers,
    RunAsAdmin,
    OpenFileLocation,
    PinToTaskbar,
    UnpinFromTaskbar,
    /// XP: among the pinned programs.
    PinToStart,
    UnpinFromStart,
    /// Vista.
    AddToQuickLaunch,
    Cut,
    Copy,
    CreateShortcut,
    Delete,
    Rename,
    Properties,
}

/// What works on the item, as found when the menu opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Works {
    /// It is a real shortcut (or program) file, or one real folder, in the person's or the all-users
    /// Start Menu folders: Cut, Copy, Delete, Rename.
    pub file: bool,
    /// Its file may be copied though it is not in those folders (XP's pinned programs).
    pub copy: bool,
    /// `file`, and in the person's own folder, where a new shortcut may be made: Create Shortcut.
    pub own_folder: bool,
    /// No program the menu hides may be in it, and Windows does not count on it. (A folder's other files,
    /// which no Start menu lists, go to the Recycle Bin with it, as in Windows; the question says "all
    /// its contents".)
    pub deletable: bool,
    /// Its name on the disk is the name shown, so a new name shows.
    pub renamable: bool,
    /// A program Windows can start elevated.
    pub admin: bool,
    /// The program's file is known: Open file location.
    pub location: bool,
    /// Whether it is pinned (7's taskbar, XP's Start menu, Vista's Quick Launch); `None`: it cannot be.
    pub pinned: Option<bool>,
    /// The folder is there on the disk: in the person's folder, in the all-users one.
    pub yours: bool,
    pub all_users: bool,
    /// Windows can show its Properties.
    pub properties: bool,
}

use Command::*;

/// Each look's entries for `kind`, every one of that Windows' that Bevel95 can do, in its groups.
fn groups(look: Look, kind: Kind, works: &Works) -> Vec<Vec<Command>> {
    let both = works.yours && works.all_users;
    match (look, kind) {
        (Look::Win98, Kind::Program) => vec![vec![Open], vec![Cut, Copy], vec![CreateShortcut, Delete], vec![Properties]],
        (Look::Win98, Kind::Folder { .. }) => vec![vec![Open, Explore], vec![Cut, Copy], vec![CreateShortcut, Delete], vec![Properties]],
        (Look::Win2000, Kind::Program) => vec![vec![Open], vec![Cut, Copy], vec![CreateShortcut, Delete, Rename], vec![Properties]],
        (Look::Xp, Kind::Program) => {
            vec![vec![Open, PinToStart, UnpinFromStart], vec![Cut, Copy], vec![CreateShortcut, Delete, Rename], vec![Properties]]
        }
        (Look::Win2000 | Look::Xp, Kind::Folder { .. }) => {
            vec![vec![Open, OpenAllUsers, Explore, ExploreAllUsers], vec![Delete, Rename], vec![Properties]]
        }
        (Look::Xp, Kind::Pinned | Kind::Often) => {
            vec![vec![Open, PinToStart, UnpinFromStart], vec![Copy], vec![Rename], vec![Properties]]
        }
        (Look::Vista, Kind::Program) => vec![
            vec![Open, RunAsAdmin, OpenFileLocation, AddToQuickLaunch],
            vec![Cut, Copy],
            vec![Delete, Rename],
            vec![Properties],
        ],
        // (Vista's own order in its list of programs: the location before Run as administrator)
        (Look::Vista, Kind::Often) => {
            vec![vec![Open, OpenFileLocation, RunAsAdmin, AddToQuickLaunch], vec![Copy], vec![Rename], vec![Properties]]
        }
        (Look::Seven, Kind::Program) => vec![
            vec![Open, RunAsAdmin, OpenFileLocation, PinToTaskbar, UnpinFromTaskbar],
            vec![Cut, Copy],
            vec![Delete, Rename],
            vec![Properties],
        ],
        (Look::Seven, Kind::Often) => vec![vec![Open, RunAsAdmin], vec![PinToTaskbar, UnpinFromTaskbar], vec![Properties]],
        (Look::Vista | Look::Seven, Kind::Folder { .. }) if both => {
            vec![vec![Expand], vec![Open, OpenAllUsers, Explore, ExploreAllUsers], vec![Delete, Rename], vec![Properties]]
        }
        (Look::Vista, Kind::Folder { .. }) => {
            vec![vec![Expand], vec![Explore, Open], vec![Cut, Copy], vec![Delete, Rename], vec![Properties]]
        }
        (Look::Seven, Kind::Folder { .. }) => vec![vec![Expand], vec![Open], vec![Cut, Copy], vec![Delete, Rename], vec![Properties]],
        (Look::Xp | Look::Vista, Kind::Documents | Kind::Computer) => vec![vec![Open, Explore], vec![Properties]],
        (Look::Seven, Kind::Documents | Kind::Computer) => vec![vec![Open], vec![Properties]],
        (Look::Vista, Kind::Person) => vec![vec![Open, Explore]],
        (Look::Seven, Kind::Person) => vec![vec![Open], vec![Properties]],
        (Look::Xp, Kind::ControlPanel) => vec![vec![Open, Explore]],
        (Look::Vista | Look::Seven, Kind::ControlPanel) => vec![vec![Open]],
        // The classic Start menus have no such rows.
        (Look::Win98 | Look::Win2000, _) | (Look::Xp, Kind::Person) | (Look::Vista | Look::Seven, Kind::Pinned) => Vec::new(),
    }
}

/// Whether `command` works on the item.
fn holds(command: Command, kind: Kind, works: &Works) -> bool {
    let folder = matches!(kind, Kind::Folder { .. });
    let column = matches!(kind, Kind::Documents | Kind::Person | Kind::Computer | Kind::ControlPanel);
    match command {
        Expand => folder,
        Open | Explore if folder => works.yours || works.all_users,
        Open => true,
        Explore => column,
        // (with one of the two only, Open and Explore show that one)
        OpenAllUsers | ExploreAllUsers => works.yours && works.all_users,
        RunAsAdmin => works.admin,
        OpenFileLocation => works.location,
        PinToTaskbar | PinToStart | AddToQuickLaunch => works.pinned == Some(false),
        UnpinFromTaskbar | UnpinFromStart => works.pinned == Some(true),
        Cut => works.file && works.deletable,
        Copy => works.file || works.copy,
        CreateShortcut => works.file && works.own_folder,
        Delete => works.file && works.deletable,
        Rename => works.file && works.renamable,
        Properties => works.properties,
    }
}

/// The menu's commands, `None` for a separator; empty: the item has no menu.
pub fn entries(look: Look, kind: Kind, works: &Works) -> Vec<Option<Command>> {
    let mut out: Vec<Option<Command>> = Vec::new();
    for group in groups(look, kind, works) {
        let shown: Vec<Command> = group.into_iter().filter(|&c| holds(c, kind, works)).collect();
        if shown.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(None);
        }
        out.extend(shown.into_iter().map(Some));
    }
    out
}

/// The entry's words in `look`.
pub fn label(look: Look, kind: Kind, command: Command) -> &'static str {
    match command {
        Expand if matches!(kind, Kind::Folder { open: true }) => tr("Coll&apse"),
        Expand => tr("Exp&and"),
        Open => tr("&Open"),
        // (7 wrote "all users" small)
        OpenAllUsers if look == Look::Seven => tr("O&pen all users"),
        OpenAllUsers => tr("O&pen All Users"),
        Explore => tr("&Explore"),
        ExploreAllUsers if look == Look::Seven => tr("E&xplore all users"),
        ExploreAllUsers => tr("E&xplore All Users"),
        RunAsAdmin => tr("Run as &administrator"),
        OpenFileLocation => tr("Open f&ile location"),
        PinToTaskbar => tr("Pin to Tas&kbar"),
        UnpinFromTaskbar => tr("Unpin from Tas&kbar"),
        PinToStart => tr("P&in to Start menu"),
        UnpinFromStart => tr("Unp&in from Start menu"),
        AddToQuickLaunch => tr("Add to &Quick Launch"),
        Cut => tr("Cu&t"),
        Copy => tr("&Copy"),
        CreateShortcut => tr("Create &Shortcut"),
        Delete => tr("&Delete"),
        Rename => tr("Rena&me"),
        Properties => tr("P&roperties"),
    }
}

/// The menu itself: the first entry (the item's default) in bold, as every one of these Windows showed
/// it.
pub fn menu(look: Look, kind: Kind, works: &Works) -> Menu {
    let list = entries(look, kind, works)
        .into_iter()
        .map(|e| match e {
            Some(c) => MenuEntry { bold: is_default(look, kind, c), ..MenuEntry::item(label(look, kind, c), None) },
            None => MenuEntry::separator(),
        })
        .collect();
    Menu { explorer_bold: true, ..Menu::new(list) }
}

/// What a click on the item does: Expand on a folder of Vista's and 7's list, else Open.
fn is_default(look: Look, kind: Kind, command: Command) -> bool {
    let folder = matches!(kind, Kind::Folder { .. });
    command == if look.in_place() && folder { Expand } else { Open }
}

/// Where the menu, `size` large, opens for Shift+F10 or the menu key (the 2000 and XP PCs), in screen
/// pixels: under a folder's entry; on a program of a menu that folds out beside that menu, its foot
/// level with the entry's; on a row of XP's, Vista's and 7's Start menu itself (`row`) from the row's
/// middle, a little in. Kept in `room`.
pub fn place_by_key(menu: Rect, entry: Rect, row: bool, folder: bool, size: (i32, i32), scale: Scale, room: Rect) -> (i32, i32) {
    let (w, h) = size;
    let (x, y) = if row {
        (entry.x + scale.len(26), entry.y + entry.h / 2)
    } else if folder {
        (entry.x + scale.len(2), entry.bottom())
    } else {
        (menu.right() - scale.len(1), entry.bottom() - h)
    };
    crate::layout::place_popup(x, y.max(room.y), w, h, room)
}

/// What entry `index` of `menu` does.
pub fn command_at(look: Look, kind: Kind, works: &Works, index: usize) -> Option<Command> {
    entries(look, kind, works).get(index).copied().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything works on it.
    const ALL: Works = Works {
        file: true,
        copy: true,
        own_folder: true,
        deletable: true,
        renamable: true,
        admin: true,
        location: true,
        pinned: Some(false),
        yours: true,
        all_users: false,
        properties: true,
    };

    fn words(look: Look, kind: Kind, works: &Works) -> String {
        let one = |e: &MenuEntry| if e.label.is_empty() { "-".to_string() } else { crate::text::split_access_key(&e.label).0 };
        menu(look, kind, works).entries.iter().map(one).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn windows_95_and_31_have_no_such_menu() {
        assert_eq!(Look::of(Era::Win95, BarStyle::Classic), None);
        assert_eq!(Look::of(Era::Win95, BarStyle::Win31), None);
        assert_eq!(Look::of(Era::Win98, BarStyle::Classic), Some(Look::Win98));
        // The later styles run over the 2000 look.
        assert_eq!(Look::of(Era::Win2000, BarStyle::Classic), Some(Look::Win2000));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Xp), Some(Look::Xp));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Vista), Some(Look::Vista));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Seven), Some(Look::Seven));
    }

    /// The PCs' menus on a program, less what is left out.
    #[test]
    fn a_program_has_its_windows_own_entries() {
        let said = [
            (Look::Win98, "Open, -, Cut, Copy, -, Create Shortcut, Delete, -, Properties"),
            (Look::Win2000, "Open, -, Cut, Copy, -, Create Shortcut, Delete, Rename, -, Properties"),
            (Look::Xp, "Open, Pin to Start menu, -, Cut, Copy, -, Create Shortcut, Delete, Rename, -, Properties"),
            (
                Look::Vista,
                "Open, Run as administrator, Open file location, Add to Quick Launch, -, Cut, Copy, -, Delete, Rename, -, Properties",
            ),
            (Look::Seven, "Open, Run as administrator, Open file location, Pin to Taskbar, -, Cut, Copy, -, Delete, Rename, -, Properties"),
        ];
        for (look, want) in said {
            assert_eq!(words(look, Kind::Program, &ALL), want, "{look:?}");
        }
        let pinned = Works { pinned: Some(true), ..ALL };
        assert!(words(Look::Seven, Kind::Program, &pinned).contains("Open file location, Unpin from Taskbar, -"));
        assert!(words(Look::Xp, Kind::Program, &pinned).starts_with("Open, Unpin from Start menu, -"));
        assert!(!words(Look::Vista, Kind::Program, &pinned).contains("Quick Launch"), "it is there already");
        assert_eq!(words(Look::Seven, Kind::Often, &ALL), "Open, Run as administrator, -, Pin to Taskbar, -, Properties");
        assert_eq!(words(Look::Vista, Kind::Often, &ALL), "Open, Open file location, Run as administrator, Add to Quick Launch, -, Copy, -, Rename, -, Properties");
        assert_eq!(words(Look::Xp, Kind::Often, &ALL), "Open, Pin to Start menu, -, Copy, -, Rename, -, Properties");
        assert_eq!(
            words(Look::Xp, Kind::Pinned, &Works { copy: true, pinned: Some(true), properties: true, ..Works::default() }),
            "Open, Unpin from Start menu, -, Copy, -, Properties"
        );
    }

    #[test]
    fn a_folder_opens_what_is_on_the_disk() {
        let both = Works { all_users: true, file: false, deletable: false, renamable: false, ..ALL };
        assert_eq!(words(Look::Win98, Kind::Folder { open: false }, &ALL), "Open, Explore, -, Cut, Copy, -, Create Shortcut, Delete, -, Properties");
        for look in [Look::Win2000, Look::Xp] {
            assert_eq!(words(look, Kind::Folder { open: false }, &ALL), "Open, Explore, -, Delete, Rename, -, Properties");
            assert_eq!(
                words(look, Kind::Folder { open: false }, &both),
                "Open, Open All Users, Explore, Explore All Users, -, Properties",
                "in both folders at once: neither Delete nor Rename"
            );
        }
        let closed = Kind::Folder { open: false };
        assert_eq!(words(Look::Vista, closed, &ALL), "Expand, -, Explore, Open, -, Cut, Copy, -, Delete, Rename, -, Properties");
        assert_eq!(words(Look::Seven, closed, &ALL), "Expand, -, Open, -, Cut, Copy, -, Delete, Rename, -, Properties");
        assert_eq!(words(Look::Seven, closed, &both), "Expand, -, Open, Open all users, Explore, Explore all users, -, Properties");
        assert_eq!(words(Look::Vista, closed, &both), "Expand, -, Open, Open All Users, Explore, Explore All Users, -, Properties");
        assert!(words(Look::Seven, Kind::Folder { open: true }, &ALL).starts_with("Collapse, -"));
        // A folder that is only Bevel95's own (nothing on the disk): no menu, or only its opening.
        let none = Works::default();
        assert!(entries(Look::Win2000, closed, &none).is_empty());
        assert_eq!(entries(Look::Seven, closed, &none), [Some(Expand)]);
    }

    #[test]
    fn the_right_column_has_what_works() {
        let works = Works { properties: true, ..Works::default() };
        assert_eq!(words(Look::Xp, Kind::Documents, &works), "Open, Explore, -, Properties");
        assert_eq!(words(Look::Vista, Kind::Computer, &works), "Open, Explore, -, Properties");
        assert_eq!(words(Look::Seven, Kind::Documents, &works), "Open, -, Properties");
        assert_eq!(words(Look::Vista, Kind::Person, &works), "Open, Explore");
        assert_eq!(words(Look::Xp, Kind::ControlPanel, &Works::default()), "Open, Explore");
        assert_eq!(words(Look::Seven, Kind::ControlPanel, &Works::default()), "Open");
    }

    /// A Store app, or one of Bevel95's own programs, has no file in the Start Menu folders: nothing
    /// that would touch one is offered, in any look.
    #[test]
    fn an_item_without_a_file_is_never_cut_deleted_or_renamed() {
        let risky = [Cut, Copy, CreateShortcut, Delete, Rename];
        for look in Look::ALL {
            for kind in [Kind::Program, Kind::Folder { open: false }, Kind::Often, Kind::Pinned, Kind::Documents, Kind::Person, Kind::Computer] {
                let app = Works { admin: true, pinned: Some(false), properties: true, deletable: true, renamable: true, own_folder: true, ..Works::default() };
                let list = entries(look, kind, &app);
                assert!(!list.iter().flatten().any(|c| risky.contains(c)), "{look:?} {kind:?}: {list:?}");
            }
            // The right column's places are never cut, deleted or renamed, whatever is said of them.
            for kind in [Kind::Documents, Kind::Person, Kind::Computer, Kind::ControlPanel] {
                assert!(!entries(look, kind, &ALL).iter().flatten().any(|c| risky.contains(c)), "{look:?} {kind:?}");
            }
        }
        // What may not be deleted is not cut either (the next Paste would take it away).
        let kept = Works { deletable: false, ..ALL };
        let list = entries(Look::Win98, Kind::Folder { open: false }, &kept);
        assert!(!list.contains(&Some(Delete)) && !list.contains(&Some(Cut)) && list.contains(&Some(Copy)));
    }

    /// The painted entries and the commands go together; one bold default; no line at an end or twice.
    #[test]
    fn entries_and_commands_line_up() {
        let kinds = [Kind::Program, Kind::Folder { open: false }, Kind::Folder { open: true }, Kind::Pinned, Kind::Often, Kind::Documents, Kind::Person, Kind::Computer, Kind::ControlPanel];
        for look in Look::ALL {
            for kind in kinds {
                for bits in 0u32..2048 {
                    let bit = |n: u32| bits >> n & 1 == 1;
                    let works = Works {
                        file: bit(0), copy: bit(1), own_folder: bit(2), deletable: bit(3), renamable: bit(4), admin: bit(5),
                        location: bit(6), pinned: [None, Some(false), Some(true), Some(true)][(bits >> 7 & 3) as usize],
                        yours: bit(9), all_users: bit(10), properties: bit(0),
                    };
                    let (list, m) = (entries(look, kind, &works), menu(look, kind, &works));
                    assert_eq!(list.len(), m.entries.len());
                    if list.is_empty() {
                        continue;
                    }
                    assert!(list[0].is_some() && list.last().unwrap().is_some());
                    assert!(list.windows(2).all(|w| w[0].is_some() || w[1].is_some()), "two lines together");
                    for (i, e) in m.entries.iter().enumerate() {
                        assert_eq!(command_at(look, kind, &works, i).is_none(), e.kind == crate::paint::EntryKind::Separator);
                    }
                    assert!(m.entries.iter().filter(|e| e.bold).count() <= 1);
                }
                let full = menu(look, kind, &ALL);
                if !full.entries.is_empty() {
                    assert!(full.entries.iter().any(|e| e.bold), "{look:?} {kind:?}");
                }
            }
        }
    }

    /// In every language each menu's access keys are its own.
    #[test]
    fn access_keys_are_unique_in_every_language() {
        use crate::language::{Language, with_language};
        let both = Works { all_users: true, ..ALL };
        for lang in [Language::En].into_iter().chain(Language::TRANSLATED) {
            with_language(lang, || {
                for look in Look::ALL {
                    for kind in [Kind::Program, Kind::Folder { open: false }, Kind::Folder { open: true }, Kind::Pinned, Kind::Often, Kind::Documents] {
                        for works in [ALL, both, Works { pinned: Some(true), ..ALL }] {
                            let mut seen = std::collections::HashSet::new();
                            for e in menu(look, kind, &works).entries.iter().filter(|e| !e.label.is_empty()) {
                                let key = crate::text::access_letter(&e.label).unwrap_or_else(|| panic!("{lang:?}: no key in {}", e.label));
                                assert!(seen.insert(key), "{lang:?} {look:?} {kind:?}: {key} twice at {}", e.label);
                            }
                        }
                    }
                }
            });
        }
    }
}
