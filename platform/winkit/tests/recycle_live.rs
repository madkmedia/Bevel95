//! The Recycle Bin through the shell's namespace, tried on this PC's real Recycle Bin with test
//! files of its own only (ignored: `cargo test -p bevel-winkit --test recycle_live -- --ignored`).
//! Two "Bevel95 test same.txt" from two scratch folders go into the Recycle Bin; they are found by
//! their folder, told apart by the shell's identity, one is restored by its id (a second Restore
//! of the same id is refused: it is gone), the other is deleted for good by its id. Nothing else of
//! the Recycle Bin is touched, and no name of anything else in it is printed.

use std::path::{Path, PathBuf};
use std::ptr::null;

use bevel_winkit::recycle::{self, Outcome};
use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};

fn scratch() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\private\\probes\\recycle-live");
    std::fs::create_dir_all(&root).unwrap();
    // Windows' file machinery takes no "\\?\" path.
    let full = std::fs::canonicalize(root).unwrap().to_string_lossy().into_owned();
    PathBuf::from(full.strip_prefix(r"\\?\").unwrap_or(&full))
}

/// One test file to the Recycle Bin (Windows' file machinery, FOF_ALLOWUNDO).
fn to_bin(p: &Path) {
    let mut from: Vec<u16> = p.as_os_str().encode_wide_vec();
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

trait Wide {
    fn encode_wide_vec(&self) -> Vec<u16>;
}
impl Wide for std::ffi::OsStr {
    fn encode_wide_vec(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().collect()
    }
}

fn ours<'a>(items: &'a [recycle::BinItem], dir: &Path) -> Vec<&'a recycle::BinItem> {
    let d = dir.to_string_lossy().to_lowercase();
    items.iter().filter(|i| i.origin.to_lowercase() == d && i.name.starts_with("Bevel95 test same")).collect()
}

/// 2026-12-09 (a person's Recycle Bin window in the 2000 look: a "<site>.com.txt" with no picture):
/// a test file of that form goes into the Recycle Bin; the window's picture for it, decided from
/// its id as the painters decide it (`file_kinds::picture`, XP's `xp_icons::for_file`), is its
/// kind's, in every look. Before, the id's Date Deleted (after a `|`) was read as part of the
/// ending and no picture came. Only this test's own item is touched; it is deleted for good singly,
/// Windows' count one fewer.
#[test]
#[ignore = "uses this PC's Recycle Bin (own test files only)"]
fn a_file_in_the_recycle_bin_has_its_kinds_picture() {
    use bevel_core::file_kinds::{Kind, picture};
    use bevel_core::theme::{Depth, Era};
    let root = scratch().join("Bevel95 test picture");
    let name = "bevel95-test.com.txt";
    let mine = |items: &[recycle::BinItem]| -> Vec<recycle::BinItem> {
        let d = root.to_string_lossy().to_lowercase();
        items.iter().filter(|i| i.origin.to_lowercase() == d && i.name.starts_with("bevel95-test.com")).cloned().collect()
    };
    for left in mine(&recycle::read().unwrap()) {
        println!("an earlier run's test item removed");
        assert!(matches!(recycle::delete_for_good(&[left.id], 0), Outcome::Done(_)));
    }
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(name), b"a text file named like a web site").unwrap();
    to_bin(&root.join(name));
    let found = mine(&recycle::read().unwrap());
    assert_eq!(found.len(), 1, "the test file found once by its folder");
    let item = &found[0];
    assert_eq!(item.extension, "txt", "the last ending only");
    assert!(recycle::deleted_of(&item.id).is_some(), "its id carries its Date Deleted");
    for era in Era::ALL {
        for small in [false, true] {
            let shown = picture(era, Depth::TrueColor, Kind::Ending, &item.id, small);
            assert!(shown.is_some(), "{era:?}: a picture, never an empty place");
            assert_eq!(shown, picture(era, Depth::TrueColor, Kind::Ending, "C:\\x\\a.txt", small), "{era:?}: the text file's");
        }
    }
    assert_eq!(bevel_core::xp_icons::for_file(&item.id, false), Some(bevel_core::xp_icons::XpIcon::Text), "XP's window: XP's text picture");
    let before = recycle::query().expect("Windows reports the Recycle Bin");
    assert!(matches!(recycle::delete_for_good(std::slice::from_ref(&item.id), 0), Outcome::Done(_)));
    let after = recycle::query().expect("Windows reports the Recycle Bin");
    assert_eq!(before.0 - after.0, 1, "exactly our one item fewer");
    assert!(mine(&recycle::read().unwrap()).is_empty());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
#[ignore = "uses this PC's Recycle Bin (own test files only)"]
fn test_files_go_into_the_recycle_bin_and_come_out_by_their_identity() {
    let root = scratch();
    let (a, b) = (root.join("Bevel95 test a"), root.join("Bevel95 test b"));
    // Leftovers of an earlier run that stopped half way: only this test's own, removed singly.
    let leftovers: Vec<String> = recycle::read().unwrap().iter().filter(|i| !ours(std::slice::from_ref(i), &a).is_empty() || !ours(std::slice::from_ref(i), &b).is_empty()).map(|i| i.id.clone()).collect();
    for id in leftovers {
        println!("an earlier run's test item removed");
        assert!(matches!(recycle::delete_for_good(&[id], 0), Outcome::Done(_)));
    }
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(a.join("Bevel95 test same.txt"), b"thirteen byte").unwrap();
    std::fs::write(b.join("Bevel95 test same.txt"), b"thirty-two bytes of test text...").unwrap();
    let before = std::time::SystemTime::now();
    to_bin(&a.join("Bevel95 test same.txt"));
    to_bin(&b.join("Bevel95 test same.txt"));

    let items = recycle::read().expect("the Recycle Bin can be read");
    let (in_a, in_b) = (ours(&items, &a), ours(&items, &b));
    assert_eq!((in_a.len(), in_b.len()), (1, 1), "each test file found once by its folder");
    let (ia, ib) = (in_a[0].clone(), in_b[0].clone());
    assert_ne!(ia.id, ib.id, "two items of the same name are two identities");
    assert_eq!((ia.size, ib.size), (13, 32));
    assert_eq!(ia.extension, "txt");
    assert!(!ia.folder);
    // Deleted just now, in local time as the column shows it.
    let local_now = bevel_winkit::shell::local_time(
        before.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() * 10_000_000 + 116_444_736_000_000_000,
    );
    let off = (ia.deleted as i64 - local_now as i64).abs() / 10_000_000;
    println!("deleted time off by {off} s; type text {:?}", ia.type_text);
    assert!(off < 120, "Date Deleted is now in local time ({off} s off)");

    // The id carries the Date Deleted; the same parsing name with another time is not the item.
    assert_eq!(recycle::deleted_of(&ia.id), Some(ia.deleted));
    let wrong_time = recycle::id_of(ia.parsing_name(), ia.deleted + 10_000_000);
    assert!(matches!(recycle::restore(&[wrong_time], 0), Outcome::Gone { asked: 1, found: 0 }), "another time: refused");
    assert!(!a.join("Bevel95 test same.txt").exists(), "nothing restored by the refused command");

    // Restore the first by its id: back in its place, and reported done only now.
    assert!(matches!(recycle::restore(std::slice::from_ref(&ia.id), 0), Outcome::Done(_)));
    assert!(a.join("Bevel95 test same.txt").exists(), "restored to its original place");
    assert!(!b.join("Bevel95 test same.txt").exists(), "the other stays in the Recycle Bin");
    // Again: it is gone from the Recycle Bin, so the command is refused and nothing happens.
    assert!(matches!(recycle::restore(std::slice::from_ref(&ia.id), 0), Outcome::Gone { asked: 1, found: 0 }));
    // A command naming one item gone and one there is refused whole.
    assert!(matches!(recycle::delete_for_good(&[ia.id.clone(), ib.id.clone()], 0), Outcome::Gone { asked: 2, found: 1 }));
    assert!(ours(&recycle::read().unwrap(), &b).len() == 1, "nothing was deleted by the refused command");

    // Delete the second for good by its id: gone from the Recycle Bin, not back on the disk, and
    // nothing of it left behind in what Windows reports of the whole Recycle Bin (its count and
    // bytes before and after: one item and its 32 bytes fewer; the owner's own items may change
    // meanwhile, so a difference is printed, never their names).
    let before_q = recycle::query().expect("Windows reports the Recycle Bin");
    assert!(matches!(recycle::delete_for_good(std::slice::from_ref(&ib.id), 0), Outcome::Done(_)));
    let after_q = recycle::query().expect("Windows reports the Recycle Bin");
    println!("delete for good of one 32-byte test item: Windows' count {} fewer, its bytes {} fewer", before_q.0 - after_q.0, before_q.1 - after_q.1);
    assert_eq!(before_q.0 - after_q.0, 1, "exactly one item fewer: no record left behind");
    assert!(ours(&recycle::read().unwrap(), &b).is_empty(), "deleted for good");
    assert!(!b.join("Bevel95 test same.txt").exists());

    // A deleted folder: what the shell gives as its size (98 showed its room on the disk).
    let folder = a.join("Bevel95 test folder");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("inside.txt"), b"nine byte").unwrap();
    to_bin(&folder);
    let items = recycle::read().unwrap();
    let f: Vec<&recycle::BinItem> = items.iter().filter(|i| i.origin.eq_ignore_ascii_case(&a.to_string_lossy()) && i.name == "Bevel95 test folder").collect();
    assert_eq!(f.len(), 1, "the test folder is one item");
    println!("a deleted folder holding 9 bytes: folder {}, size the shell gives {}", f[0].folder, f[0].size);
    assert!(matches!(recycle::delete_for_good(&[f[0].id.clone()], 0), Outcome::Done(_)));

    // What Empty would remove is the whole list: our item, put in again, is among it.
    std::fs::write(b.join("Bevel95 test same.txt"), b"x").unwrap();
    to_bin(&b.join("Bevel95 test same.txt"));
    let would = recycle::would_empty().unwrap();
    let mine = ours(&would, &b);
    assert_eq!(mine.len(), 1, "the seam names the test item among what Empty would remove");
    let id = mine[0].id.clone();
    assert!(matches!(recycle::delete_for_good(&[id], 0), Outcome::Done(_)), "and it is removed singly, never by Empty");

    std::fs::remove_dir_all(&root).unwrap();
}
