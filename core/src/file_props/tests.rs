use super::*;

pub(crate) fn readme(era: Era) -> Facts {
    let stamp = Stamp { date: "Sunday, December 06, 2026".into(), today: Some("Today, December 06, 2026".into()), time: "9:24:06 PM".into() };
    Facts {
        id: "C:\\TEST\\Readme.txt".into(),
        shown: "Readme".into(),
        folder: false,
        type_name: "Text Document".into(),
        parent: "C:\\TEST".into(),
        size: 15,
        on_disk: if era == Era::Win2000 { 4_096 } else { 16_384 },
        short_name: "README.TXT".into(),
        created: Some(stamp.clone()),
        modified: Some(stamp.clone()),
        accessed: Some(stamp),
        attrs: 0x20,
        fat: era != Era::Win2000,
        ..Facts::default()
    }
}

fn sheet(era: Era) -> FileProps {
    FileProps::new(era, Subject::One(Box::new(readme(era))), true)
}

#[test]
fn each_sheet_has_the_measured_size() {
    assert_eq!(sheet(Era::Win95).size(), (367, 419));
    assert_eq!(sheet(Era::Win98).size(), (367, 426));
    assert_eq!(sheet(Era::Win2000).size(), (370, 443));
    let mut folder = readme(Era::Win98);
    folder.folder = true;
    assert_eq!(FileProps::new(Era::Win98, Subject::One(Box::new(folder.clone())), true).size(), (367, 435));
    assert_eq!(FileProps::new(Era::Win2000, Subject::One(Box::new(folder)), true).size(), (367, 443));
    let several = Several { items: vec![("a".into(), 0x20), ("b".into(), 0x20)], first: "One".into(), ..Several::default() };
    assert_eq!(FileProps::new(Era::Win98, Subject::Several(Box::new(several.clone())), true).size(), (367, 419));
    assert_eq!(FileProps::new(Era::Win2000, Subject::Several(Box::new(several)), true).size(), (370, 443));
    // The buttons: 75 x 23, 6 apart, right-aligned to the page frame, 7 under it.
    let s = sheet(Era::Win98);
    assert_eq!(s.rect(Part::Ok), Some(Rect::new(121, 393, 75, 23)));
    assert_eq!(s.rect(Part::Apply), Some(Rect::new(283, 393, 75, 23)));
    let s = sheet(Era::Win2000);
    assert_eq!(s.rect(Part::Ok), Some(Rect::new(124, 410, 75, 23)));
    // Read-only's box at 115,307 in 95 and 98 (its control from 115,306).
    assert_eq!(sheet(Era::Win95).rect(Part::Check(Bit::ReadOnly)).map(|r| (r.x, r.y)), Some((115, 306)));
}

#[test]
fn the_keys_are_the_sheets() {
    let mut s = sheet(Era::Win98);
    assert_eq!(s.focus, Part::Check(Bit::ReadOnly), "the focus opens on Read-only");
    assert!(!s.enabled(Part::Apply));
    assert_eq!(s.tab_stops(), [Part::Check(Bit::ReadOnly), Part::Check(Bit::Hidden), Part::Check(Bit::Archive), Part::Ok, Part::Cancel, Part::Tab(0)]);
    // Alt+R ticks Read-only; Apply comes alive and stays so when it is put back.
    s.access('r');
    assert_eq!(s.boxes.get(Bit::ReadOnly), Tri::On);
    assert!(s.enabled(Part::Apply));
    s.space();
    assert_eq!(s.boxes.get(Bit::ReadOnly), Tri::Off);
    assert!(s.enabled(Part::Apply), "Apply stays usable");
    assert_eq!(s.asked(Part::Apply), Some(Asked::Apply { steps: Vec::new(), close: false, kept: false }));
    s.access('d');
    assert_eq!(
        s.asked(Part::Ok),
        Some(Asked::Apply { steps: vec![Step::Attributes { id: "C:\\TEST\\Readme.txt".into(), from: 0x20, to: 0x22 }], close: true, kept: false })
    );
    // System cannot be changed here.
    s.access('s');
    assert_eq!(s.boxes.get(Bit::System), Tri::Off);
    assert_eq!(s.enter(), Part::Ok);
    assert_eq!(s.escape(), Part::Cancel);
    assert_eq!(s.asked(Part::Cancel), Some(Asked::Close));
}

/// A folder's Read-only box can be clicked, but OK writes nothing for it and says so; the box
/// then shows what is on the disk again (the review of 2026-12-07, finding 5).
#[test]
fn a_folders_read_only_box_writes_nothing() {
    let mut folder = readme(Era::Win98);
    folder.folder = true;
    folder.attrs = 0x10 | 0x1;
    let mut s = FileProps::new(Era::Win98, Subject::One(Box::new(folder)), true);
    assert_eq!(s.boxes.get(Bit::ReadOnly), Tri::On);
    s.access('r');
    assert_eq!(s.boxes.get(Bit::ReadOnly), Tri::Off, "the box can be clicked");
    assert_eq!(s.asked(Part::Ok), Some(Asked::Apply { steps: Vec::new(), close: true, kept: true }));
    // Hidden on a folder still works, Read-only stays.
    s.access('d');
    assert_eq!(s.asked(Part::Apply), Some(Asked::Apply { steps: vec![Step::Attributes { id: "C:\\TEST\\Readme.txt".into(), from: 0x11, to: 0x13 }], close: false, kept: true }));
    // After Apply, read again from the disk: Read-only shows on again.
    s.applied_now(&[("C:\\TEST\\Readme.txt".into(), 0x13)], None);
    assert_eq!((s.boxes.get(Bit::ReadOnly), s.boxes.get(Bit::Hidden)), (Tri::On, Tri::On));
}

#[test]
fn a_program_has_its_version_page() {
    let mut f = readme(Era::Win98);
    f.version = Some(Version {
        file_version: "4.10.1998".into(),
        description: "Windows Notepad application file".into(),
        copyright: "Copyright (C) Microsoft Corp. 1991-1998".into(),
        items: vec![("Company Name".into(), "Microsoft Corporation".into()), ("Internal Name".into(), "NOTEPAD".into())],
    });
    let mut s = FileProps::new(Era::Win98, Subject::One(Box::new(f)), true);
    assert_eq!(s.pages(), [Page::General, Page::Version]);
    s.key(Key::Tab, Mods { shift: false, ctrl: true });
    assert_eq!((s.current(), s.focus), (Page::Version, Part::VersionField(0)));
    s.set_focus(Part::VersionList);
    s.key(Key::Down, Mods::default());
    assert_eq!(s.version_row, 1);
    s.key(Key::Tab, Mods { shift: false, ctrl: true });
    assert_eq!(s.current(), Page::General);
}

#[test]
fn windows_2000s_name_box_renames_and_its_buttons_are_not_built_yet() {
    let mut s = sheet(Era::Win2000);
    assert!(s.tab_stops().contains(&Part::Name));
    s.set_focus(Part::Name);
    assert!(s.name.all_selected());
    for ch in "Readme2".chars() {
        s.typed(ch);
    }
    assert_eq!(s.name.text, "Readme2");
    assert!(!s.enabled(Part::Apply), "a changed name does not make Apply usable (as the capture)");
    assert_eq!(s.asked(Part::Ok), Some(Asked::Apply { steps: vec![Step::Rename { id: "C:\\TEST\\Readme.txt".into(), to: "Readme2".into() }], close: true, kept: false }));
    // On NTFS: no Archive box, Advanced... instead (not built yet).
    let mut ntfs = readme(Era::Win2000);
    ntfs.opens_with = Some(("Notepad".into(), None));
    let s = FileProps::new(Era::Win2000, Subject::One(Box::new(ntfs)), true);
    assert!(s.rect(Part::Check(Bit::Archive)).is_none());
    assert_eq!(s.asked(Part::Advanced), Some(Asked::NotBuilt("Advanced...")));
    assert_eq!(s.asked(Part::Change), Some(Asked::NotBuilt("Change...")));
    assert_eq!(s.rect(Part::Change).map(|r| r.x), Some(268));
    // 95's and 98's name is no box to type in.
    assert!(sheet(Era::Win95).rect(Part::Name).is_none());
}

#[test]
fn applied_shows_what_is_now_true() {
    let several = Several { items: vec![("a".into(), 0x20), ("b".into(), 0x21)], first: "a".into(), ..Several::default() };
    let mut s = FileProps::new(Era::Win98, Subject::Several(Box::new(several)), true);
    assert_eq!(s.boxes.get(Bit::ReadOnly), Tri::Mixed);
    s.access('r');
    assert_eq!(s.boxes.get(Bit::ReadOnly), Tri::On);
    let Some(Asked::Apply { steps, .. }) = s.asked(Part::Apply) else { panic!() };
    assert_eq!(steps, vec![Step::Attributes { id: "a".into(), from: 0x20, to: 0x21 }]);
    s.applied_now(&[("a".into(), 0x21)], None);
    assert_eq!((s.boxes.get(Bit::ReadOnly), s.applied.get(Bit::ReadOnly)), (Tri::On, Tri::On));
    assert_eq!(s.asked(Part::Apply), Some(Asked::Apply { steps: Vec::new(), close: false, kept: false }));
}
