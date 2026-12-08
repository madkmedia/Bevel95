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
//! screen then). A bar that ends without OK (an exit, a crash) leaves nothing: the place goes with
//! the bar's last handle.
//!
//! The place: 16 bytes of header (a mark, a change counter, the text's length) and the text in
//! UTF-8. One writer (the bar's thread); a reader copies the text and checks that the counter did
//! not move meanwhile and was even (no change half done), else it tries again.

use std::ptr::null;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering, fence};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW,
    PAGE_READWRITE, UnmapViewOfFile,
};

use crate::util::wide;

/// The place's name without the copy (`copy::name` adds it).
const BASE: &str = "Local\\Bevel95.LookPreview";
/// The place's size: a settings.txt is a few hundred bytes; a text longer than this is not shown.
const SIZE: usize = 256 * 1024;
const HEADER: usize = 16;
/// The first four bytes once a text is in ("B95P").
const MARK: u32 = 0x5035_3942;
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

/// The hold ended: the programs read settings.txt again.
pub fn withdraw() {
    published().take();
}

/// The settings a running bar of this copy is previewing now, if its welcome holds them.
pub fn text() -> Option<String> {
    read_from(&place_name())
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
    unsafe { write(p.at, text.as_bytes()) };
    true
}

/// Writes `bytes` into the place at `at` (the one writer).
///
/// # Safety
/// `at` is a writable view of at least `HEADER + bytes.len()` bytes, aligned to 4.
unsafe fn write(at: *mut u8, bytes: &[u8]) {
    // SAFETY: the caller's view; the header's words are aligned to 4.
    unsafe {
        let mark = AtomicU32::from_ptr(at.cast::<u32>());
        let counter = AtomicU32::from_ptr(at.add(4).cast::<u32>());
        let len = AtomicU32::from_ptr(at.add(8).cast::<u32>());
        let before = counter.load(Ordering::Relaxed);
        // Odd: a change is half done.
        counter.store(before.wrapping_add(1) | 1, Ordering::Relaxed);
        fence(Ordering::Release);
        len.store(bytes.len() as u32, Ordering::Relaxed);
        for (i, b) in bytes.iter().enumerate() {
            std::ptr::write_volatile(at.add(HEADER + i), *b);
        }
        // Even again: whole.
        counter.store((before.wrapping_add(1) | 1).wrapping_add(1), Ordering::Release);
        mark.store(MARK, Ordering::Release);
    }
}

/// The text in the place at `at`, or None when there is none yet or it kept changing.
///
/// # Safety
/// `at` is a readable view of `SIZE` bytes, aligned to 4.
unsafe fn read(at: *const u8) -> Option<String> {
    // SAFETY: the caller's view; atomics only read here.
    unsafe {
        let mark = AtomicU32::from_ptr(at.cast::<u32>().cast_mut());
        let counter = AtomicU32::from_ptr(at.add(4).cast::<u32>().cast_mut());
        let len = AtomicU32::from_ptr(at.add(8).cast::<u32>().cast_mut());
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
            let bytes: Vec<u8> = (0..n).map(|i| std::ptr::read_volatile(at.add(HEADER + i))).collect();
            fence(Ordering::Acquire);
            if counter.load(Ordering::Relaxed) == first {
                return String::from_utf8(bytes).ok();
            }
        }
        None
    }
}

fn read_from(name: &str) -> Option<String> {
    let wide_name = wide(name);
    // SAFETY: a null-terminated name; the handle and the view are released before returning.
    unsafe {
        let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide_name.as_ptr());
        if handle.is_null() {
            return None;
        }
        let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, SIZE);
        let text = if view.Value.is_null() { None } else { read(view.Value.cast::<u8>().cast_const()) };
        if !view.Value.is_null() {
            UnmapViewOfFile(view);
        }
        CloseHandle(handle);
        text
    }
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

    /// The place round trip: nothing before the bar publishes, the text after, each change seen
    /// whole, nothing once withdrawn; a name of another copy sees nothing.
    #[test]
    fn the_programs_see_what_the_bar_previews_and_nothing_after() {
        let name = format!("Local\\Bevel95.LookPreview.test.{}", std::process::id());
        assert_eq!(read_from(&name), None, "no bar previewing");
        assert!(publish_as(&name, "era = win98\n"));
        assert_eq!(read_from(&name).as_deref(), Some("era = win98\n"));
        assert!(publish_as(&name, "era = win2000\nbar_style = xp\nscale_xp = 2\n"));
        assert_eq!(read_from(&name).as_deref(), Some("era = win2000\nbar_style = xp\nscale_xp = 2\n"));
        assert!(publish_as(&name, "a"), "a shorter text after a longer one");
        assert_eq!(read_from(&name).as_deref(), Some("a"));
        assert_eq!(read_from(&format!("{name}.other")), None, "another copy's name");
        withdraw();
        assert_eq!(read_from(&name), None, "the hold ended: nothing left behind");
        assert!(!publish_as(&name, &"x".repeat(SIZE)), "too long: not shown");
        assert_eq!(read_from(&name), None);
    }

    /// A reader never takes a half-done change: an odd counter or no mark is no text.
    #[test]
    fn a_half_done_change_is_never_read() {
        let mut buf = vec![0u32; SIZE / 4];
        let at = buf.as_mut_ptr().cast::<u8>();
        // SAFETY: a buffer of SIZE bytes aligned to 4.
        unsafe {
            assert_eq!(read(at), None, "no mark yet");
            write(at, b"colors = 16\n");
            assert_eq!(read(at).as_deref(), Some("colors = 16\n"));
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
