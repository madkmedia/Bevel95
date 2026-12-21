//! Windows' own settings behind Mouse Properties, separate from the
//! temporary pointer pictures. Only opening the sheet and accepting edits
//! reach this module. There is no startup, exit or settings-file path here.

use bevel_core::mouse::system::Values;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_SETCURSORSHADOW, SPI_SETDOUBLECLICKTIME, SPI_SETMOUSE, SPI_SETMOUSEBUTTONSWAP, SPI_SETMOUSESPEED,
    SPI_SETMOUSETRAILS, SPI_SETSNAPTODEFBUTTON, SYSTEM_PARAMETERS_INFO_ACTION,
};

/// The setters do not all take their numbers in the same argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Argument {
    Ui(u32),
    Pv(u32),
    Acceleration([i32; 3]),
}

trait Mouse {
    fn read(&mut self) -> Values;
    fn write(&mut self, action: SYSTEM_PARAMETERS_INFO_ACTION, value: Argument) -> Result<(), u32>;
    fn report(&mut self, line: &str);
}

/// Opening Mouse Properties. Unreadable controls stay disabled.
pub(crate) fn read() -> Values {
    #[cfg(not(test))]
    return live::Windows.read();
    #[cfg(test)]
    Values::default()
}

/// Only from OK or Apply, outside the window borrow. Windows may send
/// WM_SETTINGCHANGE before returning. Keep the answer as the new baseline.
pub(crate) fn apply(opened: Values, edited: Values) -> (Values, bool) {
    #[cfg(not(test))]
    return apply_with(&mut live::Windows, opened, edited);
    #[cfg(test)]
    apply_with(&mut tests::Fake { actual: opened, ..Default::default() }, opened, edited)
}

fn changed<T: Eq>(was: Option<T>, now: Option<T>) -> Option<T> {
    now.filter(|value| was.as_ref().is_some_and(|old| old != value))
}

fn apply_with(mouse: &mut impl Mouse, opened: Values, edited: Values) -> (Values, bool) {
    use Argument::*;
    let mut attempted = false;
    let mut failed = false;
    let mut set = |setting: &str, action, arg| {
        attempted = true;
        let result = mouse.write(action, arg);
        let numbers = match arg {
            Ui(n) | Pv(n) => n.to_string(),
            Acceleration([a, b, n]) => format!("{a} {b} {n}"),
        };
        let line = format!("mouse {setting} {numbers}");
        match result {
            Ok(()) => mouse.report(&line),
            Err(code) => {
                failed = true;
                mouse.report(&format!("{line} failed ({code})"));
            }
        }
    };

    if let Some(v) = changed(opened.swapped, edited.swapped) {
        set("swap", SPI_SETMOUSEBUTTONSWAP, Ui(v.into()));
    }
    if let Some(v @ 1..=5000) = changed(opened.double_click, edited.double_click) {
        set("double-click", SPI_SETDOUBLECLICKTIME, Ui(v));
    }
    if let Some(v @ 1..=20) = changed(opened.speed, edited.speed) {
        set("speed", SPI_SETMOUSESPEED, Pv(v));
    }
    // Both 0 and 1 mean off. Ticking the box then clearing it changes nothing.
    if let Some(v) = changed(opened.trails, edited.trails)
        && (v > 1 || opened.trails.is_some_and(|n| n > 1))
    {
        set("trails", SPI_SETMOUSETRAILS, Ui(v));
    }
    if let Some(v) = changed(opened.snap, edited.snap) {
        set("snap", SPI_SETSNAPTODEFBUTTON, Ui(v.into()));
    }
    if let Some(v) = changed(opened.acceleration, edited.acceleration) {
        set("acceleration", SPI_SETMOUSE, Acceleration(v));
    }
    if let Some(v) = changed(opened.shadow, edited.shadow) {
        set("shadow", SPI_SETCURSORSHADOW, Pv(v.into()));
    }

    // A refused or adjusted value must be what Windows reports, even
    // after a partial success. Never retry or undo another control here.
    (if attempted { mouse.read() } else { opened }, failed)
}

// The test executable cannot call the real writing side, even indirectly.
#[cfg(not(test))]
mod live {
    use super::*;
    use bevel_winkit::log::{log, log_win32};
    use std::ptr::{null_mut, without_provenance_mut};
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_SWAPBUTTON, SPI_GETCURSORSHADOW, SPI_GETMOUSE, SPI_GETMOUSESPEED, SPI_GETMOUSETRAILS,
        SPI_GETSNAPTODEFBUTTON, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };

    pub(super) struct Windows;

    /// SPI_GETMOUSE writes three INTs. Each other getter here writes one INT or BOOL.
    fn get(action: SYSTEM_PARAMETERS_INFO_ACTION, setting: &str) -> Option<[i32; 3]> {
        let mut values = [0i32; 3];
        // SAFETY: the complete output buffer is writable and live for the call.
        if unsafe { SystemParametersInfoW(action, 0, values.as_mut_ptr().cast(), 0) } == 0 {
            log_win32(setting);
            return None;
        }
        Some(values)
    }

    impl Mouse for Windows {
        fn read(&mut self) -> Values {
            Values {
                // SAFETY: these return the setting directly and take no pointers.
                swapped: Some(unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0),
                double_click: Some(unsafe { GetDoubleClickTime() }),
                speed: get(SPI_GETMOUSESPEED, "mouse speed").map(|v| v[0] as u32),
                trails: get(SPI_GETMOUSETRAILS, "mouse trails").map(|v| v[0] as u32),
                snap: get(SPI_GETSNAPTODEFBUTTON, "mouse snap").map(|v| v[0] != 0),
                acceleration: get(SPI_GETMOUSE, "mouse acceleration"),
                shadow: get(SPI_GETCURSORSHADOW, "mouse shadow").map(|v| v[0] != 0),
            }
        }

        fn write(&mut self, action: SYSTEM_PARAMETERS_INFO_ACTION, mut value: Argument) -> Result<(), u32> {
            let (ui, pv) = match value {
                Argument::Ui(n) => (n, null_mut()),
                Argument::Pv(n) => (0, without_provenance_mut(n as usize)),
                Argument::Acceleration(ref mut triple) => (0, triple.as_mut_ptr().cast()),
            };
            // SAFETY: the action/argument pairs are fixed above. Speed and
            // shadow take a number as pvParam. Only SPI_SETMOUSE takes a
            // pointer, to three INTs kept alive until the call returns.
            if unsafe { SystemParametersInfoW(action, ui, pv, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) } == 0 {
                // SAFETY: reads this thread's error immediately after the failed call.
                return Err(unsafe { GetLastError() });
            }
            Ok(())
        }

        fn report(&mut self, line: &str) {
            log(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Argument::*;

    #[derive(Default)]
    pub(super) struct Fake {
        pub(super) actual: Values,
        pub(super) reads: usize,
        pub(super) writes: Vec<(SYSTEM_PARAMETERS_INFO_ACTION, Argument)>,
        pub(super) refused: Option<SYSTEM_PARAMETERS_INFO_ACTION>,
        pub(super) log: Vec<String>,
    }

    impl Mouse for Fake {
        fn read(&mut self) -> Values {
            self.reads += 1;
            self.actual
        }

        fn write(&mut self, action: SYSTEM_PARAMETERS_INFO_ACTION, value: Argument) -> Result<(), u32> {
            self.writes.push((action, value));
            if self.refused == Some(action) {
                return Err(5);
            }
            match (action, value) {
                (SPI_SETMOUSEBUTTONSWAP, Ui(n)) => self.actual.swapped = Some(n != 0),
                (SPI_SETDOUBLECLICKTIME, Ui(n)) => self.actual.double_click = Some(n),
                (SPI_SETMOUSESPEED, Pv(n)) => self.actual.speed = Some(n),
                (SPI_SETMOUSETRAILS, Ui(n)) => self.actual.trails = Some(n),
                (SPI_SETSNAPTODEFBUTTON, Ui(n)) => self.actual.snap = Some(n != 0),
                (SPI_SETMOUSE, Acceleration(values)) => self.actual.acceleration = Some(values),
                (SPI_SETCURSORSHADOW, Pv(n)) => self.actual.shadow = Some(n != 0),
                _ => panic!("wrong parameter for {action}"),
            }
            Ok(())
        }

        fn report(&mut self, line: &str) {
            self.log.push(line.to_string());
        }
    }

    #[test]
    fn opening_and_accepting_untouched_controls_do_not_write() {
        let mut fake = Fake::default();
        assert_eq!(fake.reads, 0);
        let opened = fake.read();
        assert_eq!(apply_with(&mut fake, opened, opened), (opened, false));
        assert_eq!(fake.reads, 1);
        assert!(fake.writes.is_empty() && fake.log.is_empty());
    }

    #[test]
    fn every_control_sets_only_its_parameter_and_records_its_numbers() {
        let mut fake = Fake::default();
        let opened = fake.read();
        let edited = Values {
            swapped: Some(true),
            double_click: Some(350),
            speed: Some(12),
            trails: Some(4),
            snap: Some(true),
            acceleration: Some([4, 12, 2]),
            shadow: Some(false),
        };
        let (next, failed) = apply_with(&mut fake, opened, edited);
        assert!(!failed);
        assert_eq!(next, edited);
        assert_eq!(apply_with(&mut fake, next, next), (next, false));
        assert_eq!(fake.writes.len(), 7);
        assert_eq!(fake.reads, 2);
        assert_eq!(
            fake.log,
            [
                "mouse swap 1",
                "mouse double-click 350",
                "mouse speed 12",
                "mouse trails 4",
                "mouse snap 1",
                "mouse acceleration 4 12 2",
                "mouse shadow 0",
            ]
        );
    }

    #[test]
    fn refusal_reads_back_the_live_value_without_reverting_other_edits() {
        let mut fake = Fake { refused: Some(SPI_SETMOUSESPEED), ..Default::default() };
        let opened = fake.read();
        // Changed elsewhere after opening. The form must reflect both on return.
        fake.actual.speed = Some(17);
        fake.actual.double_click = Some(425);
        let edited = Values { speed: Some(11), snap: Some(true), ..opened };
        let (next, failed) = apply_with(&mut fake, opened, edited);
        assert!(failed, "OK must leave the sheet open");
        assert_eq!(apply_with(&mut fake, next, next), (next, false));
        assert_eq!(next, Values { speed: Some(17), double_click: Some(425), snap: Some(true), ..opened });
        assert_eq!(fake.writes, [(SPI_SETMOUSESPEED, Pv(11)), (SPI_SETSNAPTODEFBUTTON, Ui(1))]);
        assert_eq!(fake.log, ["mouse speed 11 failed (5)", "mouse snap 1"]);
    }

    #[test]
    fn unreadable_or_unchanged_options_are_never_overwritten() {
        let mut fake = Fake::default();
        fake.actual.shadow = None;
        fake.actual.trails = Some(1);
        let opened = fake.read();
        let edited = Values { shadow: Some(true), trails: Some(0), snap: None, speed: Some(0), ..opened };
        assert_eq!(apply_with(&mut fake, opened, edited), (opened, false));
        assert!(fake.writes.is_empty());
    }
}
