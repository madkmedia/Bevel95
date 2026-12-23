//! When Bevel95 stands in Windows' taskbar's place, and when it gets out of the way (GitHub issue 99:
//! Explorer ended again and again while Bevel95 ran). The decisions only, on plain numbers; the
//! Windows side is the bar's `explorer_away.rs`.
//!
//! While Bevel95 stands in the taskbar's place, its stand-in "Shell_TrayWnd" is the first one every
//! program finds (Explorer's own parts included), Windows' taskbar is hidden and set to hide itself,
//! and the classic desktop belongs to Windows' desktop window. That is right for a running Explorer
//! and wrong for one that is only starting. So:
//!
//! - **Explorer gone** (the process that owns the taskbar whose place was taken has no taskbar window
//!   any more, or another process has it): out of the way at once (`Act::StepOut`).
//! - **A new Explorer** gets its place taken only once it has settled: its taskbar window is there and
//!   stays the same process's, it said "TaskbarCreated", its desktop is there, all that for a while
//!   (`SETTLE_MS`), and it answers.
//! - **The loop guard**: Explorer gone again within `NEAR_MS` of Bevel95 taking its place counts as a
//!   quick loss, and the next wait is longer; after `SETTLE_MS.len()` quick losses in a row Bevel95
//!   stays out of the way (its bar still shows) until the person switches back to it or starts it anew.

/// Explorer gone within this long of its place being taken is a quick loss.
pub const NEAR_MS: u64 = 120_000;
/// How long a new Explorer must have been there, whole, before its place is taken: after no quick
/// loss, after one, after two. After one more Bevel95 stays out.
pub const SETTLE_MS: [u64; 3] = [3_000, 15_000, 60_000];
/// A new Explorer whose "TaskbarCreated" or desktop never came is taken as whole after this long all
/// the same (the message may have been missed; an Explorer can be set up without a desktop).
pub const MISSED_MS: u64 = 30_000;
/// A settled Explorer that does not answer is asked again only this much later (each asking may wait).
pub const ASK_EVERY_MS: u64 = 2_000;
/// A living Explorer without a taskbar window for less than this is only making it anew.
pub const GRACE_MS: u64 = 1_000;

/// What the bar is to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    /// The stand-in away, the classic desktop away, nothing asked of or passed on to any Explorer.
    StepOut,
    /// The new Explorer has settled: its place taken, as at Bevel95's own start.
    TakePlace,
}

/// An answer, with a line for the log when there is something to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub act: Act,
    pub line: Option<String>,
}

impl Step {
    const NOTHING: Step = Step { act: Act::Nothing, line: None };
}

/// The Explorer a waiting Bevel95 sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    process: u32,
    since: u64,
    /// When it said "TaskbarCreated".
    created: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Standing in the place of the taskbar of `process`, since then.
    InPlace { process: u32, since: u64 },
    /// Out of the way, waiting for an Explorer to settle.
    Waiting { seen: Option<Seen>, ask_at: u64 },
    /// Out of the way for good: Explorer ended soon after its place was taken too often.
    StaysOut,
}

/// The watch, one for the bar (times in milliseconds of any one clock; `process` 0: no taskbar
/// window of Explorer's is there).
#[derive(Clone, Debug)]
pub struct Watch {
    stage: Stage,
    quick: usize,
    /// Since when the living Explorer whose place is taken has had no taskbar window.
    missing: Option<u64>,
}

impl Watch {
    /// Bevel95 comes up in the taskbar's place, or the person switches back to it: what was lost
    /// before is forgotten. A taskbar that is there has its place taken at once (Bevel95 starts in a
    /// running Windows); with none there Bevel95 waits for one.
    pub fn begin(now: u64, process: u32) -> Watch {
        let stage = if process != 0 { Stage::InPlace { process, since: now } } else { Stage::Waiting { seen: None, ask_at: 0 } };
        Watch { stage, quick: 0, missing: None }
    }

    /// Whether Bevel95 stands in the taskbar's place.
    pub fn in_place(&self) -> bool {
        matches!(self.stage, Stage::InPlace { .. })
    }

    /// The process whose taskbar's place was taken (0: out of the way).
    pub fn process(&self) -> u32 {
        if let Stage::InPlace { process, .. } = self.stage { process } else { 0 }
    }

    /// Before a `look` that found no taskbar window: whether that is only a living Explorer making its
    /// window anew (`lives`: the process whose place is taken still runs), which is left `GRACE_MS`.
    pub fn only_remaking(&mut self, now: u64, process: u32, lives: impl FnOnce() -> bool) -> bool {
        if !self.in_place() || process != 0 || !lives() {
            self.missing = None;
            return false;
        }
        now.saturating_sub(*self.missing.get_or_insert(now)) < GRACE_MS
    }

    /// One look: the process owning Windows' taskbar window now, whether its desktop is there, and
    /// whether the taskbar answers. The last two are asked only when they decide.
    pub fn look(&mut self, now: u64, process: u32, desktop: impl FnOnce() -> bool, answers: impl FnOnce() -> bool) -> Step {
        match self.stage {
            Stage::InPlace { process: had, .. } if process == had => Step::NOTHING,
            Stage::InPlace { since, .. } => self.lost(now, since, process),
            Stage::StaysOut => Step::NOTHING,
            Stage::Waiting { seen, ask_at } => {
                // Another Explorer than the one seen (or none): the wait begins again.
                let seen = match seen {
                    Some(s) if s.process == process => Some(s),
                    _ => (process != 0).then_some(Seen { process, since: now, created: None }),
                };
                self.stage = Stage::Waiting { seen, ask_at };
                let Some(s) = seen else { return Step::NOTHING };
                let settle = SETTLE_MS[self.quick];
                let whole = s.created.is_some_and(|at| now.saturating_sub(at) >= settle) && desktop();
                let missed = now.saturating_sub(s.since) >= settle + MISSED_MS;
                if !(whole || missed) || now < ask_at {
                    return Step::NOTHING;
                }
                if !answers() {
                    self.stage = Stage::Waiting { seen, ask_at: now + ASK_EVERY_MS };
                    return Step::NOTHING;
                }
                self.stage = Stage::InPlace { process, since: now };
                let how = if whole { "" } else { " (without its usual sign)" };
                Step { act: Act::TakePlace, line: Some(format!("explorer: a new Explorer has settled{how} after {} ms; Bevel95 takes its place again", now.saturating_sub(s.since))) }
            }
        }
    }

    /// "TaskbarCreated" heard (not Bevel95's own), after a `look` with the same facts: true when it
    /// came from the Explorer whose place is taken (it lives and made its taskbar anew, as after a
    /// change of the screen's scale), so the place is only to be taken up afresh.
    pub fn created(&mut self, now: u64) -> bool {
        match &mut self.stage {
            Stage::InPlace { .. } => true,
            Stage::Waiting { seen: Some(s), .. } => {
                s.created.get_or_insert(now);
                false
            }
            _ => false,
        }
    }

    fn lost(&mut self, now: u64, since: u64, process: u32) -> Step {
        let stayed = now.saturating_sub(since);
        self.quick = if stayed < NEAR_MS { self.quick + 1 } else { 0 };
        let what = if process == 0 { "Windows' taskbar is gone (Explorer ended or is starting again)" } else { "another Explorer has the taskbar" };
        let Some(wait) = SETTLE_MS.get(self.quick) else {
            self.stage = Stage::StaysOut;
            return Step {
                act: Act::StepOut,
                line: Some(format!(
                    "explorer: {what}, {} s after Bevel95 took its place, for the {}rd time in a row: Bevel95 stays out of its way now \
                     (the bar still shows; no notification area, no classic desktop). Ctrl+Win+T twice, or starting Bevel95 again, tries again",
                    stayed / 1000,
                    self.quick
                )),
            };
        };
        self.stage = Stage::Waiting { seen: (process != 0).then_some(Seen { process, since: now, created: None }), ask_at: 0 };
        let soon = if self.quick > 0 { format!(" only {} s after Bevel95 took its place (time {} in a row)", stayed / 1000, self.quick) } else { String::new() };
        Step { act: Act::StepOut, line: Some(format!("explorer: {what}{soon}; Bevel95 gets out of its way until it has been back for {} s", wait / 1000)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(w: &mut Watch, now: u64, process: u32) -> Act {
        w.look(now, process, || true, || true).act
    }

    /// A whole Explorer seen at `at` and settled; the time its place was taken.
    fn comes_back(w: &mut Watch, at: u64, process: u32) -> u64 {
        assert_eq!(look(w, at, process), Act::Nothing);
        assert!(!w.created(at + 200));
        (at + 200..).step_by(100).take(2_000).find(|&t| look(w, t, process) == Act::TakePlace).expect("taken again")
    }

    #[test]
    fn a_running_explorer_has_its_place_taken_at_once_and_kept() {
        let mut w = Watch::begin(0, 7);
        assert!(w.in_place());
        assert_eq!(w.process(), 7);
        for t in (0..1_000_000).step_by(10_000) {
            assert_eq!(w.look(t, 7, || panic!("not asked"), || panic!("not asked")), Step::NOTHING);
        }
        assert!(w.created(5), "its own Explorer says it again (a change of scale): only taken up afresh");
        assert!(w.in_place());
    }

    #[test]
    fn explorer_gone_or_replaced_is_answered_at_once() {
        let mut w = Watch::begin(0, 7);
        let step = w.look(NEAR_MS, 0, || true, || true);
        assert_eq!(step.act, Act::StepOut);
        assert!(step.line.is_some() && !w.in_place() && w.process() == 0);
        assert_eq!(look(&mut w, NEAR_MS + 100, 0), Act::Nothing, "said once");
        // Another process has the taskbar before Bevel95 saw the first go.
        let mut w = Watch::begin(0, 7);
        assert_eq!(look(&mut w, NEAR_MS, 8), Act::StepOut);
        assert!(!w.created(NEAR_MS), "the new one's sign is no reason to take its place now");
        assert_eq!(look(&mut w, NEAR_MS + 100, 8), Act::Nothing);
    }

    /// A healthy Explorer that makes its taskbar window anew is not taken for gone; one that ended,
    /// or stays without a taskbar, is.
    #[test]
    fn a_living_explorer_gets_a_moment_to_make_its_taskbar_anew() {
        let mut w = Watch::begin(0, 7);
        assert!(w.only_remaking(500, 0, || true));
        assert!(w.only_remaking(500 + GRACE_MS - 1, 0, || true));
        assert!(!w.only_remaking(700, 7, || panic!("not asked: its taskbar is there")));
        assert!(w.only_remaking(5_000, 0, || true), "a new moment");
        assert!(!w.only_remaking(5_000 + GRACE_MS, 0, || true), "too long");
        assert!(!w.only_remaking(5_100, 0, || false), "it ended: at once");
        assert!(!w.only_remaking(5_100, 8, || panic!("not asked: another one's taskbar")));
        look(&mut w, 5_100, 0);
        assert!(!w.only_remaking(5_200, 0, || panic!("not asked: out of the way")));
    }

    #[test]
    fn a_new_explorer_must_settle_first() {
        let start = NEAR_MS;
        let mut w = Watch::begin(0, 7);
        look(&mut w, start, 0);
        // There, but it has not said TaskbarCreated: not yet, and it is not asked anything.
        assert_eq!(w.look(start + 500, 8, || true, || panic!("a starting Explorer is not asked")).act, Act::Nothing);
        assert_eq!(w.look(start + 9_000, 8, || true, || panic!("a starting Explorer is not asked")).act, Act::Nothing);
        w.created(start + 9_000);
        assert_eq!(w.look(start + 9_000 + SETTLE_MS[0] - 1, 8, || true, || panic!("too early")).act, Act::Nothing);
        // No desktop yet.
        assert_eq!(w.look(start + 9_000 + SETTLE_MS[0], 8, || false, || panic!("not whole")).act, Act::Nothing);
        // Busy: asked again only a little later.
        let t = start + 13_000;
        assert_eq!(w.look(t, 8, || true, || false).act, Act::Nothing);
        assert_eq!(w.look(t + ASK_EVERY_MS - 1, 8, || true, || panic!("asked again too soon")).act, Act::Nothing);
        let step = w.look(t + ASK_EVERY_MS, 8, || true, || true);
        assert_eq!(step.act, Act::TakePlace);
        assert!(w.in_place() && w.process() == 8 && step.line.is_some());
    }

    #[test]
    fn an_explorer_that_dies_while_starting_begins_the_wait_again_and_is_not_bevel95s_doing() {
        let mut w = Watch::begin(0, 7);
        let mut t = NEAR_MS;
        look(&mut w, t, 0);
        // Ten Explorers that each live two seconds: never one taken, never counted as a quick loss.
        for process in 10..20 {
            for _ in 0..20 {
                t += 100;
                assert_eq!(look(&mut w, t, process), Act::Nothing);
                w.created(t);
            }
        }
        let back = t + 100;
        assert_eq!(comes_back(&mut w, back, 30), back + 200 + SETTLE_MS[0], "the first wait still");
    }

    #[test]
    fn a_missed_sign_or_a_missing_desktop_does_not_keep_bevel95_away_for_ever() {
        for (says, desktop) in [(false, true), (true, false), (false, false)] {
            let mut w = Watch::begin(0, 7);
            look(&mut w, NEAR_MS, 0);
            look(&mut w, NEAR_MS, 8);
            if says {
                w.created(NEAR_MS);
            }
            let due = NEAR_MS + SETTLE_MS[0] + MISSED_MS;
            assert_eq!(w.look(due - 1, 8, || desktop, || true).act, Act::Nothing);
            assert_eq!(w.look(due, 8, || desktop, || true).act, Act::TakePlace);
        }
    }

    /// The loop guard: an Explorer that ends soon after each time its place was taken is left longer
    /// each time, then for good; the whole of it touches Explorer four times and no more.
    #[test]
    fn a_loop_is_never_fed() {
        let (mut w, mut t, mut process, mut waits) = (Watch::begin(0, 1), 1_000, 1, Vec::new());
        let mut taken = 1;
        loop {
            // It ends one second after its place was taken.
            let step = w.look(t, 0, || true, || true);
            assert_eq!(step.act, Act::StepOut);
            process += 1;
            if w.stage == Stage::StaysOut {
                assert!(step.line.unwrap().contains("stays out of its way"));
                break;
            }
            let at = comes_back(&mut w, t + 500, process);
            waits.push(at - t - 700);
            taken += 1;
            t = at + 1_000;
        }
        // The start's own place counts too: the first loss is already a quick one.
        assert_eq!(waits, [SETTLE_MS[1], SETTLE_MS[2]]);
        assert_eq!(taken, 3);
        // Out for good: whatever comes, nothing is asked and nothing done.
        for p in [0, 50, 51] {
            assert!(!w.created(t));
            assert_eq!(w.look(t + 10_000_000, p, || panic!("not asked"), || panic!("not asked")), Step::NOTHING);
        }
        assert!(!w.in_place());
        // The person switches back to Bevel95 (or starts it again): from the beginning.
        assert!(Watch::begin(t, 51).in_place());
    }

    #[test]
    fn a_loss_long_after_is_no_loop() {
        let mut w = Watch::begin(0, 1);
        let mut t = NEAR_MS;
        for process in 2..12 {
            assert_eq!(look(&mut w, t, 0), Act::StepOut);
            let at = comes_back(&mut w, t + 500, process);
            assert_eq!(at - t, 700 + SETTLE_MS[0], "the short wait every time");
            t = at + NEAR_MS;
        }
    }

    #[test]
    fn without_a_taskbar_at_the_start_bevel95_waits_for_one() {
        let mut w = Watch::begin(0, 0);
        assert!(!w.in_place());
        assert_eq!(look(&mut w, 100, 0), Act::Nothing);
        comes_back(&mut w, 5_000, 9);
        assert!(w.in_place());
    }
}
