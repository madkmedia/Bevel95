use super::*;
use crate::kit::Controller;

fn window(set: Set, values: Values) -> MouseWindow {
    let name = if matches!(set, Set::Win95 | Set::Win98) { "MS Sans Serif" } else { "Tahoma" };
    let regular = crate::text::stored(name, 11, false).unwrap();
    let bold = crate::text::stored(name, 11, true).unwrap();
    MouseWindow::new(set, values, pointers::default_scheme(set), &Fonts { regular: &regular, bold: &bold })
}

fn click(w: &mut MouseWindow, p: Part) -> Vec<Effect<Part>> {
    let r = w.rect(p).unwrap();
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    let mut c = Controller::default();
    let mut out = c.mouse_down(w, x, y);
    out.extend(c.mouse_up(w, x, y));
    out
}

#[test]
fn apply_is_the_only_commit_short_of_ok() {
    for set in [Set::Win95, Set::Win98, Set::Win2000, Set::WinXp] {
        let initial = Values::default();
        let mut w = window(set, initial);
        assert!(!w.changed());
        assert!(click(&mut w, Part::Apply).is_empty());
        let swap = if set == Set::WinXp { Part::Swap } else { Part::Hand(true) };
        click(&mut w, swap);
        assert_eq!(w.edited.swapped, Some(true));
        assert_eq!(w.opened, initial);
        assert!(click(&mut w, Part::Apply).contains(&Effect::Activate(Part::Apply)));
        let mut readback = w.edited;
        readback.swapped = Some(false);
        w.applied(readback, w.scheme);
        assert_eq!(w.opened, w.edited);
        assert!(!w.changed());
        click(&mut w, swap);
        assert!(click(&mut w, Part::Cancel).contains(&Effect::Activate(Part::Cancel)));
        assert_eq!(w.opened, initial);
    }
}

#[test]
fn test_area_uses_the_pending_interval_even_for_two_separate_presses() {
    let mut w = window(Set::Win95, Values::default());
    w.set_focus(Part::DoubleClick);
    let mut c = Controller::default();
    c.key(&mut w, Key::Home, Mods::default());
    let now = Instant::now();
    w.test_at(now, 300, 315);
    w.test_at(now + Duration::from_millis(700), 300, 315);
    assert!(w.box_open);
    c.key(&mut w, Key::End, Mods::default());
    w.test_at(now, 300, 315);
    w.test_at(now + Duration::from_millis(200), 300, 315);
    assert!(w.box_open);
    w.test_at(now + Duration::from_millis(240), 300, 315);
    assert!(!w.box_open);
    assert_eq!(w.opened.double_click, Some(500));
}

#[test]
fn scheme_list_owns_the_keys_and_uses_the_whole_width_without_a_bar() {
    let mut w = window(Set::Win98, Values::default());
    let mut c = Controller::default();
    c.key(&mut w, Key::Tab, Mods { ctrl: true, shift: false });
    assert_eq!(w.focus(), Part::Scheme);
    assert!(c.alt_key(&mut w, Key::Down).0);
    c.key(&mut w, Key::End, Mods::default());
    assert!(c.access(&mut w, 'a').is_empty());
    assert!(!w.list_is_open());
    assert!(!w.changed());
    click(&mut w, Part::Scheme);
    let r = w.drop_rect().unwrap();
    c.mouse_down(&mut w, r.right() - 2, r.bottom() - 3);
    assert_eq!(w.scheme, w.schemes().len() - 1);
    assert!(w.changed());
    assert!(!w.list_is_open());
    c.key(&mut w, Key::F4, Mods::default());
    c.key(&mut w, Key::Home, Mods::default());
    assert!(c.key(&mut w, Key::Enter, Mods::default()).is_empty());
    assert!(!w.changed());
    w.pointers_enabled = false;
    assert!(!w.enabled(Part::Scheme));
    click(&mut w, Part::Scheme);
    assert!(!w.list_is_open());
}

#[test]
fn page_keys_do_not_round_the_systems_actual_numbers() {
    let v = Values {
        speed: Some(11),
        trails: Some(1),
        double_click: Some(510),
        acceleration: Some([7, 11, 1]),
        ..Values::default()
    };
    for set in [Set::Win98, Set::Win2000, Set::WinXp] {
        let mut w = window(set, v);
        let mut c = Controller::default();
        for (page, part) in [(Page::Buttons, Part::DoubleClick), (Page::Motion, Part::Speed)] {
            w.select(page);
            w.set_focus(part);
            c.key(&mut w, Key::Right, Mods::default());
            assert!(w.changed());
            c.key(&mut w, Key::Left, Mods::default());
            assert!(!w.changed());
        }
        if set != Set::Win2000 {
            assert!(!w.enabled(Part::Length));
            click(&mut w, Part::Trails);
            assert!(w.enabled(Part::Length));
            click(&mut w, Part::Trails);
        }
        if set == Set::Win2000 {
            click(&mut w, Part::Acceleration(3));
            assert_eq!(w.edited.acceleration, Some([4, 6, 2]));
            click(&mut w, Part::Acceleration(1));
        } else if set == Set::WinXp {
            click(&mut w, Part::Precision);
            assert_eq!(w.edited.acceleration, Some([7, 11, 0]));
            click(&mut w, Part::Precision);
        }
        assert_eq!(w.edited, v);
    }
}

#[test]
fn preview_scrolls_and_the_test_is_local_when_reading_a_setting_failed() {
    let mut w = window(Set::Win2000, Values { double_click: None, speed: None, snap: None, ..Values::default() });
    assert!(!w.enabled(Part::Test));
    w.select(Page::Pointers);
    w.set_focus(Part::Roles);
    let mut c = Controller::default();
    c.key(&mut w, Key::End, Mods::default());
    assert_eq!(w.role, 14);
    assert_eq!(w.top, 10);
    w.select(Page::Motion);
    click(&mut w, Part::Speed);
    click(&mut w, Part::Snap);
    assert!(!w.changed());
}

#[test]
fn dragging_the_speed_thumb_leaves_other_windows_settings_alone() {
    let mut w = window(Set::Win98, Values::default());
    w.select(Page::Motion);
    let mut c = Controller::default();
    let r = w.rect(Part::Speed).unwrap();
    let x = w.point(Part::Speed, r);
    assert_eq!(c.mouse_down(&mut w, x, r.y + 7), [Effect::Capture]);
    c.mouse_move(&mut w, r.right() + 10, r.y + 7);
    c.mouse_up(&mut w, r.right() + 10, r.y + 7);
    assert_eq!(w.edited, Values { speed: Some(20), ..w.opened });
}
