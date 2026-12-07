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

/// FILE_ATTRIBUTE_DIRECTORY: the item is a folder.
pub const FOLDER: u32 = 0x10;

/// The attributes SetFileAttributesW carries: what it writes is the whole of these, so every one
/// of them the item has now is written back as it is, and only the boxes changed differ.
///
/// - Microsoft's documentation of SetFileAttributesW ("dwFileAttributes", the list of supported
///   values): READONLY 0x1, HIDDEN 0x2, SYSTEM 0x4, ARCHIVE 0x20, NORMAL 0x80 (alone only),
///   TEMPORARY 0x100, OFFLINE 0x1000, NOT_CONTENT_INDEXED 0x2000.
/// - Set the same way by `attrib` (its documentation: +x Scrub, +p Pinned, +u Unpinned, +b SMR
///   Blob), so the call carries them too: NO_SCRUB_DATA 0x20000, PINNED 0x80000 ("Always keep on
///   this device"), UNPINNED 0x100000 ("Free up space"), STRICTLY_SEQUENTIAL 0x20000000. Leaving
///   them out of the word cleared them (the review of 2026-12-07, finding 1). They are only ever
///   written back when the item has them now, so the call never meets one its volume refuses.
/// - Never passed (the documentation's Remarks: set by other means, or reserved, or kernel only):
///   DIRECTORY 0x10, DEVICE 0x40, SPARSE_FILE 0x200, REPARSE_POINT 0x400, COMPRESSED 0x800,
///   ENCRYPTED 0x4000, INTEGRITY_STREAM 0x8000 (FSCTL_SET_INTEGRITY_INFORMATION), VIRTUAL 0x10000,
///   EA / RECALL_ON_OPEN 0x40000, RECALL_ON_DATA_ACCESS 0x400000 ("Only kernel-mode callers can
///   set this bit", File Attribute Constants). The file system keeps those as they are.
pub const SETTABLE: u32 = 0x1 | 0x2 | 0x4 | 0x20 | 0x100 | 0x1000 | 0x2000 | 0x2_0000 | 0x8_0000 | 0x10_0000 | 0x2000_0000;
/// FILE_ATTRIBUTE_NORMAL: written when nothing settable is left.
pub const NORMAL: u32 = 0x80;
/// The boxes' bits (Read-only, Hidden, System, Archive).
pub const BOXES: u32 = 0x1 | 0x2 | 0x4 | 0x20;

/// The word SetFileAttributesW is given for an item whose attribute word is `now`, when the window
/// asked to go from `from` to `to`: only the boxes that differ between those change, every other
/// settable attribute stays as it is now. None: the item already is as asked (nothing written).
pub fn attribute_word(now: u32, from: u32, to: u32) -> Option<u32> {
    let mask = (from ^ to) & BOXES;
    let wanted = (now & !mask) | (to & mask);
    if wanted == now {
        return None;
    }
    let set = wanted & SETTABLE;
    Some(if set == 0 { NORMAL } else { set })
}

/// A box changed for a folder whose Read-only bit it would change: Bevel95 never writes a
/// folder's Read-only bit (Windows uses it to mark folders that have their own icon or name,
/// desktop.ini; the review of 2026-12-07, finding 5). True when OK or Apply leaves such a change
/// out (the window then says so once).
pub fn folder_read_only_kept(items: &[(String, u32)], applied: Boxes, shown: Boxes) -> bool {
    let wanted = shown.get(Bit::ReadOnly);
    if wanted == applied.get(Bit::ReadOnly) || wanted == Tri::Mixed {
        return false;
    }
    let on = wanted == Tri::On;
    items.iter().any(|(_, a)| a & FOLDER != 0 && (a & Bit::ReadOnly.mask() != 0) != on)
}

/// What OK or Apply does: for every box the person changed from what was applied last (and that
/// is not left mixed), each item whose bit differs gets it set or cleared, its other bits as they
/// are; then a changed name (2000) renames the one item. Nothing changed: nothing at all. A
/// folder's Read-only bit is never changed (`folder_read_only_kept`).
pub fn plan(items: &[(String, u32)], applied: Boxes, shown: Boxes, rename: Option<(String, String)>) -> Vec<Step> {
    let mut steps = Vec::new();
    for (id, attrs) in items {
        let mut to = *attrs;
        for bit in Bit::ALL {
            let wanted = shown.get(bit);
            if wanted == applied.get(bit) || (bit == Bit::ReadOnly && attrs & FOLDER != 0) {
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

/// Windows' error number for an item that is gone (or another item is in its place).
pub const GONE: u32 = 2;

/// How carrying out a plan went: the attribute steps done, and those that failed (each with
/// Windows' error number; `GONE`: not there any more).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub done: Vec<Step>,
    pub failed: Vec<(Step, u32)>,
}

/// Carries out the attribute steps of `steps` in order with `run`. One item that is gone or that
/// Windows refuses does not stop the others: each item is changed on its own, after its own
/// check, so going on is safe; the message names every one that failed (`tell`). A rename step
/// is not run here (the platform renames after the attributes, only when every one went well).
pub fn carry_out(steps: Vec<Step>, mut run: impl FnMut(&Step) -> Result<(), u32>) -> Outcome {
    let mut outcome = Outcome::default();
    for step in steps {
        if !matches!(step, Step::Attributes { .. }) {
            continue;
        }
        match run(&step) {
            Ok(()) => outcome.done.push(step),
            Err(e) => outcome.failed.push((step, e)),
        }
    }
    outcome
}

/// What became of a rename asked for with the attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameEnd {
    /// No rename was asked.
    NotAsked,
    /// Renamed, or Windows refused it with its own message (nothing more to say).
    Told,
    /// Not tried: an attribute change failed first.
    NotTried,
    /// The item (its path) was gone, or another one in its place, when the rename was to start.
    Gone(String),
}

/// The message after OK or Apply, telling exactly what happened (None: everything asked was done
/// and there is nothing to say). `name_of` gives an item's name as the message shows it, `why`
/// Windows' words for an error number. `kept`: a folder's Read-only change was left out
/// (`folder_read_only_kept`). "Nothing was changed" is said only when nothing was.
pub fn tell(outcome: &Outcome, name: NameEnd, kept: bool, name_of: impl Fn(&str) -> String, why: impl Fn(u32) -> String) -> Option<String> {
    use super::words;
    let id_of = |s: &Step| match s {
        Step::Attributes { id, .. } | Step::Rename { id, .. } => id.clone(),
    };
    let tried = outcome.done.len() + outcome.failed.len();
    let mut parts: Vec<String> = Vec::new();
    match (outcome.failed.as_slice(), &name) {
        // A rename asked alone, and the item gone: nothing at all was changed.
        ([], NameEnd::Gone(id)) if tried == 0 => parts.push(words::gone_message(&name_of(id))),
        // The attributes were written, then the item was gone: they were changed, the name not.
        ([], NameEnd::Gone(id)) => parts.push(words::renamed_gone_message(&name_of(id))),
        ([], _) => {}
        ([(step, e)], _) if tried == 1 => {
            let who = name_of(&id_of(step));
            let mut text = if *e == GONE { words::gone_message(&who) } else { words::failed_message(&who, &why(*e)) };
            // (A gone item's message already says nothing was changed.)
            if name == NameEnd::NotTried && *e != GONE {
                text.push_str(words::NAME_NOT_CHANGED);
            }
            parts.push(text);
        }
        (failed, _) => {
            let list: Vec<(String, Option<String>)> = failed.iter().map(|(s, e)| (name_of(&id_of(s)), (*e != GONE).then(|| why(*e)))).collect();
            parts.push(words::several_failed_message(outcome.done.len(), tried, &list));
        }
    }
    if kept {
        parts.push(words::FOLDER_READ_ONLY.to_string());
    }
    (!parts.is_empty()).then(|| parts.join("\n\n"))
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
    use crate::file_props::words;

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

    fn name(id: &str) -> String {
        id.to_string()
    }

    fn why(e: u32) -> String {
        format!("Windows' words {e}.")
    }

    /// A failure in the middle does not stop the others; the message says how many were changed
    /// and names each one that was not, with its reason.
    #[test]
    fn a_failure_in_the_middle_does_not_stop_the_others() {
        let mut several = items(&[("a", 0), ("b", 0), ("c", 0), ("d", 0)]);
        let start = Boxes::of(&[0, 0, 0, 0]);
        let mut shown = start;
        shown.set(Bit::Hidden, Tri::On);
        let steps = plan(&several, start, shown, None);
        assert_eq!(steps.len(), 4);
        let mut tried = Vec::new();
        let outcome = carry_out(steps, |s| {
            let Step::Attributes { id, .. } = s else { return Ok(()) };
            tried.push(id.clone());
            match id.as_str() {
                "b" => Err(GONE),
                "c" => Err(5),
                _ => Ok(()),
            }
        });
        assert_eq!(tried, ["a", "b", "c", "d"], "every item is tried");
        assert_eq!(outcome.done.len(), 2);
        assert_eq!(outcome.failed.iter().map(|(_, e)| *e).collect::<Vec<_>>(), [GONE, 5]);
        after(&mut several, &outcome);
        assert_eq!(several, items(&[("a", H), ("b", 0), ("c", 0), ("d", H)]));
        let told = tell(&outcome, NameEnd::NotAsked, false, name, why).unwrap();
        assert_eq!(
            told,
            "The attributes of 2 of 4 items were changed.\n\nThese items could not be changed:\n'b' cannot be found. It may have been moved, renamed or deleted elsewhere.\n'c': Windows' words 5."
        );
        assert!(!told.contains("Nothing was changed"));
        // Applied again from what is now true: b and c are still to do, a and d are not touched.
        let now = Boxes::of(&several.iter().map(|i| i.1).collect::<Vec<_>>());
        assert_eq!(plan(&several, now, shown, None).len(), 2);
    }

    /// "Nothing was changed" only when nothing was; every way OK and Apply can end.
    #[test]
    fn the_message_tells_what_happened() {
        let step = |id: &str| Step::Attributes { id: id.into(), from: 0, to: RO };
        let all_done = Outcome { done: vec![step("a"), step("b")], failed: Vec::new() };
        assert_eq!(tell(&all_done, NameEnd::NotAsked, false, name, why), None, "all done: nothing to say");
        assert_eq!(tell(&all_done, NameEnd::Told, false, name, why), None);
        // One item gone: nothing was changed (true).
        let one_gone = Outcome { done: Vec::new(), failed: vec![(step("a"), GONE)] };
        assert_eq!(tell(&one_gone, NameEnd::NotAsked, false, name, why).unwrap(), words::gone_message("a"));
        assert_eq!(tell(&one_gone, NameEnd::NotTried, false, name, why).unwrap(), words::gone_message("a"), "said once");
        assert!(words::gone_message("a").ends_with("Nothing was changed."));
        // One item refused, a rename asked too: the name was not changed either.
        let refused = Outcome { done: Vec::new(), failed: vec![(step("a"), 5)] };
        assert_eq!(tell(&refused, NameEnd::NotTried, false, name, why).unwrap(), "Cannot change the attributes of 'a': Windows' words 5.\n\nIts name was not changed.");
        // The attribute written, then the item gone before its rename: said so, never "Nothing".
        let one_done = Outcome { done: vec![step("a")], failed: Vec::new() };
        let told = tell(&one_done, NameEnd::Gone("a".into()), false, name, why).unwrap();
        assert!(told.starts_with("The attributes of 'a' were changed, but its name was not"), "{told}");
        assert!(!told.contains("Nothing was changed"));
        // A rename alone, the item gone: nothing was changed.
        assert_eq!(tell(&Outcome::default(), NameEnd::Gone("a".into()), false, name, why).unwrap(), words::gone_message("a"));
        // Every item failed: nothing was changed.
        let none = Outcome { done: Vec::new(), failed: vec![(step("a"), GONE), (step("b"), 5)] };
        assert!(tell(&none, NameEnd::NotAsked, false, name, why).unwrap().starts_with("Nothing was changed.\n\nThese items could not be changed:"));
        // One of two changed.
        let half = Outcome { done: vec![step("a")], failed: vec![(step("b"), 5)] };
        assert!(tell(&half, NameEnd::NotAsked, false, name, why).unwrap().starts_with("The attributes of 1 of 2 items were changed.\n\nThis item could not be changed:\n'b': Windows' words 5."));
        // A folder's Read-only left alone: said once, alone or after the rest.
        assert_eq!(tell(&Outcome::default(), NameEnd::NotAsked, true, name, why).unwrap(), words::FOLDER_READ_ONLY);
        assert_eq!(tell(&half, NameEnd::NotAsked, true, name, why).unwrap().matches(words::FOLDER_READ_ONLY).count(), 1);
        // A long list is cut after ten names.
        let many = Outcome { done: Vec::new(), failed: (0..13).map(|i| (step(&format!("f{i}")), 5)).collect() };
        assert!(tell(&many, NameEnd::NotAsked, false, name, why).unwrap().ends_with("'f9': Windows' words 5.\nand 3 more."));
    }

    /// The word written: only the box changed differs; every other attribute SetFileAttributesW
    /// carries is written back as it is now (the review of 2026-12-07, finding 1).
    #[test]
    fn the_word_written_keeps_every_other_attribute() {
        const PINNED: u32 = 0x8_0000;
        const UNPINNED: u32 = 0x10_0000;
        const OFFLINE: u32 = 0x1000;
        const RECALL_DATA: u32 = 0x40_0000;
        const RECALL_OPEN: u32 = 0x4_0000;
        const REPARSE: u32 = 0x400;
        const SPARSE: u32 = 0x200;
        const COMPRESSED: u32 = 0x800;
        const NOT_INDEXED: u32 = 0x2000;
        // A pinned file ("Always keep on this device"): Hidden ticked keeps the pin.
        assert_eq!(attribute_word(A | PINNED, A, A | H), Some(A | H | PINNED));
        assert_eq!(attribute_word(A | H | PINNED, A | H, A), Some(A | PINNED));
        // An unpinned file ("Free up space"), Read-only on and off.
        assert_eq!(attribute_word(A | UNPINNED | REPARSE | SPARSE, A, A | RO), Some(A | RO | UNPINNED));
        assert_eq!(attribute_word(RO | UNPINNED, RO, 0), Some(UNPINNED));
        // An online-only file: offline and recall bits; recall is never passed (kernel only),
        // offline is written back as it is.
        let cloud = A | OFFLINE | RECALL_DATA | RECALL_OPEN | REPARSE | SPARSE | UNPINNED;
        assert_eq!(attribute_word(cloud, A, A | RO), Some(A | RO | OFFLINE | UNPINNED));
        // A compressed file with Archive: compression is not passed (the file system keeps it).
        assert_eq!(attribute_word(A | COMPRESSED | NOT_INDEXED, A, 0), Some(NOT_INDEXED));
        assert_eq!(attribute_word(A | COMPRESSED, A, A | RO), Some(A | RO));
        // Nothing at all left: FILE_ATTRIBUTE_NORMAL.
        assert_eq!(attribute_word(A, A, 0), Some(NORMAL));
        assert_eq!(attribute_word(NORMAL, 0, RO), Some(RO), "NORMAL read is not a box");
        assert_eq!(attribute_word(0, 0, H), Some(H));
        // A folder: the directory bit is never passed; Hidden off leaves nothing: NORMAL.
        assert_eq!(attribute_word(FOLDER | H, FOLDER | H, FOLDER), Some(NORMAL));
        assert_eq!(attribute_word(FOLDER | RO | PINNED, FOLDER | RO, FOLDER | RO | H), Some(RO | H | PINNED));
        // Already as asked (changed elsewhere meanwhile): nothing written.
        assert_eq!(attribute_word(A | RO, A, A | RO), None);
        // Only the boxes changed between from and to count, whatever else differs.
        assert_eq!(attribute_word(A | H, A, A | RO), Some(A | H | RO));
    }

    /// A folder's Read-only bit is never written; the window says so once (finding 5).
    #[test]
    fn a_folders_read_only_is_left_alone() {
        let folder = items(&[("Docs", FOLDER | RO)]);
        let start = Boxes::of(&[FOLDER | RO]);
        let mut shown = start;
        shown.set(Bit::ReadOnly, Tri::Off);
        assert_eq!(plan(&folder, start, shown, None), Vec::new(), "nothing is written");
        assert!(folder_read_only_kept(&folder, start, shown));
        // Hidden still works, Read-only stays as it is.
        shown.set(Bit::Hidden, Tri::On);
        assert_eq!(plan(&folder, start, shown, None), vec![Step::Attributes { id: "Docs".into(), from: FOLDER | RO, to: FOLDER | RO | H }]);
        // A folder and a file together: the file gets Read-only, the folder does not.
        let mixed = items(&[("Docs", FOLDER), ("a.txt", A)]);
        let start = Boxes::of(&[FOLDER, A]);
        let mut shown = start;
        shown.set(Bit::ReadOnly, Tri::On);
        assert_eq!(plan(&mixed, start, shown, None), vec![Step::Attributes { id: "a.txt".into(), from: A, to: A | RO }]);
        assert!(folder_read_only_kept(&mixed, start, shown));
        // Nothing asked of Read-only, or the folder already as asked: nothing to say.
        assert!(!folder_read_only_kept(&mixed, start, start));
        let already = items(&[("Docs", FOLDER | RO)]);
        let start = Boxes::of(&[FOLDER]);
        let mut shown = start;
        shown.set(Bit::ReadOnly, Tri::On);
        assert!(!folder_read_only_kept(&already, start, shown));
    }
}
