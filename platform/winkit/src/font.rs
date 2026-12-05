//! The letters every program draws with: stored as pixels in the program (`bevel_core::text::stored`,
//! brief 89, 0.1.5), so that making a look never asks Windows for a font and cannot fail for want of
//! one. How they were made, and the check that they equal what Windows draws on this PC, are the
//! tests' (`gdi`).

use bevel_core::text::Font;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_UNAWARE, SetThreadDpiAwarenessContext};

mod fallback;
#[cfg(test)]
mod gdi;

pub use fallback::install as install_fallback;

/// The stored letters of `face` at `px` pixels per em, regular or bold (every alphabet Bevel95 has
/// letters for). Nothing of the PC's is asked, so nothing can fail: every face, size and weight
/// the programs ask for is stored (`gdi`'s test `the_stored_letters_are_what_windows_draws` fails
/// otherwise), and one that were not, a mistake in the program, would get MS Sans Serif 8pt of
/// the same weight rather than no window.
pub fn letters(face: &str, px: i32, bold: bool) -> Font {
    // The one exception to "Windows is never asked": a Chinese, Japanese or Korean character, which
    // no stored font holds, gets its letter from Windows when it is first drawn (`fallback`), and
    // shows as '?' as before if that fails. Nothing is asked here, at a start.
    fallback::install();
    bevel_core::text::stored(face, px, bold)
        .or_else(|| bevel_core::text::stored("MS Sans Serif", 11, bold))
        .expect("the stored MS Sans Serif letters (proved by the tests)")
}

/// While alive, Windows' calls on this thread behave as if the screen were 96 DPI: the shell's
/// pictures come at their 96-DPI sizes (`shell`, `start_menu`), and the tests' font drawing
/// (`gdi`) picks the 96-DPI raster font file (SSERIFE.FON) even on a high-DPI monitor.
pub struct DpiUnaware(DPI_AWARENESS_CONTEXT);

impl DpiUnaware {
    pub fn enter() -> DpiUnaware {
        // SAFETY: plain Win32 call with a predefined context constant.
        DpiUnaware(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE) })
    }
}

impl Drop for DpiUnaware {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: restores the context returned by the earlier call.
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

