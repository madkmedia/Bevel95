use super::*;

/// A made-up PC: these files exist, the system folder is C:\Windows\System32.
struct Disk(Vec<&'static str>);

impl Files for Disk {
    fn is_file(&self, path: &str) -> bool {
        self.0.iter().any(|f| f.eq_ignore_ascii_case(path))
    }
    fn system_folder(&self) -> String {
        r"C:\Windows\System32".into()
    }
    fn windows_folder(&self) -> String {
        r"C:\Windows".into()
    }
}

fn disk() -> Disk {
    Disk(vec![
        r"C:\Windows\System32\msiexec.exe",
        r"C:\Windows\System32\rundll32.exe",
        r"C:\Windows\regedit.exe",
        r"C:\Program Files\Tool\uninst.exe",
        r"C:\Program Files\Tool Two\remove.exe",
        r"C:\Apps\My.exe",
        r"C:\Apps\My Tool\un.exe",
        r"C:\Tools\setup.exe",
        r"C:\Tools\clean.bat",
        r"C:\Tools\a b\c d\un.exe",
        r"\\server\share\un.exe",
    ])
}

fn with(uninstall: &str) -> Entry {
    Entry { key: "Tool".into(), display_name: Some("Tool".into()), uninstall_string: Some(uninstall.into()), ..Entry::default() }
}

fn start(program: &str, command_line: &str, arguments: &str) -> Plan {
    Plan::Start(Launch { program: program.into(), command_line: command_line.into(), arguments: arguments.into() })
}

fn remove(uninstall: &str) -> Plan {
    plan(&with(uninstall), Action::Remove, &disk())
}

#[test]
fn a_quoted_program_is_started_with_the_line_as_stored() {
    let line = r#""C:\Program Files\Tool\uninst.exe" /S /D="C:\Program Files\Tool""#;
    assert_eq!(remove(line), start(r"C:\Program Files\Tool\uninst.exe", line, r#"/S /D="C:\Program Files\Tool""#));
    // Odd quoting is the program's own: passed on untouched.
    let odd = r#""C:\Program Files\Tool\uninst.exe""" "x"#;
    assert_eq!(remove(odd), start(r"C:\Program Files\Tool\uninst.exe", odd, r#""" "x"#));
    // A quoted path that is no file, and a quote never closed: nothing.
    assert_eq!(remove(r#""C:\Program Files\Gone\uninst.exe" /x"#), Plan::Refused(Refusal::NotFound));
    assert_eq!(remove(r#""C:\Program Files\Tool\uninst.exe /x"#), Plan::Refused(Refusal::NotFound));
    // ".exe" is added to a name without one, as CreateProcess does.
    assert_eq!(remove(r#""C:\Tools\setup" -u"#), start(r"C:\Tools\setup.exe", r#""C:\Tools\setup" -u"#, "-u"));
}

#[test]
fn an_unquoted_path_with_spaces_must_reach_exactly_one_program() {
    // Only "C:\Program Files\Tool Two\remove.exe" exists among the places it could end.
    let one = r"C:\Program Files\Tool Two\remove.exe /u";
    assert_eq!(remove(one), start(r"C:\Program Files\Tool Two\remove.exe", one, "/u"));
    assert_eq!(remove(r"C:\Program Files\Tool\uninst.exe"), start(r"C:\Program Files\Tool\uninst.exe", r"C:\Program Files\Tool\uninst.exe", ""));
    // "C:\Apps\My" reaches C:\Apps\My.exe, and the whole path its own file: a guess, so nothing.
    assert_eq!(remove(r"C:\Apps\My Tool\un.exe /x"), Plan::Refused(Refusal::Ambiguous));
    let deep = r"C:\Tools\a b\c d\un.exe -q";
    assert_eq!(remove(deep), start(r"C:\Tools\a b\c d\un.exe", deep, "-q"));
    assert_eq!(remove(r"C:\Nowhere at all\un.exe"), Plan::Refused(Refusal::NotFound));
    assert_eq!(remove(r"\\server\share\un.exe /x"), start(r"\\server\share\un.exe", r"\\server\share\un.exe /x", "/x"));
    // A relative path is never looked for.
    assert_eq!(remove(r"Tool\uninst.exe"), Plan::Refused(Refusal::NotFound));
}

#[test]
fn a_bare_name_is_looked_for_only_in_the_system_folders() {
    let line = r#"RunDll32 C:\PROGRA~1\Tool\un.dll,Remove"#;
    assert_eq!(remove(line), start(r"C:\Windows\System32\RunDll32.exe", line, r"C:\PROGRA~1\Tool\un.dll,Remove"));
    assert_eq!(remove("regedit.exe /s x"), start(r"C:\Windows\regedit.exe", "regedit.exe /s x", "/s x"));
    let msi = "MsiExec.exe /X{11111111-2222-3333-4444-555555555555}";
    assert_eq!(remove(msi), start(r"C:\Windows\System32\MsiExec.exe", msi, "/X{11111111-2222-3333-4444-555555555555}"));
    // Not in the system folders: never the current folder or the search path.
    assert_eq!(remove("unins000.exe /x"), Plan::Refused(Refusal::NotFound));
    assert_eq!(remove(r#""unins000.exe" /x"#), Plan::Refused(Refusal::NotFound));
}

#[test]
fn windows_installer_entries_go_to_msiexec_by_its_whole_path() {
    let code = "{11111111-2222-3333-4444-55555555AAAA}";
    let e = Entry { key: code.into(), windows_installer: true, uninstall_string: Some("anything".into()), ..with("") };
    let msiexec = r"C:\Windows\System32\msiexec.exe";
    let call = |switch: &str| start(msiexec, &format!("\"{msiexec}\" {switch}{code}"), &format!("{switch}{code}"));
    assert_eq!(plan(&e, Action::Remove, &disk()), call("/X"));
    assert_eq!(plan(&e, Action::Change, &disk()), call("/I"));
    assert_eq!(plan(&e, Action::ChangeRemove, &disk()), call("/I"));
    // A key that is no product code is never handed to msiexec.
    for key in ["Tool", "{11111111-2222-3333-4444-55555555AAA}", "{11111111-2222-3333-4444-55555555AAAG}", "{x} /qn"] {
        let e = Entry { key: key.into(), ..e.clone() };
        assert_eq!(plan(&e, Action::Remove, &disk()), Plan::Refused(Refusal::NoProductCode), "{key}");
    }
}

#[test]
fn missing_commands_start_nothing() {
    let none = Entry { uninstall_string: None, ..with("") };
    assert_eq!(plan(&none, Action::Remove, &disk()), Plan::Refused(Refusal::NoCommand));
    assert_eq!(plan(&with("   "), Action::Remove, &disk()), Plan::Refused(Refusal::NoCommand));
    // Change uses ModifyPath only.
    assert_eq!(plan(&with(r#""C:\Tools\setup.exe""#), Action::Change, &disk()), Plan::Refused(Refusal::NoCommand));
    let e = Entry { modify_path: Some(r#""C:\Tools\setup.exe" /modify"#.into()), ..with("x") };
    assert_eq!(plan(&e, Action::Change, &disk()), start(r"C:\Tools\setup.exe", r#""C:\Tools\setup.exe" /modify"#, "/modify"));
}

#[test]
fn a_hostile_string_is_never_given_to_a_shell() {
    // The characters a command interpreter would act on stay arguments of the program named.
    let line = r#""C:\Tools\setup.exe" & del /q C:\* | calc "&&" ^ %PATH%"#;
    assert_eq!(remove(line), start(r"C:\Tools\setup.exe", line, r#"& del /q C:\* | calc "&&" ^ %PATH%"#));
    let line = r"C:\Tools\setup.exe&calc";
    assert_eq!(remove(line), Plan::Refused(Refusal::NotFound), "no file of that name");
    assert_eq!(remove("cmd.exe /c del x"), Plan::Refused(Refusal::NotFound), "not on this made-up disk");
    // A batch file would need the command interpreter: never started.
    assert_eq!(remove(r"C:\Tools\clean.bat"), Plan::Refused(Refusal::NotProgram));
    assert_eq!(remove(r#""C:\Tools\clean.bat" /x"#), Plan::Refused(Refusal::NotProgram));
}

#[test]
fn the_list_shows_what_windows_shows() {
    let name = |n: &str| Entry { key: n.into(), display_name: Some(n.into()), uninstall_string: Some(r"C:\u.exe".into()), ..Entry::default() };
    let entries = vec![
        name("zebra Tool"),
        Entry { system_component: true, ..name("Hidden component") },
        Entry { parent_key_name: Some("Office".into()), ..name("An update of Office") },
        Entry { release_type: Some("Security Update".into()), ..name("KB123") },
        Entry { display_name: Some("   ".into()), ..name("blank") },
        Entry { display_name: None, ..name("none") },
        Entry { uninstall_string: None, ..name("No way to remove") },
        Entry { uninstall_string: None, windows_installer: true, key: "{11111111-2222-3333-4444-555555555555}".into(), ..name("An MSI program") },
        Entry { release_type: Some("Application".into()), ..name("Apple") },
        name("Bevel95"),
        name(&"A very long name ".repeat(40)),
    ];
    let names: Vec<String> = listed(entries).iter().map(|e| e.name().unwrap().chars().take(20).collect()).collect();
    assert_eq!(names, ["A very long name A v", "An MSI program", "Apple", "Bevel95", "zebra Tool"]);
}

#[test]
fn five_hundred_entries_are_listed_and_sorted() {
    let entries: Vec<Entry> = (0..500)
        .rev()
        .map(|i| Entry { key: format!("k{i}"), display_name: Some(format!("Program {i:03}")), uninstall_string: Some(r"C:\u.exe".into()), ..Entry::default() })
        .collect();
    let list = listed(entries);
    assert_eq!(list.len(), 500);
    assert_eq!((list[0].name(), list[499].name()), (Some("Program 000"), Some("Program 499")));
}

/// An entry's identity names its list and key: two entries of one name are two.
#[test]
fn an_entry_is_known_by_its_list_and_key() {
    let a = Entry { key: "{A}".into(), hive: Some(Hive::Machine), display_name: Some("Tool".into()), ..Entry::default() };
    let b = Entry { key: "{A}".into(), hive: Some(Hive::User), display_name: Some("Tool".into()), ..Entry::default() };
    assert_eq!(a.identity(), "Machine\\{A}");
    assert_ne!(a.identity(), b.identity());
}

/// "Being removed" (the review of 2026-12-06, findings 2 and 9): while the process runs; not after
/// a process that ran a while; after one that handed over at once, until five minutes from the
/// start; never once the list no longer has the entry.
#[test]
fn an_entry_stays_being_removed_while_its_uninstaller_may_run() {
    let running = Started { id: "Machine\\k".into(), at: 1_000, ended: None };
    assert!(running.busy(1_000_000, true));
    assert!(!running.watched(1_000_000, true), "its own end reads the list again");
    assert!(!running.busy(2_000, false), "gone from the list");
    let real = Started { ended: Some(1_000 + HANDED_OVER_MS), ..running.clone() };
    assert!(!real.busy(1_000 + HANDED_OVER_MS, true), "ran a while: ended or cancelled, usable again");
    let handed = Started { ended: Some(1_500), ..running.clone() };
    assert!(handed.busy(60_000, true) && handed.watched(60_000, true));
    assert!(!handed.busy(1_000 + BUSY_MOST_MS, true), "five minutes after its start");
    assert!(!handed.busy(60_000, false));
}
