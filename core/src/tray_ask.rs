//! When programs are asked for their notification icons ("TaskbarCreated", sent to every window): ONCE
//! each time Bevel95 takes the taskbar's place, and never again until it takes it anew (GitHub issue
//! 105, 2026-12-23).
//!
//! Until 0.3.3 they were asked at the start, once more 3 s later, and again 3 s after every moment in
//! which the stand-in had stepped aside for the bar's reservation. Every program answers by adding its
//! icon again, some by taking it away first; Windows' own taskbar gets those too, tells the appbars that
//! something changed, the bar asks for its strip again, the stand-in steps aside for that, and the
//! programs were asked again: a circle without an end, one round every 6 s in the report's log, in which
//! an icon went and came and every program's taskbar code ran each time. A program that adds a NEW icon
//! at each asking, trusting that a new taskbar starts empty, also left one more of the same each round.
//!
//! What the second asking was for: just after its own taskbar was hidden, Windows puts it in front for a
//! moment or two (0.1 to 0.4 s after the start, measured), and a program that answers then sends its icon
//! there. So the one asking now waits until Bevel95's window has stayed the first for `SETTLED_MS`, at
//! most `AT_MOST_MS`; and while the answers come (`collecting`) the caller looks after that window more
//! often and lets nothing step it aside that can wait.
//!
//! Milliseconds of the program's own clock; no Windows here.

/// Bevel95's window has been the first this long without a break: the programs are asked.
pub const SETTLED_MS: u64 = 700;
/// It never stayed first that long: asked all the same this long after the place was taken.
pub const AT_MOST_MS: u64 = 3000;
/// The answers are taken to be in this long after the asking.
pub const ANSWERS_MS: u64 = 5000;
/// Explorer's own "TaskbarCreated" (it made its taskbar anew) is followed by an asking of Bevel95's,
/// but not when Bevel95 asked less than this ago: two programs that each answer the other's message
/// would go on for ever.
pub const ECHO_MS: u64 = 10_000;

/// Why programs are asked (the log's words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The stand-in came up: the start, the way back from Windows' taskbar, Explorer settled again.
    PlaceTaken,
    /// Explorer made its taskbar anew and told every program so; some answered to its window.
    ExplorerAnew,
}

impl Why {
    pub fn words(self) -> &'static str {
        match self {
            Why::PlaceTaken => "Bevel95 took the taskbar's place",
            Why::ExplorerAnew => "Explorer made its taskbar anew",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Due {
    why: Why,
    since: u64,
    /// Since when Bevel95's window has been the first (None: it was not at the last look).
    first_since: Option<u64>,
}

/// The one asking due, and the last one sent.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    due: Option<Due>,
    sent_at: Option<u64>,
    sent: u32,
}

impl Ask {
    pub const fn new() -> Ask {
        Ask { due: None, sent_at: None, sent: 0 }
    }

    /// The stand-in came up: one asking is due (one already due stays the only one).
    pub fn place_taken(&mut self, now: u64) {
        self.want(Why::PlaceTaken, now);
    }

    /// Explorer's own "TaskbarCreated" from the Explorer whose place is taken: one asking is due, unless
    /// Bevel95 asked a moment ago (`ECHO_MS`). Says whether one is due now.
    pub fn explorer_anew(&mut self, now: u64) -> bool {
        if self.due.is_none() && self.sent_at.is_some_and(|at| now.saturating_sub(at) < ECHO_MS) {
            return false;
        }
        self.want(Why::ExplorerAnew, now);
        true
    }

    fn want(&mut self, why: Why, now: u64) {
        if self.due.is_none() {
            self.due = Some(Due { why, since: now, first_since: None });
        }
    }

    /// The stand-in went: nobody is asked on its behalf.
    pub fn place_left(&mut self) {
        self.due = None;
    }

    /// One look, `first` whether Bevel95's window is the first one programs find: what to ask for now,
    /// at most once for each time it became due.
    pub fn look(&mut self, now: u64, first: bool) -> Option<Why> {
        let due = self.due.as_mut()?;
        due.first_since = if first { due.first_since.or(Some(now)) } else { None };
        let settled = due.first_since.is_some_and(|at| now.saturating_sub(at) >= SETTLED_MS);
        if !settled && now.saturating_sub(due.since) < AT_MOST_MS {
            return None;
        }
        let why = due.why;
        self.due = None;
        self.sent_at = Some(now);
        self.sent += 1;
        Some(why)
    }

    /// How many times programs were asked in this run.
    pub fn sent(&self) -> u32 {
        self.sent
    }

    /// Programs are about to be asked, or their answers are still coming.
    pub fn collecting(&self, now: u64) -> bool {
        self.due.is_some() || self.sent_at.is_some_and(|at| now.saturating_sub(at) < ANSWERS_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks every 15 ms from `from` to `to`; the times at which programs were asked.
    fn run(ask: &mut Ask, from: u64, to: u64, first: impl Fn(u64) -> bool) -> Vec<u64> {
        (from..to).step_by(15).filter(|&t| ask.look(t, first(t)).is_some()).collect()
    }

    /// The place taken once, a whole hour: asked once, as soon as the window stayed first.
    #[test]
    fn programs_are_asked_once_for_each_taking_of_the_place() {
        let mut ask = Ask::new();
        ask.place_taken(0);
        let asked = run(&mut ask, 0, 3_600_000, |_| true);
        assert_eq!(asked, [705], "once, settled");
        // Taken again (the way back from Windows' taskbar): once more.
        ask.place_left();
        ask.place_taken(4_000_000);
        assert_eq!(run(&mut ask, 4_000_000, 5_000_000, |_| true).len(), 1);
        assert_eq!(ask.sent(), 2);
    }

    /// Windows' taskbar comes in front for a moment (as measured: 0.14 and 0.23 s after the start):
    /// asked only once Bevel95's window has stayed first since; one that never does: at the limit.
    #[test]
    fn the_asking_waits_until_the_window_stays_first() {
        let mut ask = Ask::new();
        ask.place_taken(0);
        let asked = run(&mut ask, 0, 60_000, |t| !(135..=150).contains(&t) && !(225..=240).contains(&t));
        assert_eq!(asked, [960]);
        let mut ask = Ask::new();
        ask.place_taken(0);
        assert_eq!(run(&mut ask, 0, 60_000, |t| t % 300 != 0), [AT_MOST_MS]);
    }

    /// The report's circle (GitHub issue 105): the programs' answers make the bar reserve its strip
    /// again and again, the stand-in aside each time. Nothing of that asks anybody again.
    #[test]
    fn the_answers_to_an_asking_never_lead_to_another() {
        let mut ask = Ask::new();
        ask.place_taken(0);
        // Aside for a look 0.2 s after every asking and 3 s after it, as in the log.
        let asked = run(&mut ask, 0, 600_000, |t| t < 705 || (t - 705) % 6000 > 15);
        assert_eq!(asked.len(), 1);
    }

    #[test]
    fn the_place_left_before_the_asking_asks_nobody() {
        let mut ask = Ask::new();
        ask.place_taken(0);
        ask.place_left();
        assert!(run(&mut ask, 0, 10_000, |_| true).is_empty());
    }

    /// Explorer made its taskbar anew: one asking; its message right after Bevel95's own (another
    /// program answering it) none, however long the two would go on.
    #[test]
    fn explorers_own_message_is_followed_once_and_an_echo_never() {
        let mut ask = Ask::new();
        ask.place_taken(0);
        assert_eq!(run(&mut ask, 0, 60_000, |_| true).len(), 1);
        assert!(ask.explorer_anew(60_000));
        assert!(ask.explorer_anew(60_100), "still the same one");
        let asked = run(&mut ask, 60_000, 70_000, |_| true);
        assert_eq!(asked.len(), 1);
        assert!(!ask.explorer_anew(asked[0] + 50));
        assert!(run(&mut ask, asked[0] + 50, 600_000, |_| true).is_empty());
    }

    #[test]
    fn the_answers_are_waited_for_and_then_no_longer() {
        let mut ask = Ask::new();
        assert!(!ask.collecting(0));
        ask.place_taken(0);
        assert!(ask.collecting(10));
        let at = run(&mut ask, 0, 2000, |_| true)[0];
        assert!(ask.collecting(at + ANSWERS_MS - 1) && !ask.collecting(at + ANSWERS_MS));
    }
}
