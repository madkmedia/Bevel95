//! What Program Manager remembers between runs: progman.txt (3.1 kept it in PROGMAN.INI): its
//! window, the three options, each group's window, whether it is an icon, its chosen item and its
//! columns, which group is in front, and whether the groups are maximized. Written when Program
//! Manager closes and Save Settings on Exit is ticked, as 3.1 did (and by Alt+Shift+F4, Bevel95's
//! "save now", as 3.1 saved without leaving with Shift held over Exit Windows).

use crate::fb::Rect;

use super::{CASCADE_STEP, Desk, FIRST_MAIN, Group, Item, MAIN, Options};

/// One group as remembered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedGroup {
    pub name: String,
    pub rect: Rect,
    pub minimized: bool,
    pub selected: usize,
    pub cols: usize,
}

/// progman.txt read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// The main window (1x pixels) and whether it was maximized.
    pub window: Option<(Rect, bool)>,
    pub options: Option<Options>,
    pub maximized: bool,
    /// In the Window menu's order.
    pub groups: Vec<SavedGroup>,
    /// The groups from front to back.
    pub front: Vec<String>,
    /// The group icons in their order.
    pub icons: Vec<String>,
}

fn flag(on: bool) -> u8 {
    u8::from(on)
}

/// progman.txt for `desk` with the main window at `window` (`zoomed`: maximized).
pub fn to_text(desk: &Desk, window: Rect, zoomed: bool) -> String {
    to_text_keeping(desk, window, zoomed, None)
}

/// `to_text`, also with `kept`: a group not shown just now (the Notification Area group while no bar
/// of the copy answers: `notify`) written as remembered, so it comes back where it was.
pub fn to_text_keeping(desk: &Desk, window: Rect, zoomed: bool, kept: Option<&SavedGroup>) -> String {
    let kept = kept.filter(|k| desk.by_name(&k.name).is_none());
    let mut t = String::from(
        "# Program Manager (Bevel95's Windows 3.1 look): its window, options and groups, saved on exit\n\
         # while Options > Save Settings on Exit is ticked. One group a line: name, then x y w h,\n\
         # icon (1) or open (0), the chosen item and the columns, separated by tabs.\n",
    );
    t.push_str(&format!("window = {} {} {} {} {}\n", window.x, window.y, window.w, window.h, flag(zoomed)));
    let o = desk.options;
    t.push_str(&format!("options = {} {} {}\n", flag(o.auto_arrange), flag(o.minimize_on_use), flag(o.save_on_exit)));
    t.push_str(&format!("maximized = {}\n", flag(desk.maximized)));
    for &g in &desk.groups {
        let group = &desk.all[g];
        let r = group.rect;
        t.push_str(&format!("group = {}\t{} {} {} {}\t{}\t{}\t{}\n", group.name, r.x, r.y, r.w, r.h, flag(group.minimized), group.selected, group.cols));
    }
    if let Some(k) = kept {
        let r = k.rect;
        t.push_str(&format!("group = {}\t{} {} {} {}\t{}\t{}\t{}\n", k.name, r.x, r.y, r.w, r.h, flag(k.minimized), k.selected, k.cols));
    }
    let names = |list: &[usize]| list.iter().map(|&g| desk.all[g].name.clone()).collect::<Vec<_>>();
    let with_kept = |mut v: Vec<String>, put: bool| {
        if let Some(k) = kept.filter(|_| put) {
            v.push(k.name.clone());
        }
        v.join("\t")
    };
    t.push_str(&format!("front = {}\n", with_kept(names(&desk.z), true)));
    t.push_str(&format!("icons = {}\n", with_kept(names(&desk.icons), kept.is_some_and(|k| k.minimized))));
    t
}

fn numbers(text: &str) -> Vec<i32> {
    text.split_whitespace().filter_map(|n| n.parse().ok()).collect()
}

/// Reads progman.txt; what cannot be read is left out.
pub fn parse(text: &str) -> Saved {
    let mut s = Saved::default();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(" = ") else { continue };
        match key.trim() {
            "window" => {
                if let [x, y, w, h, z] = numbers(value)[..]
                    && w > 0
                    && h > 0
                {
                    s.window = Some((Rect::new(x, y, w, h), z != 0));
                }
            }
            "options" => {
                if let [a, m, v] = numbers(value)[..] {
                    s.options = Some(Options { auto_arrange: a != 0, minimize_on_use: m != 0, save_on_exit: v != 0 });
                }
            }
            "maximized" => s.maximized = value.trim() == "1",
            "group" => {
                let parts: Vec<&str> = value.split('\t').collect();
                if let [name, rect, icon, selected, cols] = parts[..]
                    && let [x, y, w, h] = numbers(rect)[..]
                    && !name.trim().is_empty()
                {
                    s.groups.push(SavedGroup {
                        name: name.to_string(),
                        rect: Rect::new(x, y, w.max(60), h.max(40)),
                        minimized: icon.trim() == "1",
                        selected: selected.trim().parse().unwrap_or(0),
                        cols: cols.trim().parse::<usize>().unwrap_or(1).clamp(1, 64),
                    });
                }
            }
            "front" => s.front = value.split('\t').filter(|n| !n.is_empty()).map(str::to_string).collect(),
            "icons" => s.icons = value.split('\t').filter(|n| !n.is_empty()).map(str::to_string).collect(),
            _ => {}
        }
    }
    s
}

/// The groups read now (`groups`, in their order) placed as `saved` remembers them: a group
/// remembered by its name keeps its window, icon and chosen item; a new one comes as an icon (3.1's
/// Setup added groups so); nothing remembered at all: the first start (`first_desk`).
pub fn apply(saved: &Saved, groups: Vec<(String, Vec<Item>)>) -> Desk {
    if saved.groups.is_empty() {
        let mut d = super::first_desk(groups);
        if let Some(o) = saved.options {
            d.options = o;
        }
        return d;
    }
    let mut all = Vec::new();
    let mut new = 0;
    for (name, items) in groups {
        let known = saved.groups.iter().find(|g| g.name.eq_ignore_ascii_case(&name));
        let group = match known {
            Some(k) => {
                let mut g = Group::new(&name, items, k.rect, k.minimized);
                g.cols = k.cols;
                g.selected = k.selected.min(g.items.len().saturating_sub(1));
                g
            }
            None => {
                new += 1;
                let at = (new % 6) * CASCADE_STEP;
                let main = name.eq_ignore_ascii_case(MAIN);
                Group::new(&name, items, Rect::new(FIRST_MAIN.x + at, FIRST_MAIN.y + at, FIRST_MAIN.w, FIRST_MAIN.h), !main)
            }
        };
        all.push(group);
    }
    let mut d = Desk::new(all);
    // The Window menu's order as remembered, the new groups after.
    let place = |name: &str| saved.groups.iter().position(|g| g.name.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX);
    let mut order: Vec<usize> = (0..d.all.len()).collect();
    order.sort_by_key(|&g| place(&d.all[g].name));
    d.groups = order;
    let rank = |list: &[String], name: &str| list.iter().position(|n| n.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX);
    let mut z: Vec<usize> = (0..d.all.len()).collect();
    z.sort_by_key(|&g| rank(&saved.front, &d.all[g].name));
    d.z = z;
    let mut icons: Vec<usize> = (0..d.all.len()).filter(|&g| d.all[g].minimized).collect();
    icons.sort_by_key(|&g| rank(&saved.icons, &d.all[g].name));
    d.icons = icons;
    d.maximized = saved.maximized && !d.open().is_empty();
    if let Some(o) = saved.options {
        d.options = o;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progman::first_desk;

    fn groups() -> Vec<(String, Vec<Item>)> {
        vec![
            ("Main".into(), vec![Item::new("File Manager", "a", None), Item::new("Control Panel", "b", None)]),
            ("Accessories".into(), vec![Item::new("Notepad", "c", None)]),
            ("Games".into(), Vec::new()),
        ]
    }

    #[test]
    fn what_is_saved_comes_back() {
        let mut d = first_desk(groups());
        let games = d.by_name("Games").unwrap();
        d.restore(games);
        d.all[games].rect = Rect::new(30, 40, 200, 150);
        d.options.auto_arrange = true;
        d.all[0].selected = 1;
        let text = to_text(&d, Rect::new(10, 20, 500, 300), true);
        let s = parse(&text);
        assert_eq!(s.window, Some((Rect::new(10, 20, 500, 300), true)));
        let back = apply(&s, groups());
        assert_eq!(back.all[games].rect, Rect::new(30, 40, 200, 150));
        assert!(!back.all[games].minimized);
        assert_eq!(back.active(), Some(games));
        assert!(back.options.auto_arrange);
        assert_eq!(back.all[0].selected, 1);
        assert_eq!(back.groups, d.groups);
        assert_eq!(back.icons, d.icons);
    }

    #[test]
    fn a_new_group_comes_as_an_icon_and_a_gone_one_is_forgotten() {
        let d = first_desk(groups());
        let s = parse(&to_text(&d, Rect::new(0, 0, 400, 300), false));
        let mut now = groups();
        now.remove(1);
        now.push(("Tools".into(), Vec::new()));
        let back = apply(&s, now);
        let tools = back.by_name("Tools").unwrap();
        assert!(back.all[tools].minimized);
        assert!(back.by_name("Accessories").is_none());
        assert_eq!(*back.groups.last().unwrap(), tools);
    }

    #[test]
    fn nonsense_is_left_out() {
        let s = parse("window = 1 2\ngroup = x\tbad\noptions = 1 0\nmaximized = 7\n");
        assert_eq!(s, Saved::default());
    }
}
