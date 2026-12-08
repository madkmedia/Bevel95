//! The look's mouse pointers for the whole screen while the bar runs (decisions.md, "The look's
//! mouse pointers"; the rules and pictures are `bevel_core::system_pointers`).
//!
//! Put on with `SetSystemCursor` for each of the fourteen roles (it takes the pointer it is given
//! and destroys it later: each apply makes new ones), all or none: every pointer is made first, and
//! if one cannot be made none is put on. Given back with `SystemParametersInfoW(SPI_SETCURSORS)`,
//! which makes Windows load the person's own pointers again from their settings. Nothing is ever
//! written: no registry value, no scheme, no file; a pointer setting of the person's is only read.
//!
//! `sync` (the bar's tick) keeps what shows equal to what should: the look's pointers while the bar
//! is the person's taskbar and the rule says so (`system_pointers::decide`), Windows' own otherwise.
//! When Windows loads its own pointers again by itself (the person's Mouse settings, a theme, a
//! display change, a session coming back), the next look at the arrow (once a second while applied)
//! or the notification (`windows_reloaded`) finds it; the person's settings are read again and the
//! look's pointers come back at most once a second, unless the person has chosen something of their
//! own meanwhile. Never a fight: after `MAX_REAPPLIES` within `REAPPLY_WINDOW` Bevel95 stops putting
//! them back until the look, the size or the setting changes.

use std::collections::VecDeque;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevel_core::system_pointers::{self as sp, Decision, Facts, Role, Set};
use bevel_winkit::log::{log, log_win32};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, GetLastError};
use windows_sys::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetBitmapBits, GetObjectW, HBITMAP};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_EXPAND_SZ, REG_SZ, RRF_RT_REG_DWORD, RegCloseKey, RegEnumValueW,
    RegGetValueW, RegOpenKeyExW,
};
use windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyCursor, GetIconInfo, HCURSOR, ICONINFO, IDC_ARROW, LR_DEFAULTCOLOR, LoadCursorW,
    SPI_SETCURSORS, SetSystemCursor, SystemParametersInfoW,
};

/// The look's pointers are on now (any thread may give them back: the panic hook).
static APPLIED: AtomicBool = AtomicBool::new(false);
/// settings.txt's `pointers` (None: the default).
static SETTING: Mutex<Option<bool>> = Mutex::new(None);

/// At most this many re-applies after Windows reloaded its own pointers within `REAPPLY_WINDOW`.
const MAX_REAPPLIES: usize = 5;
const REAPPLY_WINDOW: Duration = Duration::from_secs(60);
/// How often the arrow is looked at while the look's pointers are on, and the least time between two
/// re-applies.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How often the person's pointer settings are read while they keep Windows' own pointers.
const READ_EVERY: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    /// What was put on: whose pointers at which factor, and the arrow's fingerprint just after.
    applied: Option<((Set, i32), u64)>,
    /// The person's pointer settings as last read (read at the start, on every notification and
    /// before every re-apply).
    facts: Option<Facts>,
    facts_read: Option<Instant>,
    /// The decision last logged.
    logged: Option<(Decision, Option<(Set, i32)>)>,
    last_look: Option<Instant>,
    last_apply: Option<Instant>,
    /// Windows said it reloaded its pointers (or may have): read the facts again and look.
    reload: bool,
    reapplies: VecDeque<Instant>,
    /// Too many reloads in a row: left to Windows until the wanted look changes.
    resting: Option<(Set, i32)>,
    /// A failure is logged once per look.
    failed: Option<(Set, i32)>,
}

thread_local! {
    static STATE: std::cell::RefCell<State> = std::cell::RefCell::new(State::default());
}

/// settings.txt's `pointers`, at the start and whenever Bevel95 Settings or the welcome set it.
pub fn set_setting(setting: Option<bool>) {
    if let Ok(mut s) = SETTING.lock() {
        *s = setting;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.resting = None;
        s.reload = true;
    });
}

pub fn setting() -> Option<bool> {
    SETTING.lock().map(|s| *s).unwrap_or(None)
}

/// What Windows' pointer settings are now (read only).
pub fn facts() -> Facts {
    let size = read_dword("Software\\Microsoft\\Accessibility", "CursorSize");
    let kind = read_dword("Software\\Microsoft\\Accessibility", "CursorType");
    let base = read_dword("Control Panel\\Cursors", "CursorBaseSize");
    Facts {
        accessibility: sp::accessibility(size, kind, base),
        own_scheme: sp::own_scheme(&cursor_values(), &windows_dir()),
    }
}

/// What decides for the bar now, with the facts read last (read at once if never read).
pub fn decision() -> Decision {
    let facts = STATE.with(|s| s.borrow().facts).unwrap_or_else(facts);
    sp::decide(setting(), facts)
}

/// Windows told the bar something after which it may have loaded its own pointers again
/// (WM_SETTINGCHANGE for the pointers, a display or DPI change, a session coming back, a theme).
pub fn windows_reloaded(why: &str) {
    let applied = APPLIED.load(Ordering::SeqCst);
    STATE.with(|s| s.borrow_mut().reload = true);
    if applied {
        log(&format!("pointers: Windows may have loaded its own pointers again ({why}): looking"));
    }
}

/// Keeps what shows equal to what should: `look` is whose pointers at which factor while the bar is
/// the person's taskbar, `None` while it is not (switched to Windows' taskbar, the session ending, a
/// panic). Cheap when nothing changed; called by the bar's tick and after every change of look,
/// style, size or the setting.
pub fn sync(look: Option<(Set, i32)>) {
    let now = Instant::now();
    let Some(look) = look else {
        give_back("the bar is not the taskbar now");
        return;
    };
    let reload = STATE.with(|s| std::mem::take(&mut s.borrow_mut().reload));
    // While the person's settings keep Windows' own pointers (accessibility pointers, a scheme of
    // their own), they are read again every `READ_EVERY`: no message says when they change back.
    let stale = STATE.with(|s| {
        let s = s.borrow();
        let keeping =
            s.facts.is_some_and(|f| matches!(sp::decide(setting(), f), Decision::Accessibility | Decision::OwnScheme));
        s.facts.is_none() || (keeping && s.facts_read.is_none_or(|t| now.duration_since(t) >= READ_EVERY))
    });
    if reload || stale {
        let f = facts();
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.facts = Some(f);
            s.facts_read = Some(now);
        });
    }
    let decision = decision();
    let changed = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let key = (decision, Some(look));
        let changed = s.logged != Some(key);
        s.logged = Some(key);
        changed
    });
    if changed {
        log(&format!("pointers: {} for {} at factor {}", decision.word(), look.0.title(), look.1));
    }
    if !decision.is_on() {
        give_back(decision.word());
        return;
    }
    let (applied, resting, last_look, last_apply) = STATE.with(|s| {
        let s = s.borrow();
        (s.applied, s.resting, s.last_look, s.last_apply)
    });
    if resting == Some(look) {
        return;
    }
    match applied {
        Some((was, fingerprint)) if was == look => {
            // Looked at once a second (or at once after a notification): still ours?
            if !reload && last_look.is_some_and(|t| now.duration_since(t) < LOOK_EVERY) {
                return;
            }
            STATE.with(|s| s.borrow_mut().last_look = Some(now));
            if arrow_fingerprint() == Some(fingerprint) {
                return;
            }
            // Windows loaded its own: read the person's settings again (they may have chosen their own).
            let f = facts();
            STATE.with(|s| s.borrow_mut().facts = Some(f));
            if !sp::decide(setting(), f).is_on() {
                APPLIED.store(false, Ordering::SeqCst);
                STATE.with(|s| s.borrow_mut().applied = None);
                log("pointers: Windows loaded its own pointers and the person's settings now keep them; left so");
                return;
            }
            if last_apply.is_some_and(|t| now.duration_since(t) < LOOK_EVERY) {
                return;
            }
            let too_many = STATE.with(|s| {
                let mut s = s.borrow_mut();
                while s.reapplies.front().is_some_and(|t| now.duration_since(*t) > REAPPLY_WINDOW) {
                    s.reapplies.pop_front();
                }
                s.reapplies.push_back(now);
                s.reapplies.len() > MAX_REAPPLIES
            });
            if too_many {
                APPLIED.store(false, Ordering::SeqCst);
                STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.applied = None;
                    s.resting = Some(look);
                });
                log(&format!(
                    "pointers: Windows loaded its own pointers {MAX_REAPPLIES} times within a minute: left to Windows until the look, the size or the setting changes"
                ));
                return;
            }
            log("pointers: Windows loaded its own pointers: the look's put on again");
            apply(look);
        }
        _ => apply(look),
    }
}

/// Puts the look's pointers on, all or none.
fn apply(look: (Set, i32)) {
    let (set, factor) = look;
    let started = Instant::now();
    let mut made: Vec<(Role, HCURSOR)> = Vec::with_capacity(Role::ALL.len());
    for role in Role::ALL {
        let p = sp::picture(set, role, factor);
        let side = sp::canvas(&p);
        let bytes = if p.is_animated() { sp::ani_bytes(&p) } else { sp::resource_bytes(&p, 0) };
        // SAFETY: a buffer of the length given, holding a cursor resource or an animated cursor.
        let c = unsafe {
            CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as u32, 0, 0x0003_0000, side, side, LR_DEFAULTCOLOR)
        };
        if c.is_null() {
            // SAFETY: a plain query.
            let error = unsafe { GetLastError() };
            for (_, h) in made {
                // SAFETY: pointers made here and not handed to Windows.
                unsafe { DestroyCursor(h) };
            }
            let first = STATE.with(|s| s.borrow_mut().failed.replace(look) != Some(look));
            if first {
                log(&format!(
                    "pointers: pointer {} of 14 could not be made (error {error}); none put on",
                    made_count(role)
                ));
            }
            STATE.with(|s| s.borrow_mut().resting = Some(look));
            return;
        }
        made.push((role, c));
    }
    let mut set_ok = 0;
    let mut iter = made.into_iter();
    for (role, c) in iter.by_ref() {
        // SAFETY: a pointer made above; Windows owns it from here on.
        if unsafe { SetSystemCursor(c, role.ocr()) } == 0 {
            log_win32(&format!("SetSystemCursor (pointer {} of 14)", set_ok + 1));
            // SAFETY: not taken by Windows.
            unsafe { DestroyCursor(c) };
            break;
        }
        set_ok += 1;
    }
    let rest: Vec<_> = iter.collect();
    if set_ok < Role::ALL.len() {
        for (_, c) in rest {
            // SAFETY: pointers made here and not handed to Windows.
            unsafe { DestroyCursor(c) };
        }
        APPLIED.store(true, Ordering::SeqCst);
        give_back("one pointer was refused: all or none");
        STATE.with(|s| s.borrow_mut().resting = Some(look));
        return;
    }
    APPLIED.store(true, Ordering::SeqCst);
    let fingerprint = arrow_fingerprint().unwrap_or(0);
    let now = Instant::now();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.applied = Some((look, fingerprint));
        s.last_apply = Some(now);
        s.last_look = Some(now);
        s.failed = None;
    });
    log(&format!(
        "pointers: {}'s 14 pointers put on at factor {factor} ({} ms; the arrow now {})",
        set.title(),
        started.elapsed().as_millis(),
        arrow_size().map_or_else(|| "not read".to_string(), |(w, h)| format!("{w}x{h}"))
    ));
}

fn made_count(role: Role) -> usize {
    Role::ALL.iter().position(|&r| r == role).map_or(0, |i| i + 1)
}

/// Gives the person's own pointers back if the look's are on (any thread).
pub fn give_back(why: &str) {
    if !APPLIED.swap(false, Ordering::SeqCst) {
        return;
    }
    // SAFETY: a plain request with no buffer; no message is sent.
    let ok = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) } != 0;
    if ok {
        log(&format!("pointers: the person's own pointers given back ({why})"));
    } else {
        log_win32("SystemParametersInfoW SPI_SETCURSORS (the person's own pointers could not be given back)");
    }
    // `try_with`: from the panic hook on another thread, or while the thread ends.
    let _ = STATE.try_with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            s.applied = None;
        }
    });
}

/// `--restore`: the person's own pointers back whatever this process knows (harmless when the look's
/// were never on: the same pointers come back).
pub fn give_back_always() {
    // SAFETY: a plain request with no buffer.
    if unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) } == 0 {
        log_win32("SystemParametersInfoW SPI_SETCURSORS (--restore)");
    }
}

/// A fingerprint of the arrow Windows shows now (its hot spot, mask and color bits): what tells
/// whether Windows loaded its own pointers again.
fn arrow_fingerprint() -> Option<u64> {
    with_arrow(|info| {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for b in bytes {
                h = (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
            }
        };
        eat(&info.xHotspot.to_le_bytes());
        eat(&info.yHotspot.to_le_bytes());
        for bitmap in [info.hbmMask, info.hbmColor] {
            eat(&bitmap_bits(bitmap));
        }
        h
    })
}

/// The arrow's size now (its mask's width and the height of one picture), for the log.
fn arrow_size() -> Option<(i32, i32)> {
    with_arrow(|info| {
        let b = bitmap_info(info.hbmMask).unwrap_or(BITMAP {
            bmType: 0,
            bmWidth: 0,
            bmHeight: 0,
            bmWidthBytes: 0,
            bmPlanes: 0,
            bmBitsPixel: 0,
            bmBits: null_mut(),
        });
        let h = if info.hbmColor.is_null() { b.bmHeight / 2 } else { b.bmHeight };
        (b.bmWidth, h)
    })
}

/// `f` with the arrow's ICONINFO; its two bitmaps are deleted after.
fn with_arrow<T>(f: impl FnOnce(&ICONINFO) -> T) -> Option<T> {
    // SAFETY: the shared system arrow (never destroyed); GetIconInfo's bitmaps are ours to delete.
    unsafe {
        let arrow = LoadCursorW(null_mut(), IDC_ARROW);
        if arrow.is_null() {
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(arrow, &mut info) == 0 {
            return None;
        }
        let out = f(&info);
        for b in [info.hbmMask, info.hbmColor] {
            if !b.is_null() {
                DeleteObject(b);
            }
        }
        Some(out)
    }
}

fn bitmap_info(bitmap: HBITMAP) -> Option<BITMAP> {
    if bitmap.is_null() {
        return None;
    }
    // SAFETY: a bitmap handle and a buffer of the size given.
    unsafe {
        let mut b: BITMAP = std::mem::zeroed();
        (GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) != 0).then_some(b)
    }
}

fn bitmap_bits(bitmap: HBITMAP) -> Vec<u8> {
    let Some(b) = bitmap_info(bitmap) else { return Vec::new() };
    let len = (b.bmWidthBytes * b.bmHeight).clamp(0, 1 << 20) as usize;
    let mut bits = vec![0u8; len];
    // SAFETY: a buffer of the length given.
    let n = unsafe { GetBitmapBits(bitmap, len as i32, bits.as_mut_ptr().cast()) };
    bits.truncate(n.max(0) as usize);
    bits
}

fn read_dword(key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut size = 4u32;
    // SAFETY: valid strings and a DWORD buffer of the size given.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

/// The text values under HKCU\Control Panel\Cursors (name, text as stored), read only.
fn cursor_values() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let key = wide("Control Panel\\Cursors");
    // SAFETY: a key opened for reading and closed; buffers of the sizes given.
    unsafe {
        let mut handle: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_READ, &mut handle) != ERROR_SUCCESS {
            return out;
        }
        for i in 0..256u32 {
            let mut name = [0u16; 256];
            let mut name_len = name.len() as u32;
            let mut kind = 0u32;
            let mut data = [0u16; 1024];
            let mut data_len = (data.len() * 2) as u32;
            let status = RegEnumValueW(
                handle,
                i,
                name.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                &mut kind,
                data.as_mut_ptr().cast(),
                &mut data_len,
            );
            if status != ERROR_SUCCESS {
                // ERROR_MORE_DATA for a value too long to be a pointer's file: counted as a scheme of
                // the person's own only if it is a role's (its name is known).
                if status == windows_sys::Win32::Foundation::ERROR_MORE_DATA {
                    out.push((String::from_utf16_lossy(&name[..name_len as usize]), "(long)".to_string()));
                    continue;
                }
                break;
            }
            if kind == REG_SZ || kind == REG_EXPAND_SZ {
                let chars = (data_len as usize / 2).min(data.len());
                let text = String::from_utf16_lossy(&data[..chars]).trim_end_matches('\0').to_string();
                out.push((String::from_utf16_lossy(&name[..name_len as usize]), text));
            }
        }
        RegCloseKey(handle);
    }
    out
}

fn windows_dir() -> String {
    let mut buf = [0u16; 260];
    // SAFETY: a buffer of the size given.
    let n = unsafe { GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n > buf.len() { "C:\\Windows".to_string() } else { String::from_utf16_lossy(&buf[..n]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC, GetDC, ReleaseDC};

    /// Every pointer of every look at factors 1 to 4 is made by Windows from the bytes the core
    /// writes (nothing is handed to Windows' pointer roles: the session's pointers are untouched),
    /// with its size and hot spot, and an animation keeps its frames (frame 0 and 5 draw differently).
    #[test]
    fn windows_makes_every_pointer_from_the_cores_bytes() {
        for set in Set::ALL {
            for factor in 1..=4 {
                for role in Role::ALL {
                    let p = sp::picture(set, role, factor);
                    let side = sp::canvas(&p);
                    let bytes = if p.is_animated() { sp::ani_bytes(&p) } else { sp::resource_bytes(&p, 0) };
                    // SAFETY: a buffer of the length given.
                    let c = unsafe {
                        CreateIconFromResourceEx(
                            bytes.as_ptr(),
                            bytes.len() as u32,
                            0,
                            0x0003_0000,
                            side,
                            side,
                            LR_DEFAULTCOLOR,
                        )
                    };
                    assert!(!c.is_null(), "{set:?} {role:?} x{factor}");
                    // SAFETY: the pointer made above; its bitmaps deleted.
                    unsafe {
                        let mut info: ICONINFO = std::mem::zeroed();
                        assert!(GetIconInfo(c, &mut info) != 0);
                        assert_eq!((info.xHotspot as i32, info.yHotspot as i32), p.hot, "{set:?} {role:?} x{factor}");
                        let b = bitmap_info(info.hbmMask).unwrap();
                        assert_eq!(b.bmWidth, side, "{set:?} {role:?} x{factor}");
                        assert_eq!(
                            info.hbmColor.is_null(),
                            p.is_one_bit(),
                            "one bit stays one bit (inverted pixels kept)"
                        );
                        for bm in [info.hbmMask, info.hbmColor] {
                            if !bm.is_null() {
                                DeleteObject(bm);
                            }
                        }
                        if p.is_animated() {
                            assert_ne!(drawn(c, side, 0), drawn(c, side, 5), "{set:?} {role:?}: animated");
                        }
                        DestroyCursor(c);
                    }
                }
            }
        }
    }

    /// Frame `step` of `c` drawn on white.
    fn drawn(c: HCURSOR, side: i32, step: u32) -> Vec<u8> {
        use windows_sys::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, PatBlt, SelectObject, WHITENESS,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DrawIconEx};
        // SAFETY: a memory DC with a DIB section of side x side, freed after.
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(null_mut(), screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, dib);
            PatBlt(dc, 0, 0, side, side, WHITENESS);
            DrawIconEx(dc, 0, 0, c, side, side, step, null_mut(), DI_NORMAL);
            let out = std::slice::from_raw_parts(bits as *const u8, (side * side * 4) as usize).to_vec();
            SelectObject(dc, old);
            DeleteObject(dib);
            DeleteDC(dc);
            out
        }
    }

    /// Twenty rounds of making a look's fourteen pointers (as `apply` does, without handing them to
    /// Windows: that would change the session's pointers) and destroying them, and twenty looks at the
    /// arrow (`arrow_fingerprint`, whose bitmaps are deleted), leave no GDI or USER object behind.
    #[test]
    fn making_pointers_and_looking_at_the_arrow_leak_nothing() {
        use windows_sys::Win32::System::Threading::{
            GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources,
        };
        // SAFETY: plain queries on this process.
        let count = || unsafe {
            (GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS), GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS))
        };
        let round = || {
            for set in [Set::Win98, Set::Win7] {
                let mut made = Vec::new();
                for role in Role::ALL {
                    let p = sp::picture(set, role, 2);
                    let side = sp::canvas(&p);
                    let bytes = if p.is_animated() { sp::ani_bytes(&p) } else { sp::resource_bytes(&p, 0) };
                    // SAFETY: a buffer of the length given.
                    made.push(unsafe {
                        CreateIconFromResourceEx(
                            bytes.as_ptr(),
                            bytes.len() as u32,
                            0,
                            0x0003_0000,
                            side,
                            side,
                            LR_DEFAULTCOLOR,
                        )
                    });
                }
                for c in made {
                    // SAFETY: made above.
                    unsafe { DestroyCursor(c) };
                }
            }
            let _ = arrow_fingerprint();
            let _ = arrow_size();
        };
        round();
        // The other tests of this program run beside this one and make windows and pictures of their
        // own: the counts are the process's, so the best of three tries counts (a leak of one object
        // a round shows as 20 in every try).
        let mut seen = Vec::new();
        for _ in 0..3 {
            let before = count();
            for _ in 0..20 {
                round();
            }
            let after = count();
            seen.push((before, after));
            if after.0 <= before.0 + 2 && after.1 <= before.1 + 2 {
                return;
            }
        }
        assert!(seen.is_empty(), "GDI and USER objects (before, after 20 rounds), three tries: {seen:?}");
    }

    /// Reading the person's pointer settings writes nothing and gives an answer.
    #[test]
    fn the_persons_settings_are_read() {
        let f = facts();
        let _ = f.accessibility || f.own_scheme;
        assert!(!windows_dir().is_empty());
    }
}
