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
//! **One catch-up** (2026-12-24): a program that starts just as Windows' own taskbar is first for a moment
//! sends its icon there alone, and would be missing here until it changes it. So now and then, by the
//! clock only, the programs running are compared with Windows' own list of programs that show such icons
//! (`missing`), and everybody is asked once more when one of them has none here (`Ask::catch_up`). It
//! cannot become the circle again: the reason is that a PROGRAM WAS STARTED since the last asking, which
//! no icon message, no change of Windows' taskbar and no moment aside can bring about; what starts within
//! two minutes of an asking (other than the one for the taking of the place) is taken to be its own doing
//! and never counts; the same program is a reason once in a run, so there are never more catch-ups than
//! programs, whatever they do; and never two askings within ten minutes.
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
/// A catch-up comes at least this long after the last asking of any kind.
pub const CATCH_UP_MS: u64 = 600_000;
/// A program is missed only once it has been running this long: before, its icon may be on its way.
pub const STARTING_MS: u64 = 60_000;
/// A program started this soon after a catch-up (or after Explorer's taskbar made anew) may have been
/// started because of it: never a reason for the next.
pub const OWN_DOING_MS: u64 = 120_000;

/// Why programs are asked (the log's words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The stand-in came up: the start, the way back from Windows' taskbar, Explorer settled again.
    PlaceTaken,
    /// Explorer made its taskbar anew and told every program so; some answered to its window.
    ExplorerAnew,
    /// The catch-up: a program started since the last asking has no icon here (`Ask::catch_up`).
    IconMissing,
}

impl Why {
    pub fn words(self) -> &'static str {
        match self {
            Why::PlaceTaken => "Bevel95 took the taskbar's place",
            Why::ExplorerAnew => "Explorer made its taskbar anew",
            Why::IconMissing => "catching up, a program on Windows' own list of icons started since the last time and has none here",
        }
    }
}

/// A running program of Windows' own list of icons that has none here (`missing`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missing {
    /// The program, as a number made from its file's path (nothing of it is ever written anywhere).
    pub who: u64,
    /// How long it has been running (its oldest process).
    pub running_ms: u64,
}

/// The programs of `list` that run and have no icon here. `list`: the program files Windows' own taskbar
/// remembers to have shown an icon of, as it writes them (a whole path, or one that begins with a known
/// folder's GUID in braces: then the rest is compared). `running`: each process's program file and how
/// long it runs. `here`: the program files of the icons here. `never`: folders whose programs do not count
/// (Windows' own, Bevel95's own).
pub fn missing(list: &[String], running: &[(String, u64)], here: &[String], never: &[String]) -> Vec<Missing> {
    let list: Vec<String> = list.iter().map(|l| ending(l)).filter(|l| !l.is_empty()).collect();
    let here: Vec<String> = here.iter().map(|h| h.to_lowercase()).collect();
    let never: Vec<String> = never.iter().filter(|n| !n.is_empty()).map(|n| format!("{}\\", n.trim_end_matches('\\').to_lowercase())).collect();
    let mut found: Vec<(String, u64)> = Vec::new();
    for (path, ms) in running {
        let path = path.to_lowercase();
        if here.contains(&path) || never.iter().any(|n| path.starts_with(n.as_str())) || !list.iter().any(|l| path.ends_with(l.as_str())) {
            continue;
        }
        match found.iter_mut().find(|(p, _)| *p == path) {
            Some((_, longest)) => *longest = (*longest).max(*ms),
            None => found.push((path, *ms)),
        }
    }
    found
        .into_iter()
        .map(|(path, running_ms)| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            path.hash(&mut h);
            Missing { who: h.finish(), running_ms }
        })
        .collect()
}

/// An entry of Windows' list as the end of a path, in small letters: without the known folder's GUID it
/// may begin with (from the "\" after it).
fn ending(entry: &str) -> String {
    let rest = if entry.starts_with('{') { entry.split_once('}').map_or("", |(_, rest)| rest) } else { entry };
    // (Not a bare word: every path would end with an empty one.)
    if rest.contains('\\') { rest.to_lowercase() } else { String::new() }
}

#[derive(Clone, Copy, Debug)]
struct Due {
    why: Why,
    since: u64,
    /// Since when Bevel95's window has been the first (None: it was not at the last look).
    first_since: Option<u64>,
}

/// The one asking due, and the last one sent.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    due: Option<Due>,
    sent_at: Option<u64>,
    /// What the last one was for.
    sent_for: Option<Why>,
    sent: u32,
    /// The programs that were the reason of a catch-up in this run: never again.
    caught_up: Vec<u64>,
}

impl Ask {
    pub const fn new() -> Ask {
        Ask { due: None, sent_at: None, sent_for: None, sent: 0, caught_up: Vec::new() }
    }

    /// Whether a catch-up could come at all now: worth the comparison (`missing`).
    pub fn may_catch_up(&self, now: u64) -> bool {
        self.due.is_none() && self.sent_at.is_some_and(|at| now.saturating_sub(at) >= CATCH_UP_MS)
    }

    /// The comparison made by the clock, never because something happened: makes one more asking due if
    /// a program among `missing` was started since the last one (the module's text says why this cannot
    /// go in a circle). `in_place`: Bevel95 holds the taskbar's place, Explorer is there and settled, and
    /// nothing is ending. Says whether one is due now.
    pub fn catch_up(&mut self, now: u64, in_place: bool, missing: &[Missing]) -> bool {
        if !in_place || !self.may_catch_up(now) {
            return false;
        }
        let Some(at) = self.sent_at else { return false };
        let from = if self.sent_for == Some(Why::PlaceTaken) { at } else { at + OWN_DOING_MS };
        let started_since = |m: &&Missing| m.running_ms >= STARTING_MS && now.checked_sub(m.running_ms).is_some_and(|started| started > from);
        let new: Vec<u64> = missing.iter().filter(started_since).map(|m| m.who).filter(|who| !self.caught_up.contains(who)).collect();
        if new.is_empty() {
            return false;
        }
        self.caught_up.extend(new);
        self.want(Why::IconMissing, now);
        true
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
        self.sent_for = Some(why);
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

    const MINUTE: u64 = 60_000;

    /// Asked for the taking of the place at 0.7 s; then a comparison every minute until `to`, with what
    /// `missing` says at each; the minutes at which programs were asked again.
    fn minutes(ask: &mut Ask, to: u64, in_place: impl Fn(u64) -> bool, mut missing: impl FnMut(u64, u64) -> Vec<Missing>) -> Vec<u64> {
        ask.place_taken(0);
        assert_eq!(run(ask, 0, 5000, |_| true).len(), 1);
        let (mut asked, mut last) = (Vec::new(), 0);
        for minute in 1..=to {
            let now = minute * MINUTE;
            if ask.catch_up(now, in_place(minute), &missing(now, last)) {
                last = run(ask, now, now + 5000, |_| true)[0];
                asked.push(minute);
            }
        }
        asked
    }

    fn started_at(who: u64, at: u64, now: u64) -> Option<Missing> {
        (now >= at).then(|| Missing { who, running_ms: now - at })
    }

    /// What it is for: a program started three minutes after Bevel95 whose icon went to Windows' taskbar
    /// alone: asked for once, ten minutes after the last asking, and not again though it stays missing (it
    /// does not answer). One that ran before Bevel95 asked was asked then: never a reason; nothing
    /// missing: nobody is asked.
    #[test]
    fn a_program_missed_is_asked_for_once() {
        assert_eq!(minutes(&mut Ask::new(), 1000, |_| true, |now, _| started_at(1, 3 * MINUTE, now).into_iter().collect()), [11]);
        assert!(minutes(&mut Ask::new(), 1000, |_| true, |now, _| vec![Missing { who: 1, running_ms: now + 5 }]).is_empty());
        assert!(minutes(&mut Ask::new(), 1000, |_| true, |_, _| Vec::new()).is_empty());
        // Started late: given a minute to bring its icon by itself.
        assert_eq!(minutes(&mut Ask::new(), 1000, |_| true, |now, _| started_at(1, 30 * MINUTE, now).into_iter().collect()), [31]);
    }

    /// At most once in ten minutes, however many programs start and are missed.
    #[test]
    fn two_askings_are_never_nearer_than_ten_minutes() {
        let asked = minutes(&mut Ask::new(), 600, |_| true, |now, _| (0..600).filter_map(|n| started_at(n, n * MINUTE, now)).collect());
        assert!(asked.len() > 10 && asked[0] >= 10, "{asked:?}");
        assert!(asked.windows(2).all(|w| w[1] - w[0] >= 10), "{asked:?}");
    }

    /// The circle, in the worst case there could be: every asking makes a program start that shows no icon
    /// (each time another one): what an asking brings about within two minutes is never a reason. Later
    /// than that, the same program over and over is one once. So two askings at most from one cause.
    #[test]
    fn what_an_asking_brings_about_never_leads_to_another() {
        for after in [0, 1000, 30_000, OWN_DOING_MS] {
            // Another program each time (its number is the time it was started at).
            let asked = minutes(&mut Ask::new(), 10_000, |_| true, |now, last| started_at(last + after, last + after, now).into_iter().collect());
            assert!(asked.len() <= 1, "started {after} ms after each asking: {asked:?}");
        }
        for after in [0, 1000, OWN_DOING_MS + 1, 5 * MINUTE] {
            let asked = minutes(&mut Ask::new(), 10_000, |_| true, |now, last| started_at(7, last + after, now).into_iter().collect());
            assert!(asked.len() <= 1, "the same one {after} ms after each asking: {asked:?}");
        }
    }

    /// Never while Windows' taskbar shows, something is ending, or Explorer is gone or starting
    /// (`in_place` false); a place lost between the decision and the asking asks nobody; and never before
    /// anybody was asked at all.
    #[test]
    fn nobody_is_caught_up_with_while_the_place_is_not_held() {
        let lost = |now, _| started_at(1, 3 * MINUTE, now).into_iter().collect();
        assert!(minutes(&mut Ask::new(), 1000, |_| false, lost).is_empty());
        assert_eq!(minutes(&mut Ask::new(), 1000, |m| m >= 50, lost), [50], "held back, not forgotten");
        let mut ask = Ask::new();
        assert!(!ask.catch_up(60 * MINUTE, true, &[Missing { who: 1, running_ms: STARTING_MS }]));
        ask.place_taken(0);
        assert!(!ask.catch_up(60 * MINUTE, true, &[Missing { who: 1, running_ms: STARTING_MS }]), "one is due already");
        run(&mut ask, 0, 5000, |_| true);
        assert!(ask.catch_up(60 * MINUTE, true, &[Missing { who: 1, running_ms: STARTING_MS }]));
        ask.place_left();
        assert!(run(&mut ask, 60 * MINUTE, 61 * MINUTE, |_| true).is_empty());
    }

    /// Which programs count (all names made up): one of Windows' list that runs without an icon here, by
    /// its whole path or by what follows the known folder's GUID; not one that has an icon here (also of
    /// another of its processes), that does not run, that Windows' list does not name, or of a folder
    /// left out. Several processes of one program are one, as old as the oldest.
    #[test]
    fn the_comparison_finds_programs_without_an_icon_here() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let list = s(&[r"{6D809377-6AF0-444B-8957-A3773F02200E}\Alpha\alpha.exe", r"C:\Tools\beta.exe", r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\gamma.exe", "", "{broken", "word.exe"]);
        let running: Vec<(String, u64)> = [
            (r"C:\Program Files\Alpha\Alpha.exe", 100),
            (r"C:\Program Files\Alpha\alpha.exe", 900),
            (r"c:\tools\beta.exe", 50),
            (r"C:\Windows\System32\gamma.exe", 70),
            (r"C:\Other\delta.exe", 80),
            (r"C:\Other\word.exe", 80),
        ]
        .map(|(p, ms)| (p.to_string(), ms))
        .to_vec();
        let never = s(&[r"C:\Windows", ""]);
        let found = missing(&list, &running, &[], &never);
        assert_eq!(found.iter().map(|m| m.running_ms).collect::<Vec<_>>(), [900, 50]);
        assert_ne!(found[0].who, found[1].who);
        assert_eq!(missing(&list, &running, &s(&[r"C:\PROGRAM FILES\Alpha\alpha.exe"]), &never), [found[1]]);
        assert!(missing(&[], &running, &[], &never).is_empty(), "no such list on this Windows: never");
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
