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

#[test]
fn the_program_refuses_before_it_does_anything() {
    let main = include_str!("../src/main.rs");
    let body = &main[main.find("fn main()").expect("main")..];
    let refuse = body.find("std::process::exit(decide::REFUSED)").expect("the refusal");
    for later in ["one_at_a_time()", "bar_window()", "run_restore", "restore_here(", "places_for("] {
        let at = body.find(later).unwrap_or_else(|| panic!("{later} in main"));
        assert!(refuse < at, "{later} comes only after the refusal");
    }
    // The stand-in exists only in the seam, compiled only with the feature.
    assert!(main.contains("#[cfg(feature = \"test-seam\")]\nmod seam;"));
    assert!(!main.contains("Pretend"), "no stand-in taskbar in the released program's own code");
    let cargo = include_str!("../Cargo.toml");
    assert!(!cargo.contains("default = [\"test-seam\"]") && !cargo.contains("default=[\"test-seam\"]"));
}
