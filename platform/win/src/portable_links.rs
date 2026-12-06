//! A portable copy's own desktop shortcuts (brief 128; the owner: "Why does the portable version
//! not have desktop shortcuts? That seems lame. Can we not fix that?").
//!
//! The same two shortcuts as an installed copy's ("Bevel95" and "Exit Bevel95 - Return to Windows
//! 11", `bevel_core::own_shortcuts`), pointing at the portable folder's bevel95.exe, made only when
//! the person asks: Bevel95 Settings > General > Desktop shortcuts (until 2026-12-03 also Setup's
//! "Keep it portable", which is gone: a portable copy is the zip). A copy started from the zip
//! makes nothing by itself.
//!
//! A portable copy only ever touches shortcuts it made itself: each one it made is recorded in its
//! own folder (`RECORD`, written whole through `state_file`), and a shortcut is changed or deleted
//! only when it is recorded there AND it still points at a `bevel95.exe` that is not the installed
//! copy's. A file of the same name it did not make is never written over or deleted: then both
//! shortcuts get the names with " (portable)" added (and the person is told), and if those are
//! taken too, none is made. When the folder has moved, the copy puts its recorded shortcuts right
//! at its next start (target and working folder), silently; at the same time a recorded exit
//! shortcut of an earlier name ("Restore Windows taskbar", until 2026-12-03) is replaced by one of
//! the current name, and the record follows. Deleting the folder leaves its shortcuts behind, dead
//! (nothing is left to remove them).

use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use bevel_winkit::state_file;

use crate::log::log;

/// The record in the portable folder of the shortcuts the copy made: one `link = <path>` a line.
pub const RECORD: &str = "desktop-shortcuts.txt";

/// The shortcuts' names on a PC of Windows build `build`: as an installed copy's.
fn plain(build: Option<u32>) -> [String; 2] {
    crate::install::shortcuts_for(build).map(|(name, ..)| name)
}

/// The names used when the plain ones are taken (" (portable)" added).
fn portable(build: Option<u32>) -> [String; 2] {
    plain(build).map(|n| format!("{n}{}", bevel_core::own_shortcuts::PORTABLE_SUFFIX))
}

/// What `make` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Made {
    /// Both made under the installed copy's names.
    Plain,
    /// Both made under the "(portable)" names, the plain ones being taken by files it did not make.
    Renamed,
    /// The copy's own shortcuts were there already (put right if the folder moved).
    AlreadyThere,
    /// Every name is taken by files it did not make: nothing was made.
    NoRoom,
    /// Something could not be written; nothing it made is left untracked.
    Failed(String),
}

/// What the person is told after `make` (`None`: nothing to say).
pub fn said(made: &Made) -> Option<String> {
    said_for(made, crate::install::windows_build())
}

fn said_for(made: &Made, build: Option<u32>) -> Option<String> {
    let name = bevel_core::product_name!();
    let ([plain_start, plain_exit], [portable_start, portable_exit]) = (plain(build), portable(build));
    match made {
        Made::Renamed => Some(format!(
            "Shortcuts named \"{plain_start}\" and \"{plain_exit}\" are already on the desktop, so this portable copy's shortcuts are named \"{portable_start}\" and \"{portable_exit}\"."
        )),
        Made::NoRoom => Some(format!(
            "The desktop already holds files named like this portable copy's shortcuts (\"{portable_start}\", \"{portable_exit}\"), so no shortcut was made."
        )),
        Made::Failed(_) => {
            Some(format!("{name} could not put its shortcuts on the desktop. Nothing was changed there."))
        }
        Made::Plain | Made::AlreadyThere => None,
    }
}

/// The record's text for `links`.
fn record_text(links: &[PathBuf]) -> String {
    links.iter().map(|l| format!("link = {}\n", l.display())).collect()
}

/// The links a record names (lines it does not know are left out).
fn read_record(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("link =").map(|p| PathBuf::from(p.trim())))
        .filter(|p| !p.as_os_str().is_empty())
        .collect()
}

fn record_path(folder: &Path) -> PathBuf {
    folder.join(RECORD)
}

/// The links the copy in `folder` recorded.
fn recorded(folder: &Path) -> Vec<PathBuf> {
    state_file::load(&record_path(folder)).text().map(|t| read_record(&t)).unwrap_or_default()
}

/// Writes the record (`links` empty: the record goes).
fn write_record(folder: &Path, links: &[PathBuf]) -> std::io::Result<()> {
    if links.is_empty() {
        return match std::fs::remove_file(record_path(folder)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    state_file::save(&record_path(folder), &record_text(links))
}

/// The program a shortcut file points at, if it is one Windows can read.
fn target_of(link: &Path) -> Option<PathBuf> {
    let bytes = std::fs::read(link).ok()?;
    let wide = crate::start_menu::local_path(&bytes)?;
    Some(PathBuf::from(std::ffi::OsString::from_wide(&wide)))
}

/// Whether the recorded `link` is still this copy's to change: it exists, and it points at a
/// `bevel95.exe`, or (the exit shortcut since 2026-12-06) a `restore-taskbar.exe`, that is not the
/// installed copy's (a person who pointed it elsewhere, or a file of another kind put in its place,
/// keeps theirs). Gives the bar of the copy it points into (the `bevel95.exe` of that folder).
fn still_ours(link: &Path, installed: &Path) -> Option<PathBuf> {
    let target = target_of(link)?;
    let named = |name: &str| target.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
    let bar = if named(bevel_core::package::BAR) {
        target
    } else if named(bevel_core::own_shortcuts::RESTORE_PROGRAM) {
        target.with_file_name(bevel_core::package::BAR)
    } else {
        return None;
    };
    (!crate::install::same_file(&bar, installed)).then_some(bar)
}

/// The installed copy's program (never touched here).
fn installed_bar() -> PathBuf {
    crate::log::installed_dir().join(bevel_core::package::BAR)
}

/// Whether the copy in `folder` has its own shortcuts on the desktop now.
pub fn present(folder: &Path) -> bool {
    let installed = installed_bar();
    recorded(folder).iter().any(|l| still_ours(l, &installed).is_some())
}

/// Makes the copy's two shortcuts on `desktop`, pointing at `exe` (working folder `folder`).
/// COM must be initialized on this thread.
pub fn make(folder: &Path, desktop: &Path, exe: &Path) -> Made {
    make_beside(folder, desktop, exe, &installed_bar(), crate::install::windows_build())
}

fn make_beside(folder: &Path, desktop: &Path, exe: &Path, installed: &Path, build: Option<u32>) -> Made {
    if recorded(folder).iter().any(|l| still_ours(l, installed).is_some()) {
        follow_beside(folder, exe, installed, build);
        return Made::AlreadyThere;
    }
    let links = |names: [String; 2]| names.map(|n| desktop.join(format!("{n}.lnk")));
    let free = |paths: &[PathBuf; 2]| paths.iter().all(|p| std::fs::symlink_metadata(p).is_err());
    let (paths, made) = if free(&links(plain(build))) {
        (links(plain(build)), Made::Plain)
    } else if free(&links(portable(build))) {
        (links(portable(build)), Made::Renamed)
    } else {
        log("portable shortcuts: every name is taken by files this copy did not make; none was made");
        return Made::NoRoom;
    };
    let mut done = Vec::new();
    let mut failed = None;
    for (link, (_, arguments, description)) in paths.iter().zip(crate::install::shortcuts_for(build)) {
        // (The exit shortcut starts restore-taskbar.exe beside the copy's bar when it is there.)
        let (target, arguments) = crate::install::shortcut_for(exe, arguments);
        match crate::install::save_shortcut(link, &target, arguments, description, folder) {
            Ok(()) => done.push(link.clone()),
            Err(what) => failed = Some(what),
        }
    }
    // Recorded before it counts as made: a record that cannot be written takes the new shortcuts
    // away again, so nothing is left that the copy would not know as its own.
    if let Err(e) = write_record(folder, &done) {
        for link in &done {
            let _ = std::fs::remove_file(link);
        }
        log(&format!("portable shortcuts: the record could not be written ({e}); the shortcuts were taken away again"));
        return Made::Failed(e.to_string());
    }
    if let Some(what) = failed {
        log(&format!("portable shortcuts: {} of 2 made ({what})", done.len()));
        return Made::Failed(what);
    }
    log(&format!(
        "portable shortcuts: made ({})",
        if made == Made::Plain { "the installed copy's names" } else { "the (portable) names" }
    ));
    made
}

/// Takes the copy's own recorded shortcuts away (only those still its own); the record goes.
/// Returns how many were deleted.
pub fn remove(folder: &Path) -> usize {
    remove_beside(folder, &installed_bar())
}

fn remove_beside(folder: &Path, installed: &Path) -> usize {
    let mut gone = 0;
    for link in recorded(folder) {
        if still_ours(&link, installed).is_some() && std::fs::remove_file(&link).is_ok() {
            gone += 1;
        }
    }
    if let Err(e) = write_record(folder, &[]) {
        log(&format!("portable shortcuts: the record could not be cleared ({e})"));
    }
    log(&format!("portable shortcuts: {gone} taken away"));
    gone
}

/// At a portable copy's start: its recorded shortcuts that point at another place (the folder
/// moved) are made again pointing here (`exe`, working folder `folder`), each put in its own
/// place. Silent; returns how many were put right. COM must be initialized on this thread.
pub fn follow(folder: &Path, exe: &Path) -> usize {
    follow_beside(folder, exe, &installed_bar(), crate::install::windows_build())
}

fn follow_beside(folder: &Path, exe: &Path, installed: &Path, build: Option<u32>) -> usize {
    rename_earlier(folder, exe, installed, build);
    let mut fixed = 0;
    for link in recorded(folder) {
        let Some(bar) = still_ours(&link, installed) else { continue };
        if crate::install::same_file(&bar, exe) {
            // Its own exit shortcut of the earlier form (`bevel95.exe --restore`, made before the copy
            // had restore-taskbar.exe, which an unzipped update brings) now starts that program; one
            // that starts a restore-taskbar.exe that is gone points back at bevel95.exe --restore.
            match crate::install::fit_exit_link(&link, exe) {
                Ok(crate::install::Fitted::Left) => {}
                Ok(done) => log(&format!("portable shortcuts: {}", done.words())),
                Err(what) => log(&format!("portable shortcuts: the exit shortcut could not be fitted to this copy ({what})")),
            }
            continue;
        }
        let (arguments, description) = shortcut_kind(&link);
        let (target, arguments) = crate::install::shortcut_for(exe, arguments);
        // Written beside it under a new name, then put in its place (never a half-written link).
        let fresh = link.with_extension("lnk.new");
        let _ = std::fs::remove_file(&fresh);
        let put = crate::install::save_shortcut(&fresh, &target, arguments, description, folder)
            .and_then(|()| std::fs::rename(&fresh, &link).map_err(|e| e.to_string()));
        match put {
            Ok(()) => fixed += 1,
            Err(what) => {
                let _ = std::fs::remove_file(&fresh);
                log(&format!("portable shortcuts: one could not be put right ({what})"));
            }
        }
    }
    if fixed > 0 {
        log(&format!("portable shortcuts: {fixed} put right (the folder moved)"));
    }
    fixed
}

/// The arguments and description a recorded link was made with, by its name (the exit shortcut's
/// of any time, "Restore Windows taskbar" included, restores; anything else starts the bar).
fn shortcut_kind(link: &Path) -> (&'static str, &'static str) {
    use bevel_core::own_shortcuts as own;
    let name = link.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if own::is_exit_name(&name) { (own::EXIT_ARGUMENTS, own::EXIT_TEXT) } else { (own::START_ARGUMENTS, own::START_TEXT) }
}

/// The copy's recorded exit shortcut of an earlier name ("Restore Windows taskbar", or the other
/// Windows' "Exit Bevel95 - Return to Windows 10"; its " (portable)" twin likewise) is replaced by
/// one of the current name pointing at `exe`, when that name is free; the record follows. Only a
/// shortcut still the copy's own (`still_ours`) that restores (`--restore`). Silent but for the log;
/// returns how many were replaced. COM must be initialized on this thread.
fn rename_earlier(folder: &Path, exe: &Path, installed: &Path, build: Option<u32>) -> usize {
    use bevel_core::own_shortcuts as own;
    let mut links = recorded(folder);
    let earlier = own::earlier_exit_names(build);
    let mut renamed = 0;
    for k in 0..links.len() {
        let link = links[k].clone();
        let Some(bar) = still_ours(&link, installed) else { continue };
        let stem = link.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let (plain, suffix) = match stem.strip_suffix(own::PORTABLE_SUFFIX) {
            Some(plain) => (plain.to_string(), own::PORTABLE_SUFFIX),
            None => (stem.clone(), ""),
        };
        if !earlier.iter().any(|n| n.eq_ignore_ascii_case(&plain)) || !crate::install::is_exit_link(&link, &bar) {
            continue;
        }
        let fresh = link.with_file_name(format!("{}{suffix}.lnk", own::exit_name(build)));
        if std::fs::symlink_metadata(&fresh).is_ok() {
            log("portable shortcuts: the exit shortcut's current name is taken; the one of an earlier name stays");
            continue;
        }
        let (target, arguments) = crate::install::shortcut_for(exe, own::EXIT_ARGUMENTS);
        if let Err(what) = crate::install::save_shortcut(&fresh, &target, arguments, own::EXIT_TEXT, folder) {
            log(&format!("portable shortcuts: the exit shortcut of the current name could not be made ({what})"));
            continue;
        }
        // Recorded before the old one goes: a record that cannot be written takes the new one away.
        links[k] = fresh.clone();
        if let Err(e) = write_record(folder, &links) {
            links[k] = link;
            let _ = std::fs::remove_file(&fresh);
            log(&format!("portable shortcuts: the record could not be written ({e}); the exit shortcut keeps its earlier name"));
            continue;
        }
        if let Err(e) = std::fs::remove_file(&link) {
            log(&format!("portable shortcuts: the exit shortcut of an earlier name could not be taken away ({e})"));
        }
        renamed += 1;
    }
    if renamed > 0 {
        log(&format!("portable shortcuts: {renamed} exit shortcut(s) of an earlier name replaced by the current one"));
    }
    renamed
}

/// At the bar's start in a portable copy: its moved shortcuts put right, on a thread of its own
/// (nothing for an installed copy, nor for a copy that never made any).
pub fn follow_at_start() {
    let bevel_winkit::log::Home::Portable(folder) = bevel_winkit::log::home() else { return };
    if !bevel_winkit::log::is_portable_run() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let spawned = bevel_winkit::worker::spawn("portable shortcuts", move || {
        if recorded(&folder).is_empty() {
            return;
        }
        crate::audio::init();
        follow(&folder, &exe);
    });
    if spawned.is_err() {
        log("portable shortcuts: could not start the thread that follows a moved folder");
    }
}

/// The portable folder this run keeps its data in, if it is a portable copy's.
pub fn portable_folder() -> Option<PathBuf> {
    match bevel_winkit::log::home() {
        bevel_winkit::log::Home::Portable(folder) if bevel_winkit::log::is_portable_run() => Some(folder),
        _ => None,
    }
}

/// Bevel95 Settings' Desktop shortcuts box changed (brief 128): made (`on`) or taken away, for the
/// portable copy this run is; what the person must know is said in the look's message window.
pub fn set_from_settings(on: bool) {
    let Some(folder) = portable_folder() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    if on {
        let Some(desktop) = crate::install::desktop_dir() else {
            log("portable shortcuts: the desktop's folder is not known; none was made");
            return;
        };
        let made = make(&folder, &desktop, &exe);
        if let Some(text) = said(&made) {
            crate::confirm_window::message(bevel_core::product_name!(), &text);
        }
    } else {
        remove(&folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A scratch place: a portable folder with a stand-in bevel95.exe, a desktop folder, and an
    /// "installed" program elsewhere (never the real ones).
    struct Scratch {
        root: PathBuf,
        folder: PathBuf,
        desktop: PathBuf,
        installed: PathBuf,
    }

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let root = std::env::temp_dir().join(format!("bevel95-portable-links-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let (folder, desktop, installed_dir) =
                (root.join("Stick").join("Bevel95"), root.join("Desktop"), root.join("Installed"));
            for d in [&folder, &desktop, &installed_dir] {
                fs::create_dir_all(d).unwrap();
            }
            fs::write(folder.join("bevel95.exe"), b"MZ portable").unwrap();
            let installed = installed_dir.join("bevel95.exe");
            fs::write(&installed, b"MZ installed").unwrap();
            crate::audio::init();
            Scratch { root, folder, desktop, installed }
        }
        fn exe(&self) -> PathBuf {
            self.folder.join("bevel95.exe")
        }
        fn names(&self) -> Vec<String> {
            let mut n: Vec<String> = fs::read_dir(&self.desktop)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            n.sort();
            n
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    /// A Windows 11 build: the exit shortcut is "Exit Bevel95 - Return to Windows 11".
    const B: Option<u32> = Some(26200);
    const EXIT: &str = "Exit Bevel95 - Return to Windows 11.lnk";
    const OLD: &str = "Restore Windows taskbar.lnk";

    #[test]
    fn the_record_reads_back() {
        let links = vec![PathBuf::from("C:\\D\\Bevel95.lnk"), PathBuf::from("C:\\D\\Restore Windows taskbar.lnk")];
        assert_eq!(read_record(&record_text(&links)), links);
        assert_eq!(read_record("something else\nlink = \n"), Vec::<PathBuf>::new());
    }

    /// Made under the installed copy's names on an empty desktop, pointing at the copy, recorded;
    /// a second make changes nothing; Remove takes exactly those away and the record goes.
    #[test]
    fn made_recorded_and_removed() {
        let s = Scratch::new("plain");
        assert!(!recorded_present(&s));
        assert_eq!(make_beside(&s.folder, &s.desktop, &s.exe(), &s.installed, B), Made::Plain);
        assert_eq!(s.names(), ["Bevel95.lnk", EXIT]);
        for name in s.names() {
            assert!(crate::install::same_file(&target_of(&s.desktop.join(name)).unwrap(), &s.exe()));
        }
        assert_eq!(recorded(&s.folder).len(), 2);
        assert!(recorded_present(&s));
        assert_eq!(make_beside(&s.folder, &s.desktop, &s.exe(), &s.installed, B), Made::AlreadyThere);
        assert_eq!(s.names().len(), 2, "nothing more made");
        // A file of the person's beside them is never touched.
        fs::write(s.desktop.join("Letter.doc"), b"mine").unwrap();
        assert_eq!(remove_beside(&s.folder, &s.installed), 2);
        assert_eq!(s.names(), ["Letter.doc"]);
        assert!(!s.folder.join(RECORD).exists(), "the record goes with them");
    }

    fn recorded_present(s: &Scratch) -> bool {
        recorded(&s.folder).iter().any(|l| still_ours(l, &s.installed).is_some())
    }

    /// An installed copy's shortcuts are already there: they are never written over or deleted;
    /// the copy's get the "(portable)" names, and the person is told. With those taken too by
    /// files it did not make: nothing is made.
    #[test]
    fn an_installed_copys_shortcuts_are_left_alone() {
        let s = Scratch::new("installed");
        for (name, args, text) in crate::install::shortcuts_for(B) {
            crate::install::save_shortcut(
                &s.desktop.join(format!("{name}.lnk")),
                &s.installed,
                args,
                text,
                s.installed.parent().unwrap(),
            )
            .unwrap();
        }
        let theirs: Vec<Vec<u8>> =
            plain(B).iter().map(|n| fs::read(s.desktop.join(format!("{n}.lnk"))).unwrap()).collect();
        let made = make_beside(&s.folder, &s.desktop, &s.exe(), &s.installed, B);
        assert_eq!(made, Made::Renamed);
        let words = said_for(&made, B).unwrap();
        assert!(words.contains("\"Bevel95 (portable)\"") && words.contains("\"Exit Bevel95 - Return to Windows 11 (portable)\""), "{words}");
        assert_eq!(
            s.names(),
            ["Bevel95 (portable).lnk", "Bevel95.lnk", "Exit Bevel95 - Return to Windows 11 (portable).lnk", EXIT]
        );
        assert_eq!(remove_beside(&s.folder, &s.installed), 2);
        assert_eq!(s.names(), ["Bevel95.lnk", EXIT], "the installed copy's stay");
        let now: Vec<Vec<u8>> = plain(B).iter().map(|n| fs::read(s.desktop.join(format!("{n}.lnk"))).unwrap()).collect();
        assert_eq!(now, theirs, "unchanged, byte for byte");
        // Every name taken by files it did not make.
        for n in portable(B) {
            fs::write(s.desktop.join(format!("{n}.lnk")), b"not ours").unwrap();
        }
        assert_eq!(make_beside(&s.folder, &s.desktop, &s.exe(), &s.installed, B), Made::NoRoom);
        assert!(!s.folder.join(RECORD).exists());
        // Even a recorded name whose file is no longer ours (replaced by the person's, or pointing
        // at the installed copy) is never deleted.
        write_record(&s.folder, &[s.desktop.join("Bevel95 (portable).lnk"), s.desktop.join("Bevel95.lnk")]).unwrap();
        assert_eq!(remove_beside(&s.folder, &s.installed), 0);
        assert_eq!(s.names().len(), 4);
    }

    /// The folder moved: at the next start the recorded shortcuts point at the new place; ones
    /// already right, and a link the person pointed elsewhere, are left as they are.
    #[test]
    fn a_moved_folder_puts_its_shortcuts_right() {
        let s = Scratch::new("moved");
        assert_eq!(make_beside(&s.folder, &s.desktop, &s.exe(), &s.installed, B), Made::Plain);
        assert_eq!(follow_beside(&s.folder, &s.exe(), &s.installed, B), 0, "nothing to put right");
        let moved = s.root.join("Elsewhere");
        fs::rename(&s.folder, &moved).unwrap();
        let exe = moved.join("bevel95.exe");
        assert_eq!(follow_beside(&moved, &exe, &s.installed, B), 2);
        for name in s.names() {
            assert!(crate::install::same_file(&target_of(&s.desktop.join(&name)).unwrap(), &exe), "{name}");
        }
        assert_eq!(s.names(), ["Bevel95.lnk", EXIT], "no leftovers");
        // The exit shortcut keeps its argument.
        let bytes = fs::read(s.desktop.join(EXIT)).unwrap();
        let arg: Vec<u8> = "--restore".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(bytes.windows(arg.len()).any(|w| w == arg));
        // One the person pointed at another program stays theirs.
        let other = s.root.join("notepad.exe");
        fs::write(&other, b"MZ").unwrap();
        let link = s.desktop.join("Bevel95.lnk");
        fs::remove_file(&link).unwrap();
        crate::install::save_shortcut(&link, &other, "", "theirs", &s.root).unwrap();
        fs::rename(&moved, &s.folder).unwrap();
        assert_eq!(follow_beside(&s.folder, &s.exe(), &s.installed, B), 1, "only the exit one");
        assert!(crate::install::same_file(&target_of(&link).unwrap(), &other));
    }

    /// A copy whose record names its "Restore Windows taskbar" (made by an older version) gets the
    /// exit shortcut of the current name at its next start, and the record follows; exactly one
    /// exit shortcut is left. Its "(portable)" twin likewise. An old-named file it did not make is
    /// never touched.
    #[test]
    fn an_exit_shortcut_of_an_earlier_name_is_replaced_at_the_start() {
        let s = Scratch::new("renamed");
        let made_by_older = |names: [&str; 2]| {
            let links: Vec<PathBuf> = names.iter().map(|n| s.desktop.join(n)).collect();
            crate::install::save_shortcut(&links[0], &s.exe(), "", "old", &s.folder).unwrap();
            crate::install::save_shortcut(&links[1], &s.exe(), "--restore", "old", &s.folder).unwrap();
            write_record(&s.folder, &links).unwrap();
        };
        made_by_older(["Bevel95.lnk", OLD]);
        assert_eq!(follow_beside(&s.folder, &s.exe(), &s.installed, B), 0, "nothing moved");
        assert_eq!(s.names(), ["Bevel95.lnk", EXIT], "one exit shortcut, of the current name");
        assert_eq!(recorded(&s.folder), [s.desktop.join("Bevel95.lnk"), s.desktop.join(EXIT)]);
        assert!(crate::install::is_exit_link(&s.desktop.join(EXIT), &s.exe()));
        assert_eq!(follow_beside(&s.folder, &s.exe(), &s.installed, B), 0);
        assert_eq!(s.names(), ["Bevel95.lnk", EXIT], "a second start changes nothing");
        assert_eq!(remove_beside(&s.folder, &s.installed), 2, "the record knows the new one");
        assert!(s.names().is_empty());

        made_by_older(["Bevel95 (portable).lnk", "Restore Windows taskbar (portable).lnk"]);
        follow_beside(&s.folder, &s.exe(), &s.installed, B);
        assert_eq!(s.names(), ["Bevel95 (portable).lnk", "Exit Bevel95 - Return to Windows 11 (portable).lnk"]);
        assert_eq!(remove_beside(&s.folder, &s.installed), 2);

        // An old-named shortcut of the installed copy's beside a portable copy's own: left alone.
        crate::install::save_shortcut(&s.desktop.join(OLD), &s.installed, "--restore", "installed", s.installed.parent().unwrap()).unwrap();
        let theirs = fs::read(s.desktop.join(OLD)).unwrap();
        assert_eq!(make_beside(&s.folder, &s.desktop, &s.exe(), &s.installed, B), Made::Plain);
        follow_beside(&s.folder, &s.exe(), &s.installed, B);
        assert_eq!(s.names(), ["Bevel95.lnk", EXIT, OLD]);
        assert_eq!(fs::read(s.desktop.join(OLD)).unwrap(), theirs);
    }
}

