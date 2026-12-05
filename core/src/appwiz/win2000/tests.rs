use super::*;
use crate::appwiz::{Entry, Hive};

fn row(id: &str, name: &str, size_kb: Option<u32>, buttons: Buttons) -> Row {
    Row { id: id.into(), name: name.into(), size_kb, picture: None, buttons, support: matches!(buttons, Buttons::Pair { .. }) }
}

const PAIR: Buttons = Buttons::Pair { change: true, remove: true };
const SINGLE: Buttons = Buttons::Single { usable: true };

fn window(rows: Vec<Row>) -> AddRemove2000 {
    let mut s = AddRemove2000::new();
    s.set_rows(rows);
    s
}

fn three() -> Vec<Row> {
    vec![
        row("Machine\\{B}", "Beta Suite", Some(19_558), PAIR),
        row("User\\alpha", "alpha tool", None, SINGLE),
        row("Machine32\\gamma", "Gamma", Some(850), SINGLE),
    ]
}

#[test]
fn sizes_are_written_as_2000_wrote_them() {
    assert_eq!(size_text(19_558), "19.0MB");
    assert_eq!(size_text(19_600), "19.1MB");
    assert_eq!(size_text(850), "850KB");
    assert_eq!(size_text(1_000), "0.97MB");
    assert_eq!(size_text(2_500), "2.44MB");
    assert_eq!(size_text(150_000), "146MB");
    assert_eq!(size_text(3_000_000), "2.86GB");
}

#[test]
fn an_entrys_buttons_follow_2000s_rule() {
    let msi = Entry { key: "{12345678-1234-1234-1234-123456789ABC}".into(), hive: Some(Hive::Machine), display_name: Some("Tools".into()), windows_installer: true, estimated_size: Some(19_600), ..Entry::default() };
    let r = row_of(&msi);
    assert_eq!((r.buttons, r.support, r.size_kb), (PAIR, true, Some(19_600)));
    let no_modify = Entry { no_modify: true, ..msi.clone() };
    assert_eq!(row_of(&no_modify).buttons, Buttons::Pair { change: false, remove: true });
    let plain = Entry { key: "Plain".into(), display_name: Some("Plain".into()), uninstall_string: Some("notepad.exe".into()), ..Entry::default() };
    let r = row_of(&plain);
    assert_eq!((r.buttons, r.support, r.size_kb), (SINGLE, false, None));
    let with_change = Entry { modify_path: Some("setup.exe /modify".into()), ..plain.clone() };
    assert_eq!(row_of(&with_change).buttons, PAIR);
    let no_remove = Entry { no_remove: true, ..plain };
    assert_eq!(row_of(&no_remove).buttons, Buttons::Single { usable: false });
}

/// The first program is selected when the list is read, and the list has the keyboard: the band
/// shows its buttons; the other rows are plain.
#[test]
fn the_first_program_is_selected_and_its_band_has_the_buttons() {
    let s = window(three());
    assert_eq!(s.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["alpha tool", "Beta Suite", "Gamma"]);
    assert_eq!((s.chosen_id(), s.focus), (Some("User\\alpha"), Part::List));
    assert!(s.rect(Part::ChangeRemove).is_some() && s.rect(Part::Change).is_none());
    assert_eq!(s.rect(Part::Row(0)).map(|r| r.h), Some(BAND_H));
    assert_eq!(s.rect(Part::Row(1)).map(|r| r.h), Some(ROW_H));
    assert_eq!(s.tab_stops(), [Part::Place(0), Part::SortBox, Part::List, Part::ChangeRemove]);
}

/// Enter in the list never starts an uninstaller (the original's list had no default button,
/// tried on the Reference PC); with the focus on a button, Enter is that button; Esc closes nothing.
#[test]
fn enter_in_the_list_does_nothing() {
    let mut s = window(three());
    assert_eq!(s.enter(), Part::List);
    s.key(Key::Down, Mods::default());
    assert_eq!(s.chosen_id(), Some("Machine\\{B}"));
    assert_eq!(s.enter(), Part::List, "a Windows Installer program selected: still nothing");
    s.set_focus(Part::Remove);
    assert_eq!(s.enter(), Part::Remove);
    s.set_focus(Part::List);
    assert_eq!(s.enter(), Part::List);
    assert_eq!(s.escape(), Part::List);
    // A reading keeps the focus in the list: Enter is still nothing.
    let rows = s.rows.clone();
    s.set_rows(rows);
    assert_eq!((s.enter(), s.chosen_id()), (Part::List, Some("Machine\\{B}")));
}

/// The selection follows the entry's identity across a reading, never its row or name.
#[test]
fn the_selection_follows_the_identity_across_a_reading() {
    let mut s = window(vec![row("Machine\\a", "Tool", None, SINGLE), row("User\\a", "Tool", None, PAIR)]);
    s.key(Key::End, Mods::default());
    assert_eq!(s.chosen_id(), Some("User\\a"));
    s.set_rows(vec![row("User\\a", "Tool", None, PAIR), row("Machine\\a", "Tool", None, SINGLE)]);
    assert_eq!(s.chosen_id(), Some("User\\a"));
    // Gone: the first row is selected, never the other "Tool" taken for it by name.
    s.set_rows(vec![row("Machine\\x", "Other", None, SINGLE), row("Machine\\a", "Tool", None, SINGLE)]);
    assert_eq!(s.chosen_id(), Some("Machine\\x"));
}

/// While its uninstaller may still run an entry's buttons are grayed, Alt+C does nothing, and a
/// focus on them goes to the list; other entries stay usable.
#[test]
fn a_busy_entry_is_grayed() {
    let mut s = window(three());
    s.key(Key::Down, Mods::default());
    s.set_focus(Part::Remove);
    s.set_busy(vec!["Machine\\{B}".into()]);
    assert!(!s.enabled(Part::Change) && !s.enabled(Part::Remove));
    assert_eq!(s.focus, Part::List);
    assert_eq!(s.access('r'), Vec::new());
    assert_eq!(s.access('c'), Vec::new());
    s.key(Key::Down, Mods::default());
    assert!(s.enabled(Part::ChangeRemove), "another entry can be started");
    assert_eq!(s.access('c'), vec![Effect::Activate(Part::ChangeRemove)]);
    s.set_rows(vec![row("Machine32\\gamma", "Gamma", Some(850), SINGLE)]);
    assert!(s.busy.is_empty(), "gone from the list: no longer busy");
}

#[test]
fn sort_by_size_puts_the_largest_first_and_keeps_the_selection() {
    let mut s = window(three());
    s.key(Key::Down, Mods::default());
    s.set_focus(Part::SortBox);
    s.key(Key::Down, Mods::default());
    assert_eq!(s.sort, 1);
    assert_eq!(s.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Beta Suite", "Gamma", "alpha tool"]);
    assert_eq!(s.chosen_id(), Some("Machine\\{B}"));
    // Frequency Of Use and Date Last Used: nothing recorded, the names' order.
    s.key(Key::Down, Mods::default());
    assert_eq!(s.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["alpha tool", "Beta Suite", "Gamma"]);
    s.key(Key::End, Mods::default());
    assert_eq!(s.sort, 3);
    // The list opened with Alt+Down, a choice made with the keys.
    assert!(s.alt_key(Key::Down));
    assert_eq!(s.sort_open, Some(3));
    s.key(Key::Up, Mods::default());
    s.key(Key::Enter, Mods::default());
    assert_eq!((s.sort, s.sort_open), (2, None));
}

#[test]
fn the_places_bar_changes_the_page_or_asks_the_platform() {
    let mut s = window(three());
    let r = s.rect(Part::Place(1)).unwrap();
    assert_eq!(s.hit(r.x + 5, r.y + 5), Some(Part::Place(1)));
    assert!(matches!(s.press(Some(Part::Place(1)), r.x, r.y), Press::Hold(Part::Place(1))));
    assert_eq!(s.release(Part::Place(1)), Vec::new());
    assert_eq!(s.page, Page::AddNew);
    assert_eq!(s.access('f'), vec![Effect::Activate(Part::CdFloppy)]);
    assert_eq!(s.release(Part::Place(2)), vec![Effect::Activate(Part::Place(2))]);
    assert_eq!(s.page, Page::AddNew, "Windows Components opens Windows' own, the page stays");
    s.set_focus(Part::Place(1));
    s.key(Key::Up, Mods::default());
    assert_eq!(s.space(), Vec::new());
    assert_eq!(s.page, Page::ChangeRemove);
    assert_eq!(s.focus, Part::List);
}

/// A long list scrolls by pixels; the keys keep the selected band in view.
#[test]
fn a_long_list_scrolls_and_keeps_the_band_in_view() {
    let rows: Vec<Row> = (0..60).map(|i| row(&format!("Machine\\p{i:02}"), &format!("Program {i:02}"), Some(1000 + i), SINGLE)).collect();
    let mut s = window(rows);
    assert!(s.scrolls());
    s.key(Key::End, Mods::default());
    let band = s.rect(Part::Row(59)).unwrap();
    assert_eq!(band.h, BAND_H);
    assert_eq!(band.bottom(), s.rows_area().bottom());
    assert!(s.rect(Part::ChangeRemove).is_some(), "its button shows and takes clicks");
    s.wheel(1000);
    assert_eq!(s.scroll, 0);
    assert!(s.rect(Part::ChangeRemove).is_none(), "scrolled away: nothing to click");
    s.key(Key::Home, Mods::default());
    assert_eq!(s.chosen_id(), Some("Machine\\p00"));
}

#[test]
fn an_empty_list_has_no_buttons_and_says_so_once_read() {
    let mut s = AddRemove2000::new();
    assert!(!s.read);
    s.set_rows(Vec::new());
    assert!(s.read && s.chosen_id().is_none());
    assert_eq!(s.tab_stops(), [Part::Place(0), Part::SortBox, Part::List]);
    assert_eq!(s.access('c'), Vec::new());
}

/// After 2000's own question the Windows Installer entry is removed with the basic interface;
/// Change and every other entry go as before.
#[test]
fn remove_after_the_question_uses_the_basic_interface() {
    use crate::appwiz::{Action, Files, Plan, plan};
    struct Disk;
    impl Files for Disk {
        fn is_file(&self, path: &str) -> bool {
            path.eq_ignore_ascii_case(r"C:\Windows\System32\notepad.exe")
        }
        fn system_folder(&self) -> String {
            r"C:\Windows\System32".into()
        }
        fn windows_folder(&self) -> String {
            r"C:\Windows".into()
        }
    }
    let msi = Entry { key: "{12345678-1234-1234-1234-123456789ABC}".into(), display_name: Some("Tools".into()), windows_installer: true, ..Entry::default() };
    let Plan::Start(l) = plan(&msi, Action::RemoveAsked, &Disk) else { panic!() };
    assert_eq!(l.arguments, "/X{12345678-1234-1234-1234-123456789ABC} /qb");
    let Plan::Start(l) = plan(&msi, Action::Remove, &Disk) else { panic!() };
    assert_eq!(l.arguments, "/X{12345678-1234-1234-1234-123456789ABC}");
    let plain = Entry { key: "Plain".into(), display_name: Some("Plain".into()), uninstall_string: Some("notepad.exe /x".into()), ..Entry::default() };
    let Plan::Start(l) = plan(&plain, Action::RemoveAsked, &Disk) else { panic!() };
    assert_eq!(l.command_line, "notepad.exe /x");
}
