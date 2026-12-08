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

/// The watch mode (2026-12-08) starts no process, shows no window and takes no lock while it waits:
/// read in its own code (the functions after "The watch mode" up to `seen_after`), and
/// the released program refuses it under the test switch as it refuses the other mode (the refusal
/// comes before `taskbar_watch::parse`: the test below).
#[test]
fn the_watch_mode_starts_nothing_and_shows_nothing() {
    let main = include_str!("../src/main.rs");
    let start = main.find("// ---- The watch mode").expect("the watch mode's part");
    let end = main[start..].find("fn seen_after(").expect("the next function") + start;
    let watch = &main[start..end];
    for never in ["CreateProcess", "MessageBox", "run_restore", "one_at_a_time", "hold(", "ShellExecute", "WinExec", "CreateWindow"] {
        assert!(!watch.contains(never), "{never} in the watch mode");
    }
    // The bar's process: SYNCHRONIZE and the least query right, nothing more.
    assert!(watch.contains("OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)"));
    for right in ["PROCESS_TERMINATE", "PROCESS_VM_", "PROCESS_ALL_ACCESS", "PROCESS_DUP_HANDLE", "PROCESS_CREATE"] {
        assert!(!watch.contains(right), "{right}");
    }
}

#[test]
fn the_program_refuses_before_it_does_anything() {
    let main = include_str!("../src/main.rs");
    let body = &main[main.find("fn main()").expect("main")..];
    let refuse = body.find("std::process::exit(decide::REFUSED)").expect("the refusal");
    for later in ["one_at_a_time()", "bar_window()", "run_restore", "restore_here(", "places_for(", "taskbar_watch::parse(", "watch(mode"] {
        let at = body.find(later).unwrap_or_else(|| panic!("{later} in main"));
        assert!(refuse < at, "{later} comes only after the refusal");
    }
    // The stand-in exists only in the seam, compiled only with the feature.
    assert!(main.contains("#[cfg(feature = \"test-seam\")]\nmod seam;"));
    assert!(!main.contains("Pretend"), "no stand-in taskbar in the released program's own code");
    let cargo = include_str!("../Cargo.toml");
    assert!(!cargo.contains("default = [\"test-seam\"]") && !cargo.contains("default=[\"test-seam\"]"));
}
