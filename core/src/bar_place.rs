//! The bar's strip of the screen and the screen's work area (2026-12-08).
//!
//! The bar reserves its strip at the bottom of the main screen as an "appbar" (SHAppBarMessage:
//! ABM_NEW, then ABM_QUERYPOS and ABM_SETPOS with the strip `strip` gives), so that maximized
//! windows stop at its top edge. Windows answers through Explorer, which keeps the screen's work
//! area. Two reports showed maximized windows ending above the bar: a few pixels after changes of
//! look (the reservation still of another style's height) and about a whole bar on another PC.
//! Whatever lost or ignored the reservation, nothing looked back: the bar placed its window and
//! trusted that Explorer had done the same.
//!
//! This is the look back, as a rule without Windows: given the screen, its work area, the bar's
//! window, Windows' own taskbar window and the fullscreen state, `decide` says whether all is
//! well, whether the bar reserves its strip again, whether Windows' taskbar is asked to hide
//! itself again first (it still reserves its own strip), or whether the bar has tried enough.
//! `Watch` paces it (soon after every change of the bar's place, else every few seconds) and
//! bounds it (a few tries until the two agree, a limit for the whole run); `Watch::step` gives the
//! log line, numbers only.

use crate::start_failure::Edges;

/// Ticks of 100 ms between two looks while nothing changes: 3 s.
pub const CHECK_TICKS: u32 = 30;
/// Ticks after a change of the bar's place (a look, a size, a screen, Explorer's restart) before
/// the look: Explorer has had half a second to work the work area out.
pub const SOON_TICKS: u32 = 5;
/// Corrections in a row while the two disagree; then the bar leaves it and says so once.
pub const TRIES: u32 = 3;
/// Corrections in one run of the bar, whatever happened between them: never a loop.
pub const MOST: u32 = 20;
/// An auto-hidden Windows taskbar keeps this many pixels (or fewer) of itself on the screen;
/// one that shows more of itself at the bottom still reserves its strip.
pub const SLIVER: i32 = 4;

/// The strip of `height` pixels along the bottom of `monitor`: what the bar asks Windows for, and
/// (as Windows approves it) where its window goes.
pub fn strip(monitor: Edges, height: i32) -> Edges {
    Edges { left: monitor.left, top: monitor.bottom - height, right: monitor.right, bottom: monitor.bottom }
}

/// What is known at one look (all in the screen's own pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The bar is meant to reserve its strip now: it is Bevel95's (not switched to Windows'
    /// taskbar), shown, not hiding itself (Bevel95's own Auto hide reserves nothing), and the
    /// session is not ending.
    pub reserving: bool,
    /// The bar stepped behind a fullscreen window.
    pub fullscreen: bool,
    /// The main screen and its work area (GetMonitorInfo).
    pub monitor: Edges,
    pub work: Edges,
    /// The bar's window (GetWindowRect).
    pub bar: Edges,
    /// Windows' own taskbar window (Explorer's Shell_TrayWnd), when it was found: hidden or not,
    /// it stays where it is, and an auto-hidden one sits below the screen's edge but a sliver.
    pub windows_taskbar: Option<Edges>,
}

/// What a look found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// Nothing to compare: the bar reserves nothing now, a fullscreen window is in front, or the
    /// bar's window is not the bottom strip of the screen (another program's appbar below it, or
    /// a move in progress).
    NotNow,
    /// The work area ends exactly at the bar's top edge.
    Agree,
    /// The work area ends this many pixels above the bar's top: a strip of desktop between
    /// maximized windows and the bar.
    Gap(i32),
    /// The work area ends this many pixels below the bar's top: maximized windows run under it.
    Overlap(i32),
}

/// Compares the work area's bottom with the bar's top.
pub fn seen(f: &Facts) -> Seen {
    if !f.reserving || f.fullscreen {
        return Seen::NotNow;
    }
    let m = f.monitor;
    let b = f.bar;
    let bottom_strip = b.left == m.left && b.right == m.right && b.bottom == m.bottom && b.top > m.top && b.top < m.bottom;
    if !bottom_strip {
        return Seen::NotNow;
    }
    match f.work.bottom.cmp(&b.top) {
        std::cmp::Ordering::Equal => Seen::Agree,
        std::cmp::Ordering::Less => Seen::Gap(b.top - f.work.bottom),
        std::cmp::Ordering::Greater => Seen::Overlap(f.work.bottom - b.top),
    }
}

/// Windows' own taskbar still reserves its strip of `monitor`: its window lies along the bottom
/// edge, as wide as the screen, and more than a sliver of it is on the screen (auto-hide is not
/// in force: hiding its window gives no space back).
pub fn windows_reserves(monitor: Edges, taskbar: Option<Edges>) -> bool {
    let Some(t) = taskbar else {
        return false;
    };
    t.left <= monitor.left
        && t.right >= monitor.right
        && t.bottom >= monitor.bottom
        && t.top > monitor.top + monitor.height() / 2
        && t.top < monitor.bottom - SLIVER
}

/// What the bar does after a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing to compare now.
    Nothing,
    /// The two agree.
    Agree,
    /// Reserve the bar's strip again: given back and asked for afresh, so that Windows works the
    /// work area out anew.
    Reassert,
    /// Windows' own taskbar still reserves its strip: it is asked to hide itself again (the
    /// record's rules decide whether auto-hide may be switched on; nothing else is written), then
    /// the bar's strip is reserved again.
    Rehide,
    /// Enough tries: left as it is (said once).
    GiveUp,
}

/// The rule: `tries` corrections in a row so far, `total` in this run.
pub fn decide(f: &Facts, tries: u32, total: u32) -> Action {
    match seen(f) {
        Seen::NotNow => Action::Nothing,
        Seen::Agree => Action::Agree,
        Seen::Gap(_) | Seen::Overlap(_) if tries >= TRIES || total >= MOST => Action::GiveUp,
        Seen::Gap(_) if windows_reserves(f.monitor, f.windows_taskbar) => Action::Rehide,
        Seen::Gap(_) | Seen::Overlap(_) => Action::Reassert,
    }
}

/// The pace and the bounds of the looks, kept by the bar between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// Ticks until the next look.
    wait: u32,
    /// Corrections in a row (since the two last agreed).
    tries: u32,
    /// Corrections in this run.
    total: u32,
    /// The "left as it is" line was written for this disagreement.
    said: bool,
}

/// One look's outcome: what to do, and the log line (numbers only), if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub action: Action,
    pub line: Option<String>,
}

impl Watch {
    /// The bar's place changed (or should be looked at): look again soon.
    pub fn soon(&mut self) {
        self.wait = self.wait.min(SOON_TICKS);
    }

    /// Called every tick; true when a look is due now (and the next one is set `CHECK_TICKS` away).
    pub fn due(&mut self) -> bool {
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        self.wait = CHECK_TICKS;
        true
    }

    /// Corrections made in this run.
    pub fn total(&self) -> u32 {
        self.total
    }

    /// One look: decides, counts and words it. After a correction the next look comes soon.
    pub fn step(&mut self, f: &Facts) -> Step {
        let action = decide(f, self.tries, self.total);
        let numbers = format!(
            "work area bottom {}, bar {}..{}, screen bottom {}",
            f.work.bottom, f.bar.top, f.bar.bottom, f.monitor.bottom
        );
        let how_far = match seen(f) {
            Seen::Gap(n) => format!("the work area ends {n} px above the bar"),
            Seen::Overlap(n) => format!("the work area ends {n} px below the bar's top"),
            _ => String::new(),
        };
        let line = match action {
            Action::Nothing => None,
            Action::Agree => {
                let line = (self.tries > 0)
                    .then(|| format!("bar place: the work area meets the bar again after {} correction(s) ({numbers})", self.tries));
                self.tries = 0;
                self.said = false;
                line
            }
            Action::Reassert | Action::Rehide => {
                self.tries += 1;
                self.total += 1;
                self.soon();
                let what = if action == Action::Rehide {
                    let top = f.windows_taskbar.map_or(0, |t| t.top);
                    format!(
                        "Windows' own taskbar still reserves its strip (its top {top}): asking it to hide itself again, then reserving \
                         the bar's strip again"
                    )
                } else {
                    "reserving the bar's strip again".to_string()
                };
                Some(format!("bar place: {how_far} ({numbers}); {what} (try {}, {} this run)", self.tries, self.total))
            }
            Action::GiveUp => {
                if self.said {
                    None
                } else {
                    self.said = true;
                    let why = if self.total >= MOST {
                        format!("{MOST} corrections this run already")
                    } else {
                        format!("{} tries in a row", self.tries)
                    };
                    Some(format!("bar place: {how_far} ({numbers}) after {why}; left as it is"))
                }
            }
        };
        Step { action, line }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Scale;
    use crate::theme::{self, BarStyle, Depth, Era};

    const SCREEN: Edges = Edges { left: 0, top: 0, right: 2560, bottom: 1440 };

    fn work(bottom: i32) -> Edges {
        Edges { bottom, ..SCREEN }
    }

    /// The bar `height` px high at the screen's bottom, the work area ending at `work_bottom`.
    fn facts(height: i32, work_bottom: i32) -> Facts {
        Facts { reserving: true, fullscreen: false, monitor: SCREEN, work: work(work_bottom), bar: strip(SCREEN, height), windows_taskbar: None }
    }

    /// Windows' taskbar auto-hidden as measured on this PC (2 px on the screen, 72 high at 150%).
    const HIDDEN_TASKBAR: Edges = Edges { left: 0, top: 1438, right: 2560, bottom: 1510 };
    /// Windows' taskbar NOT auto-hidden (its window hidden, its strip still reserved).
    const RESERVING_TASKBAR: Edges = Edges { left: 0, top: 1368, right: 2560, bottom: 1440 };

    #[test]
    fn the_strip_is_the_bottom_of_the_screen() {
        assert_eq!(strip(SCREEN, 56), Edges { left: 0, top: 1384, right: 2560, bottom: 1440 });
        let second = Edges { left: -1920, top: 200, right: 0, bottom: 1280 };
        assert_eq!(strip(second, 42), Edges { left: -1920, top: 1238, right: 0, bottom: 1280 });
    }

    /// Every style's height at every size the bar can have (the quarter sizes rounded as the
    /// window is sized: `Scale::len`, the one computation for both): the bar agreeing with a work
    /// area that ends at its top is never corrected; a work area of another style's or size's
    /// height is, both ways.
    #[test]
    fn each_style_and_size_agrees_only_with_its_own_height() {
        let mut heights = Vec::new();
        for (era, style) in [(Era::Win95, BarStyle::Classic), (Era::Win98, BarStyle::Classic), (Era::Win2000, BarStyle::Classic), (Era::Win2000, BarStyle::Xp), (Era::Win2000, BarStyle::Seven)] {
            let rows = theme::bar_theme(era, Depth::TrueColor, style).bar.height;
            for quarters in 4..=16 {
                heights.push(Scale::from_quarters(quarters).len(rows));
            }
        }
        // Windows 7's own heights at 125%, 150% and 200% (drawn at the screen's pixels).
        for quarters in [5, 6, 8] {
            heights.push(crate::seven::Dpi::from_quarters(quarters).unwrap().height());
        }
        // The heights the brief names: 28 rows at 1.25 and 1.5, XP's 30 at 1.5, 7's 1.5.
        for h in [35, 42, 45, 56] {
            assert!(heights.contains(&h), "{h}");
        }
        for &h in &heights {
            let f = facts(h, SCREEN.bottom - h);
            assert_eq!(seen(&f), Seen::Agree, "{h}");
            assert_eq!(decide(&f, 0, 0), Action::Agree);
            for &other in heights.iter().filter(|&&o| o != h) {
                let f = facts(h, SCREEN.bottom - other);
                let expected = if other > h { Seen::Gap(other - h) } else { Seen::Overlap(h - other) };
                assert_eq!(seen(&f), expected, "{h} against {other}");
                assert_eq!(decide(&f, 0, 0), Action::Reassert, "{h} against {other}");
            }
        }
    }

    /// The person's report: classic 28 rows at size 2 (56 px) with XP's 60 still reserved.
    #[test]
    fn a_reservation_left_from_another_style_is_a_gap() {
        let f = facts(56, 1380);
        assert_eq!(seen(&f), Seen::Gap(4));
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
        // And the other way: XP's 60 with the classic 56 reserved: windows run under the bar.
        let f = facts(60, 1384);
        assert_eq!(seen(&f), Seen::Overlap(4));
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
    }

    #[test]
    fn nothing_is_compared_when_the_bar_reserves_nothing() {
        let gap = facts(56, 1300);
        // Switched to Windows' taskbar, Bevel95's own Auto hide, the session ending: not reserving.
        assert_eq!(decide(&Facts { reserving: false, ..gap }, 0, 0), Action::Nothing);
        // A fullscreen window in front.
        assert_eq!(decide(&Facts { fullscreen: true, ..gap }, 0, 0), Action::Nothing);
        // The bar's window not the bottom strip: sliding (Auto hide), above another appbar, or on
        // a screen it does not span.
        let up = Edges { top: 1300, bottom: 1356, ..gap.bar };
        assert_eq!(decide(&Facts { bar: up, ..gap }, 0, 0), Action::Nothing);
        let narrow = Edges { right: 1280, ..gap.bar };
        assert_eq!(decide(&Facts { bar: narrow, ..gap }, 0, 0), Action::Nothing);
        let below = Edges { top: 1440, bottom: 1496, ..gap.bar };
        assert_eq!(decide(&Facts { bar: below, ..gap }, 0, 0), Action::Nothing);
    }

    #[test]
    fn windows_own_strip_is_told_by_its_window() {
        assert!(!windows_reserves(SCREEN, None));
        assert!(!windows_reserves(SCREEN, Some(HIDDEN_TASKBAR)));
        assert!(windows_reserves(SCREEN, Some(RESERVING_TASKBAR)));
        // A taskbar at the top or on the side, or on another screen, does not reserve this bottom.
        assert!(!windows_reserves(SCREEN, Some(Edges { left: 0, top: 0, right: 2560, bottom: 72 })));
        assert!(!windows_reserves(SCREEN, Some(Edges { left: 0, top: 0, right: 72, bottom: 1440 })));
        assert!(!windows_reserves(SCREEN, Some(Edges { left: 2560, top: 1368, right: 4480, bottom: 1440 })));
        // Exactly the sliver: auto-hidden.
        assert!(!windows_reserves(SCREEN, Some(Edges { top: 1440 - SLIVER, ..HIDDEN_TASKBAR })));
        assert!(windows_reserves(SCREEN, Some(Edges { top: 1440 - SLIVER - 1, ..HIDDEN_TASKBAR })));
    }

    /// Case 2's shape: a gap of a whole Windows taskbar while Windows' taskbar is not auto-hidden:
    /// it is asked to hide itself first; an auto-hidden one is not.
    #[test]
    fn a_gap_with_windows_strip_still_reserved_asks_it_to_hide_again() {
        let f = Facts { windows_taskbar: Some(RESERVING_TASKBAR), ..facts(60, 1368) };
        assert_eq!(decide(&f, 0, 0), Action::Rehide);
        let f = Facts { windows_taskbar: Some(HIDDEN_TASKBAR), ..facts(60, 1368) };
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
        // An overlap is never Windows' strip: the bar's own reservation is too small.
        let f = Facts { windows_taskbar: Some(RESERVING_TASKBAR), ..facts(60, 1384) };
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
    }

    #[test]
    fn tries_are_bounded() {
        let f = facts(56, 1380);
        assert_eq!(decide(&f, TRIES - 1, 0), Action::Reassert);
        assert_eq!(decide(&f, TRIES, 0), Action::GiveUp);
        assert_eq!(decide(&f, 0, MOST), Action::GiveUp);
        // Agreement is agreement whatever was tried.
        assert_eq!(decide(&facts(56, 1384), TRIES, MOST), Action::Agree);
    }

    #[test]
    fn the_watch_looks_soon_after_a_change_and_then_every_few_seconds() {
        let mut w = Watch::default();
        assert!(w.due(), "the first tick looks");
        for _ in 0..CHECK_TICKS {
            assert!(!w.due());
        }
        assert!(w.due());
        w.soon();
        for _ in 0..SOON_TICKS {
            assert!(!w.due());
        }
        assert!(w.due());
        // `soon` never puts a nearer look further away.
        let mut w = Watch::default();
        w.soon();
        w.due();
        w.due();
        w.soon();
        let mut n = 0;
        while !w.due() {
            n += 1;
        }
        assert!(n <= SOON_TICKS);
    }

    /// A correction that works: one line for it, one when the two meet again, then quiet.
    #[test]
    fn a_correction_that_works_is_said_twice_and_then_nothing() {
        let mut w = Watch::default();
        let s = w.step(&facts(56, 1380));
        assert_eq!(s.action, Action::Reassert);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 4 px above the bar (work area bottom 1380, bar 1384..1440, screen bottom 1440); \
                 reserving the bar's strip again (try 1, 1 this run)"
            )
        );
        let s = w.step(&facts(56, 1384));
        assert_eq!(s.action, Action::Agree);
        assert_eq!(
            s.line.as_deref(),
            Some("bar place: the work area meets the bar again after 1 correction(s) (work area bottom 1384, bar 1384..1440, screen bottom 1440)")
        );
        let s = w.step(&facts(56, 1384));
        assert_eq!(s, Step { action: Action::Agree, line: None });
        assert_eq!(w.total(), 1);
    }

    /// A disagreement that stays: TRIES corrections, one line saying it is left, then silence;
    /// once they agree again a new disagreement gets its tries, up to MOST in the run.
    #[test]
    fn a_disagreement_that_stays_is_never_a_loop() {
        let mut w = Watch::default();
        let stuck = Facts { windows_taskbar: Some(RESERVING_TASKBAR), ..facts(60, 1368) };
        for n in 1..=TRIES {
            let s = w.step(&stuck);
            assert_eq!(s.action, Action::Rehide);
            let line = s.line.unwrap();
            assert!(line.contains("Windows' own taskbar still reserves its strip (its top 1368)"), "{line}");
            assert!(line.contains(&format!("(try {n}, {n} this run)")), "{line}");
        }
        let s = w.step(&stuck);
        assert_eq!(s.action, Action::GiveUp);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 12 px above the bar (work area bottom 1368, bar 1380..1440, screen bottom 1440) after 3 \
                 tries in a row; left as it is"
            )
        );
        for _ in 0..50 {
            assert_eq!(w.step(&stuck), Step { action: Action::GiveUp, line: None });
        }
        // A disagreement that comes and goes: bounded for the whole run.
        let mut w = Watch::default();
        let mut corrections = 0;
        let mut last = None;
        for _ in 0..200 {
            let s = w.step(&facts(56, 1380));
            if matches!(s.action, Action::Reassert | Action::Rehide) {
                corrections += 1;
            }
            if s.action == Action::GiveUp {
                last = s.line.or(last);
            }
            w.step(&facts(56, 1384));
        }
        assert_eq!(corrections, MOST);
        assert!(last.unwrap().contains("after 20 corrections this run already; left as it is"));
    }

    #[test]
    fn the_lines_hold_numbers_only() {
        let mut w = Watch::default();
        let s = w.step(&facts(60, 1384));
        let line = s.line.unwrap();
        assert!(line.starts_with("bar place: the work area ends 4 px below the bar's top (work area bottom 1384, bar 1380..1440"), "{line}");
    }
}
