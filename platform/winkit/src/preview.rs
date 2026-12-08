//! The settings the welcome is previewing, for Bevel95's other programs (decisions.md, "The
//! first-launch welcome", "The programs follow the look being previewed").
//!
//! Until the welcome's OK nothing is written to settings.txt (the hold), yet every program of the
//! copy, started meanwhile or already running, is to show the look, style, size and colors the bar
//! shows. So while the hold lasts the bar keeps the held settings text in a named place in memory
//! (a file mapping backed by Windows' paging file, never a file on the disk), named after the copy
//! (`copy::name`), and `look` reads that text instead of settings.txt when it is there. The bar
//! changes it with every held save, before it tells the programs the look changed; it takes it away
//! when the hold ends (after OK has written the same text to settings.txt, so nothing changes on
//! screen then) and at every end of its life as a bar (`withdraw`: its window's end, before a file
//! job may keep the process). A bar that ends without OK (an exit, a crash) leaves nothing: the place
//! goes with the bar's last handle.
//!
//! **Trust** (the review of 2026-12-08, A1): the bar publishes only into a place it made itself (a
//! name that exists already was made by someone else: another process, or an older bar still
//! lingering; then nothing is published and the programs read settings.txt). The place carries the
//! publishing process's id and start time, and a reader takes the text ONLY while that process is
//! there, with that start time, and is this copy's own bevel95.exe (`trusted`); else it reads the
//! file. That closes a stale place and another program squatting the name.
//!
//! The place: 32 bytes of header (a mark, a change counter, the text's length, the publisher's
//! process id, its start time) and the text in UTF-8. One writer (the bar's thread); a reader copies
//! the text and checks that the counter did not move meanwhile and was even (no change half done),
//! else it tries again.

use std::ptr::null;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering, fence};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW,
    PAGE_READWRITE, UnmapViewOfFile,
};

use crate::util::wide;

/// The place's name without the copy (`copy::name` adds it).
const BASE: &str = "Local\\Bevel95.LookPreview";
/// The place's size: a settings.txt is a few hundred bytes; a text longer than this is not shown.
const SIZE: usize = 256 * 1024;
const HEADER: usize = 32;
/// The first four bytes once a text is in ("B95Q": the header with the publisher, since the review
/// of 2026-12-08; a place of the earlier form, "B95P", is never read).
const MARK: u32 = 0x5135_3942;
/// How often a reader tries again while the bar is changing the text.
const TRIES: u32 = 200;

/// The bar's place while the hold lasts.
struct Place {
    handle: HANDLE,
    at: *mut u8,
}

// SAFETY: the handle and the view belong to this process and are used under `PUBLISHED`'s lock only.
unsafe impl Send for Place {}

impl Drop for Place {
    fn drop(&mut self) {
        // SAFETY: the view and handle this value made, each released once.
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at.cast() });
            CloseHandle(self.handle);
        }
    }
}

static PUBLISHED: Mutex<Option<Place>> = Mutex::new(None);
/// Said once a run: the name was taken already, nothing was published.
static TAKEN_SAID: AtomicBool = AtomicBool::new(false);

fn published() -> std::sync::MutexGuard<'static, Option<Place>> {
    PUBLISHED.lock().unwrap_or_else(|e| e.into_inner())
}

/// This copy's place's name.
fn place_name() -> String {
    crate::copy::name(BASE)
}

/// The bar, while the welcome holds the settings: `text` is what Bevel95's programs show from now
/// on, as if settings.txt said it. False when it could not be (logged; the programs then read
/// settings.txt as before).
pub fn publish(text: &str) -> bool {
    publish_as(&place_name(), text)
}

/// The hold ended, or the bar's life as a bar ends: the programs read settings.txt again. Safe to
/// call any number of times.
pub fn withdraw() {
    published().take();
}

/// The settings a running bar of this copy is previewing now, if its welcome holds them and that
/// bar is really there (`trusted`).
pub fn text() -> Option<String> {
    read_from(&place_name(), &|pid, start| publisher_is_this_copys_bar(pid, start))
}

/// This process's start time (GetProcessTimes' creation time, in 100-ns steps), 0 when unknown.
fn own_start() -> u64 {
    // SAFETY: the pseudo handle of this process; sized out-values.
    unsafe { start_of(windows_sys::Win32::System::Threading::GetCurrentProcess()) }
}

/// A process's start time (`process`: a handle with query rights), 0 when unknown.
///
/// # Safety
/// `process` is a valid process handle.
unsafe fn start_of(process: HANDLE) -> u64 {
    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: as the caller promises; four sized out-values.
    let ok = unsafe { windows_sys::Win32::System::Threading::GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) } != 0;
    if ok { (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime) } else { 0 }
}

/// What a reader found of the publishing process (None: it is not there, or cannot be asked).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publisher {
    pub start: u64,
    /// Its program file's fingerprint (`copy::fingerprint`).
    pub program: String,
}

/// The deciding piece (the review of 2026-12-08, A1): a place is trusted only when its publisher is
/// this very process with the same start (the bar reading its own), or a process that is there with
/// the start time the place names, running this copy's bevel95.exe (`bar`: its fingerprint). A
/// publisher of start time 0 (unknown) is never trusted from outside.
pub fn trusted(pid: u32, start: u64, own: (u32, u64), found: Option<&Publisher>, bar: &str) -> bool {
    if start == 0 || pid == 0 {
        return false;
    }
    if (pid, start) == own {
        return true;
    }
    found.is_some_and(|p| p.start == start && p.program == bar)
}

/// The real check: the process `pid` that published with start `start` is this copy's bar.
fn publisher_is_this_copys_bar(pid: u32, start: u64) -> bool {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    let own = (std::process::id(), own_start());
    let found = (pid != own.0).then(|| {
        // SAFETY: a process handle opened with the least query right, asked and closed here; a
        // sized buffer.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let start = start_of(process);
            let mut buf = vec![0u16; 1024];
            let mut size = buf.len() as u32;
            let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size) != 0;
            CloseHandle(process);
            named.then(|| Publisher { start, program: crate::copy::fingerprint(std::path::Path::new(&String::from_utf16_lossy(&buf[..size as usize]))) })
        }
    });
    let bar = crate::copy::fingerprint(&crate::copy::bar_of_this_copy());
    trusted(pid, start, own, found.flatten().as_ref(), &bar)
}

fn publish_as(name: &str, text: &str) -> bool {
    if text.len() > SIZE - HEADER {
        crate::log::log("preview: the held settings are too long to show to the other programs");
        published().take();
        return false;
    }
    let mut place = published();
    if place.is_none() {
        let wide_name = wide(name);
        // SAFETY: a null-terminated name; a mapping backed by the paging file, its handle and view
        // owned by the `Place` made below.
        unsafe {
            let handle = CreateFileMappingW(INVALID_HANDLE_VALUE, null(), PAGE_READWRITE, 0, SIZE as u32, wide_name.as_ptr());
            if handle.is_null() {
                crate::log::log_win32("CreateFileMappingW(the look being previewed)");
                return false;
            }
            // A place of that name made by someone else (another process, an older bar still
            // there): never written into, nothing published (A1).
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                if !TAKEN_SAID.swap(true, Ordering::SeqCst) {
                    crate::log::log("preview: the place for the look being previewed exists already (made by another process); nothing is published, the programs read settings.txt (logged once)");
                }
                return false;
            }
            let view = MapViewOfFile(handle, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, SIZE);
            if view.Value.is_null() {
                crate::log::log_win32("MapViewOfFile(the look being previewed)");
                CloseHandle(handle);
                return false;
            }
            *place = Some(Place { handle, at: view.Value.cast() });
        }
    }
    let Some(p) = place.as_ref() else { return false };
    // SAFETY: the view is SIZE bytes, aligned to a page; the text fits behind the header (checked).
    unsafe { write(p.at, text.as_bytes(), std::process::id(), own_start()) };
    true
}

/// Writes `bytes` with the publisher (`pid`, `start`) into the place at `at` (the one writer).
///
/// # Safety
/// `at` is a writable view of at least `HEADER + bytes.len()` bytes, aligned to 4.
unsafe fn write(at: *mut u8, bytes: &[u8], pid: u32, start: u64) {
    // SAFETY: the caller's view; the header's words are aligned to 4.
    unsafe {
        let mark = AtomicU32::from_ptr(at.cast::<u32>());
        let counter = AtomicU32::from_ptr(at.add(4).cast::<u32>());
        let len = AtomicU32::from_ptr(at.add(8).cast::<u32>());
        let who = AtomicU32::from_ptr(at.add(12).cast::<u32>());
        let start_low = AtomicU32::from_ptr(at.add(16).cast::<u32>());
        let start_high = AtomicU32::from_ptr(at.add(20).cast::<u32>());
        let before = counter.load(Ordering::Relaxed);
        // Odd: a change is half done.
        counter.store(before.wrapping_add(1) | 1, Ordering::Relaxed);
        fence(Ordering::Release);
        len.store(bytes.len() as u32, Ordering::Relaxed);
        who.store(pid, Ordering::Relaxed);
        start_low.store(start as u32, Ordering::Relaxed);
        start_high.store((start >> 32) as u32, Ordering::Relaxed);
        for (i, b) in bytes.iter().enumerate() {
            std::ptr::write_volatile(at.add(HEADER + i), *b);
        }
        // Even again: whole.
        counter.store((before.wrapping_add(1) | 1).wrapping_add(1), Ordering::Release);
        mark.store(MARK, Ordering::Release);
    }
}

/// The text in the place at `at` with its publisher (process id, start time), or None when there is
/// none yet or it kept changing.
///
/// # Safety
/// `at` is a readable view of `SIZE` bytes, aligned to 4.
unsafe fn read(at: *const u8) -> Option<(String, u32, u64)> {
    // SAFETY: the caller's view; atomics only read here.
    unsafe {
        let word = |offset: usize| AtomicU32::from_ptr(at.add(offset).cast::<u32>().cast_mut());
        let (mark, counter, len, who, start_low, start_high) = (word(0), word(4), word(8), word(12), word(16), word(20));
        for _ in 0..TRIES {
            if mark.load(Ordering::Acquire) != MARK {
                return None;
            }
            let first = counter.load(Ordering::Acquire);
            if first & 1 == 1 {
                std::thread::yield_now();
                continue;
            }
            let n = (len.load(Ordering::Relaxed) as usize).min(SIZE - HEADER);
            let pid = who.load(Ordering::Relaxed);
            let start = (u64::from(start_high.load(Ordering::Relaxed)) << 32) | u64::from(start_low.load(Ordering::Relaxed));
            let bytes: Vec<u8> = (0..n).map(|i| std::ptr::read_volatile(at.add(HEADER + i))).collect();
            fence(Ordering::Acquire);
            if counter.load(Ordering::Relaxed) == first {
                return String::from_utf8(bytes).ok().map(|text| (text, pid, start));
            }
        }
        None
    }
}

/// The place `name`'s text, when its publisher passes `trust` (process id, start time).
fn read_from(name: &str, trust: &dyn Fn(u32, u64) -> bool) -> Option<String> {
    let wide_name = wide(name);
    // SAFETY: a null-terminated name; the handle and the view are released before returning.
    let found = unsafe {
        let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide_name.as_ptr());
        if handle.is_null() {
            return None;
        }
        let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, SIZE);
        let found = if view.Value.is_null() { None } else { read(view.Value.cast::<u8>().cast_const()) };
        if !view.Value.is_null() {
            UnmapViewOfFile(view);
        }
        CloseHandle(handle);
        found
    };
    let (text, pid, start) = found?;
    trust(pid, start).then_some(text)
}

/// What `look` reads: the previewed settings when a bar of this copy holds them, else settings.txt
/// as it is (`file`, read only then).
pub fn or_file(preview: Option<String>, file: impl FnOnce() -> crate::state_file::Read) -> crate::state_file::Read {
    match preview {
        Some(text) => crate::state_file::Read::Text(text),
        None => file(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state_file::Read;

    /// The tests that publish take turns (one place per process).
    static SERIAL: Mutex<()> = Mutex::new(());

    /// This test process as the publisher (the bar reading its own place).
    fn mine(pid: u32, start: u64) -> bool {
        trusted(pid, start, (std::process::id(), own_start()), None, "")
    }

    /// The place round trip: nothing before the bar publishes, the text after, each change seen
    /// whole, nothing once withdrawn; a name of another copy sees nothing.
    #[test]
    fn the_programs_see_what_the_bar_previews_and_nothing_after() {
        let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let name = format!("Local\\Bevel95.LookPreview.test.{}", std::process::id());
        assert_eq!(read_from(&name, &mine), None, "no bar previewing");
        assert!(publish_as(&name, "era = win98\n"));
        assert_eq!(read_from(&name, &mine).as_deref(), Some("era = win98\n"));
        assert!(publish_as(&name, "era = win2000\nbar_style = xp\nscale_xp = 2\n"));
        assert_eq!(read_from(&name, &mine).as_deref(), Some("era = win2000\nbar_style = xp\nscale_xp = 2\n"));
        assert!(publish_as(&name, "a"), "a shorter text after a longer one");
        assert_eq!(read_from(&name, &mine).as_deref(), Some("a"));
        assert_eq!(read_from(&format!("{name}.other"), &mine), None, "another copy's name");
        // A reader that does not trust the publisher reads nothing from it.
        assert_eq!(read_from(&name, &|_, _| false), None);
        withdraw();
        assert_eq!(read_from(&name, &mine), None, "the hold ended: nothing left behind");
        withdraw();
        assert!(!publish_as(&name, &"x".repeat(SIZE)), "too long: not shown");
        assert_eq!(read_from(&name, &mine), None);
    }

    /// A name someone else made already (A1, b): never written into, nothing published.
    #[test]
    fn a_place_made_by_someone_else_is_never_used() {
        let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let name = format!("Local\\Bevel95.LookPreview.squat.{}", std::process::id());
        let wide_name = wide(&name);
        // SAFETY: a mapping made and closed by this test (standing for another process's).
        let other = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, null(), PAGE_READWRITE, 0, SIZE as u32, wide_name.as_ptr()) };
        assert!(!other.is_null());
        assert!(!publish_as(&name, "era = win95\n"), "taken: not published");
        assert_eq!(read_from(&name, &mine), None, "and nothing was written into it");
        // SAFETY: the handle made above.
        unsafe { CloseHandle(other) };
        assert!(publish_as(&name, "era = win95\n"), "once gone, the bar makes its own");
        withdraw();
    }

    /// The trust rule (A1, c), every row.
    #[test]
    fn only_this_copys_running_bar_is_trusted() {
        let bar = "0123456789abcdef";
        let own = (100, 5_000);
        let there = |start: u64, program: &str| Some(Publisher { start, program: program.to_string() });
        assert!(trusted(100, 5_000, own, None, bar), "this very process");
        assert!(!trusted(100, 4_999, own, None, bar), "this pid, another start: an older process's place");
        assert!(trusted(200, 7_000, own, there(7_000, bar).as_ref(), bar), "this copy's bar, there with that start");
        assert!(!trusted(200, 7_000, own, None, bar), "the publisher is gone");
        assert!(!trusted(200, 7_000, own, there(7_001, bar).as_ref(), bar), "the pid reused by a later process");
        assert!(!trusted(200, 7_000, own, there(7_000, "fedcba9876543210").as_ref(), bar), "another program (or another copy's bar)");
        assert!(!trusted(200, 0, own, there(0, bar).as_ref(), bar), "an unknown start is never trusted");
        assert!(!trusted(0, 7_000, own, None, bar));
    }

    /// A reader never takes a half-done change: an odd counter or no mark is no text.
    #[test]
    fn a_half_done_change_is_never_read() {
        let mut buf = vec![0u64; SIZE / 8];
        let at = buf.as_mut_ptr().cast::<u8>();
        // SAFETY: a buffer of SIZE bytes aligned to 8.
        unsafe {
            assert_eq!(read(at), None, "no mark yet");
            write(at, b"colors = 16\n", 42, 0x1_0000_0002);
            assert_eq!(read(at), Some(("colors = 16\n".to_string(), 42, 0x1_0000_0002)));
            AtomicU32::from_ptr(at.add(4).cast::<u32>()).fetch_add(1, Ordering::SeqCst);
            assert_eq!(read(at), None, "a change half done is not read");
        }
    }

    /// The deciding piece: the preview wins and the file is then not even read; without one the
    /// file as it is.
    #[test]
    fn the_preview_wins_over_the_file() {
        let read = or_file(Some("era = win2000\n".into()), || panic!("the file is not read while a preview is in force"));
        assert!(matches!(read, Read::Text(t) if t == "era = win2000\n"));
        assert!(matches!(or_file(None, || Read::Missing), Read::Missing));
        assert!(matches!(or_file(None, || Read::Text("era = win95\n".into())), Read::Text(t) if t == "era = win95\n"));
    }
}
