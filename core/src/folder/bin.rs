//! The Recycle Bin window's rules that are not drawing: which window shows the Recycle Bin under
//! each bar style, and the look's messages when a command on its items could not be done.

use crate::theme::{BarStyle, Era};

/// Whether Bevel95's own Recycle Bin window shows the Recycle Bin under `style`: the classic looks
/// (95, 98, 2000) and XP's style (XP's folder window, its Recycle Bin Tasks: `xp_tasks`); under 7's
/// style it is always Windows' own window (each look stays pure; the review of 2026-12-06, finding
/// 2). The one rule every way into the Recycle Bin asks.
pub fn ours_under(style: BarStyle) -> bool {
    style != BarStyle::Seven
}

/// What a refused command was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Restore,
    Delete,
}

/// The look's message when a Delete or Restore was refused because an item named is no longer in
/// the Recycle Bin (restored, deleted or emptied elsewhere meanwhile; the review of 2026-12-06,
/// finding 5): (title, text). 95 and 98 had SHELL32's own words for an item that is gone, "This
/// item cannot be found." (string 6456, in the PCs' SHELL32.DLL); 2000's SHELL32 has no such string
/// (6456 is gone there), so plain words. Several items and the line saying nothing was done are
/// Bevel95's own words (PROVISIONAL). The title is the window's, "Recycle Bin".
pub fn gone_message(era: Era, gone: usize, verb: Verb) -> (String, String) {
    let nothing = match verb {
        Verb::Restore => "Nothing was restored.",
        Verb::Delete => "Nothing was deleted.",
    };
    let gap = if era == Era::Win2000 { " " } else { "  " };
    let first = match (era, gone) {
        (Era::Win2000, 1) => "This item is no longer in the Recycle Bin.",
        (Era::Win2000, _) => "Some of these items are no longer in the Recycle Bin.",
        (_, 1) => "This item cannot be found.",
        _ => "Some of these items cannot be found.",
    };
    ("Recycle Bin".into(), format!("{first}{gap}{nothing}"))
}

/// The look's message when Windows could not restore the items (an error, `hr`; the review of
/// 2026-12-06, finding 4): (title, text) in the pattern of the looks' file errors ("Error Moving
/// File" / "Cannot move file:": Restore was a move in 95 to 2000), Windows' error number given.
/// Not measured (the originals' failure was not caught on a Reference PC): PROVISIONAL. A cancel
/// says nothing.
pub fn restore_failed(era: Era, hr: i32) -> (String, String) {
    let code = format!("0x{:08X}", hr as u32);
    match era {
        Era::Win2000 => (
            "Error Moving File or Folder".into(),
            format!("Cannot move file: Windows could not restore it (error {code})."),
        ),
        _ => ("Error Moving File".into(), format!("Cannot move file:  Windows could not restore it (error {code}).")),
    }
}

/// The look's message when Windows could not delete the items for good (an error): as
/// `restore_failed`, "Error Deleting File" / "Cannot delete file:" (SHELL32 6019's pattern).
/// PROVISIONAL.
pub fn delete_failed(era: Era, hr: i32) -> (String, String) {
    let code = format!("0x{:08X}", hr as u32);
    match era {
        Era::Win2000 => (
            "Error Deleting File or Folder".into(),
            format!("Cannot delete file: Windows could not delete it (error {code})."),
        ),
        _ => {
            ("Error Deleting File".into(), format!("Cannot delete file:  Windows could not delete it (error {code})."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_looks_and_xp_show_their_own_recycle_bin() {
        assert!(ours_under(BarStyle::Classic));
        assert!(ours_under(BarStyle::Xp));
        assert!(!ours_under(BarStyle::Seven));
    }

    #[test]
    fn a_refused_command_says_so_in_the_looks_words() {
        assert_eq!(
            gone_message(Era::Win98, 1, Verb::Delete),
            ("Recycle Bin".into(), "This item cannot be found.  Nothing was deleted.".into())
        );
        assert_eq!(
            gone_message(Era::Win95, 3, Verb::Restore).1,
            "Some of these items cannot be found.  Nothing was restored."
        );
        assert_eq!(
            gone_message(Era::Win2000, 1, Verb::Restore).1,
            "This item is no longer in the Recycle Bin. Nothing was restored."
        );
        assert_eq!(restore_failed(Era::Win98, 0x8007_0005_u32 as i32).0, "Error Moving File");
        assert!(restore_failed(Era::Win2000, 0x8007_0005_u32 as i32).1.contains("0x80070005"));
        assert_eq!(delete_failed(Era::Win2000, -1).0, "Error Deleting File or Folder");
    }
}
