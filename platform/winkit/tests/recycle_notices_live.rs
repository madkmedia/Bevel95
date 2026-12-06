//! Which notices a Recycle Bin watch (`recycle::BinWatch`) hears for what Bevel95 can do with its
//! own test file: sent to the Recycle Bin, restored by its id, sent again and deleted for good by
//! its id, and Bevel95's own word (`recycle::poke`). Ignored: it uses this PC's Recycle Bin with
//! one test file only (`cargo test -p bevel-winkit --test recycle_notices_live -- --ignored
//! --nocapture`). It prints only Windows' event names and what each was about (never a name of
//! anything in the Recycle Bin). An emptying is never tried here.

use std::path::{Path, PathBuf};
use std::ptr::null;
use std::time::{Duration, Instant};

use bevel_winkit::recycle::{self, About, BinWatch, Heard, Outcome};
use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};

fn scratch() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\private\\probes\\recycle-notices\\scratch");
    std::fs::create_dir_all(&root).unwrap();
    let full = std::fs::canonicalize(root).unwrap().to_string_lossy().into_owned();
    PathBuf::from(full.strip_prefix(r"\\?\").unwrap_or(&full))
}

fn to_bin(p: &Path) {
    use std::os::windows::ffi::OsStrExt;
    let mut from: Vec<u16> = p.as_os_str().encode_wide().collect();
    from.push(0);
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        ..Default::default()
    };
    // SAFETY: a double-null-terminated list of one path.
    assert_eq!(unsafe { SHFileOperationW(&mut op) }, 0, "the test file went to the Recycle Bin");
}

/// Listens for `ms` and gives what was heard.
fn listen(watch: &mut BinWatch, ms: u64) -> Vec<Heard> {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        watch.wait(50);
    }
    watch.take_heard()
}

fn show(step: &str, heard: &[Heard]) {
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for h in heard {
        let k = format!("{}{} about {:?}", recycle::event_name(h.event), if h.interrupt { " (disk)" } else { "" }, h.about);
        match kinds.iter_mut().find(|(n, _)| *n == k) {
            Some((_, c)) => *c += 1,
            None => kinds.push((k, 1)),
        }
    }
    println!("{step}: {} notice(s)", heard.len());
    for (k, c) in kinds {
        println!("    {c} x {k}");
    }
}

fn ours(dir: &Path) -> Vec<recycle::BinItem> {
    let d = dir.to_string_lossy().to_lowercase();
    recycle::read().unwrap().into_iter().filter(|i| i.origin.to_lowercase() == d && i.name == "Bevel95 notice test.txt").collect()
}

#[test]
#[ignore = "uses this PC's Recycle Bin (one own test file only)"]
fn record_the_notices_for_own_test_files() {
    bevel_winkit::com::init();
    let dir = scratch();
    // Leftovers of an earlier run: only this test's own, removed singly.
    for i in ours(&dir) {
        assert!(matches!(recycle::delete_for_good(&[i.id], 0), Outcome::Done(_)));
    }
    let file = dir.join("Bevel95 notice test.txt");
    let mut watch = BinWatch::new().expect("Windows gives a watch on the Recycle Bin");
    show("quiet, 1 s (anything else on this PC)", &listen(&mut watch, 1000));

    std::fs::write(&file, b"notice test").unwrap();
    to_bin(&file);
    let sent = listen(&mut watch, 2000);
    show("one own test file sent to the Recycle Bin", &sent);
    assert!(sent.iter().any(|h| h.about != About::Bevel95), "Windows tells of an item coming in");

    let items = ours(&dir);
    assert_eq!(items.len(), 1);
    assert!(matches!(recycle::restore(&[items[0].id.clone()], 0), Outcome::Done(_)));
    let restored = listen(&mut watch, 2000);
    show("restored by its id", &restored);
    assert!(file.exists());
    assert!(restored.iter().any(|h| h.about == About::Bevel95), "Bevel95's own Restore says so itself");

    to_bin(&file);
    show("sent again", &listen(&mut watch, 2000));
    let items = ours(&dir);
    assert_eq!(items.len(), 1);
    assert!(matches!(recycle::delete_for_good(&[items[0].id.clone()], 0), Outcome::Done(_)));
    let deleted = listen(&mut watch, 2000);
    show("deleted for good by its id", &deleted);
    assert!(deleted.iter().any(|h| h.about == About::Bevel95), "Bevel95's own delete says so itself");
    assert!(ours(&dir).is_empty());

    recycle::poke();
    let poked = listen(&mut watch, 300);
    assert!(poked.iter().any(|h| h.about == About::Bevel95), "a poke is heard");
    drop(watch);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A real emptying, from Windows' side (SHEmptyRecycleBinW without its box, called here, so nothing of
/// Bevel95's pokes the watch): allowed only on a Recycle Bin that is EMPTY before (counted through the
/// shell, no name read) and then holds exactly this test's own files. Ignored, and run only when the
/// person said their Recycle Bin may be emptied (`BEVEL95_MAY_EMPTY_BIN=yes`).
#[test]
#[ignore = "empties this PC's Recycle Bin: only when it is empty but for this test's own files"]
fn a_real_emptying_is_heard() {
    assert_eq!(std::env::var("BEVEL95_MAY_EMPTY_BIN").as_deref(), Ok("yes"), "only with the person's word");
    bevel_winkit::com::init();
    let (before, _) = recycle::query().expect("Windows counts the Recycle Bin");
    assert_eq!(before, 0, "the Recycle Bin is not empty: nothing was done");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\private\\probes\\recycle\\scratch");
    std::fs::create_dir_all(&dir).unwrap();
    let full = std::fs::canonicalize(&dir).unwrap().to_string_lossy().into_owned();
    let dir = PathBuf::from(full.strip_prefix(r"\\?\").unwrap_or(&full));
    let names = ["Bevel95 empty test 1.txt", "Bevel95 empty test 2.txt", "Bevel95 empty test 3.txt"];
    for n in names {
        std::fs::write(dir.join(n), b"empty test").unwrap();
        to_bin(&dir.join(n));
    }
    let (count, _) = recycle::query().unwrap();
    let mine: Vec<recycle::BinItem> = recycle::read().unwrap().into_iter().filter(|i| i.origin.eq_ignore_ascii_case(&dir.to_string_lossy()) && names.contains(&i.name.as_str())).collect();
    if count != names.len() as i64 || mine.len() != names.len() {
        // Something else is in it: nothing is emptied, only this test's own items go, one by one.
        for i in mine {
            let _ = recycle::delete_for_good(&[i.id], 0);
        }
        panic!("the Recycle Bin held {count} items, not this test's {}: nothing was emptied", names.len());
    }
    let mut watch = BinWatch::new().expect("a watch");
    show("before the emptying (quiet)", &listen(&mut watch, 1000));
    use windows_sys::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW};
    // SAFETY: a null root empties every drive's Recycle Bin, which holds only this test's files.
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
    let heard = listen(&mut watch, 3000);
    show(&format!("Windows' own emptying of {} test items (0x{hr:08X})", names.len()), &heard);
    assert_eq!(recycle::query().unwrap().0, 0, "emptied");
    assert!(heard.iter().any(|h| h.about != About::Bevel95), "Windows tells of an emptying");
    std::fs::remove_dir_all(&dir).unwrap();
}
