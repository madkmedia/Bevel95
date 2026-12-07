//! What OK and Apply do in a file's or folder's Properties window, decided before anything is done
//! (as `drag::plan` and `appwiz::plan`): only what the person changed, item by item, and nothing
//! for an item that already is as asked.

/// One attribute box: Read-only, Hidden, Archive, System.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bit {
    ReadOnly,
    Hidden,
    Archive,
    System,
}

impl Bit {
    pub const ALL: [Bit; 4] = [Bit::ReadOnly, Bit::Hidden, Bit::Archive, Bit::System];

    /// Windows' FILE_ATTRIBUTE_ value.
    pub fn mask(self) -> u32 {
        match self {
            Bit::ReadOnly => 0x1,
            Bit::Hidden => 0x2,
            Bit::System => 0x4,
            Bit::Archive => 0x20,
        }
    }

    fn index(self) -> usize {
        match self {
            Bit::ReadOnly => 0,
            Bit::Hidden => 1,
            Bit::Archive => 2,
            Bit::System => 3,
        }
    }
}

/// A check box's state: three-state only for several items that differ (the templates' boxes
/// were made three-state by the shell then).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tri {
    Off,
    On,
    /// The items differ: each keeps its own.
    Mixed,
}

/// The four boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boxes(pub [Tri; 4]);

impl Boxes {
    /// The boxes of items with these attribute words: a box is on or off when every item agrees,
    /// mixed when they differ.
    pub fn of(attrs: &[u32]) -> Boxes {
        let mut b = [Tri::Off; 4];
        for bit in Bit::ALL {
            let on = attrs.iter().filter(|&&a| a & bit.mask() != 0).count();
            b[bit.index()] = if on == 0 {
                Tri::Off
            } else if on == attrs.len() {
                Tri::On
            } else {
                Tri::Mixed
            };
        }
        Boxes(b)
    }

    pub fn get(&self, bit: Bit) -> Tri {
        self.0[bit.index()]
    }

    pub fn set(&mut self, bit: Bit, t: Tri) {
        self.0[bit.index()] = t;
    }
}

/// A click (or Space, or its access key) on a box: a box that opened mixed goes mixed, on, off,
/// mixed again (Windows' BS_AUTO3STATE); any other goes on and off.
pub fn next(now: Tri, opened_mixed: bool) -> Tri {
    match (now, opened_mixed) {
        (Tri::Off, _) => Tri::On,
        (Tri::On, true) => Tri::Mixed,
        (Tri::On, false) => Tri::Off,
        (Tri::Mixed, _) => Tri::On,
    }
}

/// One thing OK or Apply does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Sets the item's attribute word from `from` to `to` (only the boxes changed differ).
    Attributes { id: String, from: u32, to: u32 },
    /// Renames the item (2000's name box) to the name typed.
    Rename { id: String, to: String },
}

/// What OK or Apply does: for every box the person changed from what was applied last (and that
/// is not left mixed), each item whose bit differs gets it set or cleared, its other bits as they
/// are; then a changed name (2000) renames the one item. Nothing changed: nothing at all.
pub fn plan(items: &[(String, u32)], applied: Boxes, shown: Boxes, rename: Option<(String, String)>) -> Vec<Step> {
    let mut steps = Vec::new();
    for (id, attrs) in items {
        let mut to = *attrs;
        for bit in Bit::ALL {
            let wanted = shown.get(bit);
            if wanted == applied.get(bit) {
                continue;
            }
            match wanted {
                Tri::On => to |= bit.mask(),
                Tri::Off => to &= !bit.mask(),
                Tri::Mixed => {}
            }
        }
        if to != *attrs {
            steps.push(Step::Attributes { id: id.clone(), from: *attrs, to });
        }
    }
    if let Some((id, to)) = rename {
        steps.push(Step::Rename { id, to });
    }
    steps
}

/// How carrying out a plan went: the steps done, and the one that failed (with Windows' error
/// number), after which nothing more was tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub done: Vec<Step>,
    pub failed: Option<(Step, u32)>,
}

/// Carries out `steps` in order with `run`, stopping at the first failure (the message names it;
/// what was done before it stays done, what follows is not tried).
pub fn carry_out(steps: Vec<Step>, mut run: impl FnMut(&Step) -> Result<(), u32>) -> Outcome {
    let mut done = Vec::new();
    for step in steps {
        match run(&step) {
            Ok(()) => done.push(step),
            Err(e) => return Outcome { done, failed: Some((step, e)) },
        }
    }
    Outcome { done, failed: None }
}

/// After an outcome: the items' attribute words as they now are (each step done takes its `to`).
pub fn after(items: &mut [(String, u32)], outcome: &Outcome) {
    for step in &outcome.done {
        if let Step::Attributes { id, to, .. } = step
            && let Some(item) = items.iter_mut().find(|(i, _)| i == id)
        {
            item.1 = *to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RO: u32 = 0x1;
    const H: u32 = 0x2;
    const A: u32 = 0x20;

    fn items(list: &[(&str, u32)]) -> Vec<(String, u32)> {
        list.iter().map(|(i, a)| (i.to_string(), *a)).collect()
    }

    #[test]
    fn boxes_are_three_state_only_where_items_differ() {
        let b = Boxes::of(&[A, A | RO, A | H]);
        assert_eq!(b.get(Bit::Archive), Tri::On);
        assert_eq!(b.get(Bit::ReadOnly), Tri::Mixed);
        assert_eq!(b.get(Bit::Hidden), Tri::Mixed);
        assert_eq!(b.get(Bit::System), Tri::Off);
        // A box that opened mixed goes through mixed again; the others only on and off.
        assert_eq!(next(Tri::Mixed, true), Tri::On);
        assert_eq!(next(Tri::On, true), Tri::Mixed);
        assert_eq!(next(Tri::Off, true), Tri::On);
        assert_eq!(next(Tri::On, false), Tri::Off);
        assert_eq!(next(Tri::Off, false), Tri::On);
    }

    #[test]
    fn apply_does_only_what_changed() {
        let one = items(&[("C:\\t\\a.txt", A)]);
        let start = Boxes::of(&[A]);
        // Nothing changed: nothing at all.
        assert_eq!(plan(&one, start, start, None), Vec::new());
        // One box.
        let mut shown = start;
        shown.set(Bit::ReadOnly, Tri::On);
        assert_eq!(plan(&one, start, shown, None), vec![Step::Attributes { id: "C:\\t\\a.txt".into(), from: A, to: A | RO }]);
        // A box changed and put back: nothing (Apply stays usable, as on the PCs, and does nothing).
        shown.set(Bit::ReadOnly, Tri::Off);
        assert_eq!(plan(&one, start, shown, None), Vec::new());
        // A rename and a box: the box first, then the rename of the item.
        shown.set(Bit::Archive, Tri::Off);
        assert_eq!(
            plan(&one, start, shown, Some(("C:\\t\\a.txt".into(), "b.txt".into()))),
            vec![Step::Attributes { id: "C:\\t\\a.txt".into(), from: A, to: 0 }, Step::Rename { id: "C:\\t\\a.txt".into(), to: "b.txt".into() }]
        );
    }

    #[test]
    fn several_items_change_only_where_they_differ_from_the_box() {
        let several = items(&[("a", A), ("b", A | RO), ("c", 0)]);
        let start = Boxes::of(&[A, A | RO, 0]);
        assert_eq!(start.get(Bit::ReadOnly), Tri::Mixed);
        // Read-only ticked for all: only a and c change, and only that bit.
        let mut shown = start;
        shown.set(Bit::ReadOnly, Tri::On);
        assert_eq!(plan(&several, start, shown, None), vec![
            Step::Attributes { id: "a".into(), from: A, to: A | RO },
            Step::Attributes { id: "c".into(), from: 0, to: RO },
        ]);
        // Left mixed (clicked round to mixed again): nothing.
        shown.set(Bit::ReadOnly, Tri::Mixed);
        assert_eq!(plan(&several, start, shown, None), Vec::new());
    }

    #[test]
    fn a_failure_in_the_middle_stops_there_and_keeps_what_was_done() {
        let mut several = items(&[("a", 0), ("b", 0), ("c", 0)]);
        let start = Boxes::of(&[0, 0, 0]);
        let mut shown = start;
        shown.set(Bit::Hidden, Tri::On);
        let steps = plan(&several, start, shown, None);
        assert_eq!(steps.len(), 3);
        let mut tried = Vec::new();
        let outcome = carry_out(steps, |s| {
            let Step::Attributes { id, .. } = s else { return Ok(()) };
            tried.push(id.clone());
            if id == "b" { Err(5) } else { Ok(()) }
        });
        assert_eq!(tried, ["a", "b"], "nothing is tried after the failure");
        assert_eq!(outcome.done.len(), 1);
        assert_eq!(outcome.failed.as_ref().map(|(_, e)| *e), Some(5));
        after(&mut several, &outcome);
        assert_eq!(several, items(&[("a", H), ("b", 0), ("c", 0)]));
        // Applied again from what is now true: b and c are still to do, a is not touched.
        let now = Boxes::of(&several.iter().map(|i| i.1).collect::<Vec<_>>());
        assert_eq!(plan(&several, now, shown, None).len(), 2);
    }
}
