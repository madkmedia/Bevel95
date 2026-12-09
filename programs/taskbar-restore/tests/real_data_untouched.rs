//! The released restore-taskbar.exe has no test mode (the review of 2026-12-06, finding 1: with
//! Bevel95's test switch set it had restored against a stand-in taskbar but removed the person's REAL
//! record). As `platform/winkit/tests/real_data_untouched.rs` guards the other programs, this guards
//! this one, without ever running it (a run that went wrong would act on this PC's real taskbar):
//! the program as cargo builds it holds none of the seam's code, and it refuses before anything else
//! when the switch is set (`decide::mode`'s rows are its unit tests).

const TEST_BUILD_MARK: &str = "bevel95-tests-localappdata";

fn holds(bytes: &[u8], what: &str) -> bool {
    bytes.windows(what.len()).any(|w| w == what.as_bytes())
}

#[test]
fn the_program_as_built_holds_no_test_seam() {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_restore-taskbar")).expect("the program is built");
    if cfg!(feature = "test-seam") {
        return; // (a trial build carries the mark on purpose; the workspace's tests build without it)
    }
    assert!(!holds(&exe, TEST_BUILD_MARK), "the seam's mark is not in the program");
    // The seam's mark is what install.ps1 and release.ps1 refuse (tools/no-test-build.ps1).
    let guard = include_str!("../../../tools/no-test-build.ps1");
    assert!(guard.contains(TEST_BUILD_MARK));
    let seam = include_str!("../src/seam.rs");
    assert!(seam.contains(&format!("TEST_BUILD_MARK: &str = \"{TEST_BUILD_MARK}\"")), "a trial build carries the mark");
    assert!(seam.contains("std::hint::black_box(TEST_BUILD_MARK)"), "and keeps it in the file");
}

/// The watch mode (2026-12-08) starts no process and shows no window, BY CONSTRUCTION (the review of
/// 2026-12-08: a scan of a part of main.rs did not cover what the watch mode reaches): it lives in
/// `watch.rs`, which uses only `restore.rs`, `decide.rs` and the trials' seam, and none of those
/// files holds a call that starts a process, shows a message box or makes a window. The bar's process
/// is opened with SYNCHRONIZE and the least query right, nothing more. The released program refuses
/// the watch mode under the test switch as it refuses the other mode (the test below).
#[test]
fn the_watch_mode_starts_nothing_and_shows_nothing() {
    let watch = include_str!("../src/watch.rs");
    let restore = include_str!("../src/restore.rs");
    let decide = include_str!("../src/decide.rs");
    let seam = include_str!("../src/seam.rs");
    for (name, code) in [("watch.rs", watch), ("restore.rs", restore), ("decide.rs", decide), ("seam.rs", seam)] {
        for never in ["CreateProcess", "MessageBox", "ShellExecute", "WinExec", "CreateWindow", "DialogBox", "std::process::Command", "run_restore", "ask_bar_to_end"] {
            assert!(!code.contains(never), "{never} in {name}");
        }
        for right in ["PROCESS_TERMINATE", "PROCESS_VM_", "PROCESS_ALL_ACCESS", "PROCESS_DUP_HANDLE", "PROCESS_CREATE"] {
            assert!(!code.contains(right), "{right} in {name}");
        }
    }
    // watch.rs reaches nothing of main.rs: only these modules of the crate.
    for line in watch.lines().filter(|l| l.contains("crate::")) {
        for part in line.split("crate::").skip(1) {
            assert!(["decide", "restore", "seam"].iter().any(|m| part.starts_with(m)), "watch.rs uses crate::{part}");
        }
    }
    assert!(watch.contains("OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, w.bar_pid)"));
    // The mouse pointers (the review of 2026-12-08, 5): Windows' own are reloaded only through the
    // session's mark (looked for and taken away, never added here), in one place.
    assert_eq!(restore.matches("SPI_SETCURSORS, 0").count(), 1);
    assert!(restore.contains("pointer_rule::give_back_with(&SessionMark::new(), false"));
    assert!(!restore.contains("GlobalAddAtom"));
    for (name, code) in [("watch.rs", watch), ("decide.rs", decide), ("main.rs", include_str!("../src/main.rs"))] {
        assert!(!code.contains("SPI_SETCURSORS"), "{name} reloads the pointers only through restore.rs");
    }
    // main.rs holds the person's mode only: the watch is one call.
    let main = include_str!("../src/main.rs");
    assert!(main.contains("Start::Watch(w) => std::process::exit(watch::run(mode, &w, dir.as_deref(), &local))"));
    assert!(main.contains("Start::Unknown => std::process::exit(decide::UNKNOWN_ARGUMENTS)"));
}

#[test]
fn the_program_refuses_before_it_does_anything() {
    let main = include_str!("../src/main.rs");
    let body = &main[main.find("fn main()").expect("main")..];
    let refuse = body.find("std::process::exit(decide::REFUSED)").expect("the refusal");
    for later in ["one_at_a_time()", "bar_window()", "run_restore", "restore_here(", "places_for(", "taskbar_watch::parse(", "watch::run("] {
        let at = body.find(later).unwrap_or_else(|| panic!("{later} in main"));
        assert!(refuse < at, "{later} comes only after the refusal");
    }
    // The stand-in exists only in the seam, compiled only with the feature.
    assert!(main.contains("#[cfg(feature = \"test-seam\")]\nmod seam;"));
    assert!(!main.contains("Pretend"), "no stand-in taskbar in the released program's own code");
    let cargo = include_str!("../Cargo.toml");
    assert!(!cargo.contains("default = [\"test-seam\"]") && !cargo.contains("default=[\"test-seam\"]"));
}
