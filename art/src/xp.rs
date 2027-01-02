//! Windows XP's taskbar and Start menu (Luna, blue), for Bevel95's XP bar style (brief 112).
//!
//! Since brief 117 every picture here is from the owner's own Windows XP (the Reference PC made
//! from the owner's disc, XP Professional SP3): Luna's bitmaps from its luna.msstyles, and cuts
//! from the PC's captures where Windows draws in code. The cutting tool is `core/tests/xp_pc.rs`
//! (`cut_xp_art`); the private list of where each came from is `private/art-inventory.md`. The
//! first pass from published screenshots (one sheet, `luna.rgba`) is gone.

use crate::{Art, Depth, Entry, Look};

const XP: &[Look] = &[Look::WinXp];

/// One picture of the owner's own XP (True Color).
const fn xp(what: &'static str, bytes: &'static [u8]) -> Entry {
    Entry { what, looks: XP, depth: Depth::TrueColor, art: Art::Bytes(bytes) }
}

pub(crate) const ENTRIES: &[Entry] = &[
    // From the owner's own Windows XP (brief 117; `core/tests/xp_pc.rs`, `cut_xp_art`): Luna's
    // bitmaps from its luna.msstyles as stored (straight alpha; the theme's see-through colour,
    // magenta or red, made alpha 0), drawn by XP's theme engine with their sizing margins.
    // 50x28: TaskBar.BackgroundBottom (tiled; margins 0, 0, 15, 11).
    xp("xp/taskbar", include_bytes!("../assets/xp/taskbar.rgba")),
    // 99x99: Start::Button, 3 states of 33 (normal, under the pointer, pressed; margins 6, 52, 13,
    // 14; magenta see-through).
    xp("xp/start-button", include_bytes!("../assets/xp/start-button.rgba")),
    // 72x90: the flag and the word "start" as Windows drew them on each state (3 of 30 rows; x
    // 8..80 of the button), cut from the captures desktop, start-hot-edge and start-open: the
    // pixels that differ from the button painted from the theme, the rest see-through.
    xp("xp/start-word", include_bytes!("../assets/xp/start-word.rgba")),
    // 391x5: the Start menu's drop shadow on the bar's top rows while the menu is open (Windows opens
    // it at the press), its share of black per pixel (premultiplied black), measured on the owner's
    // start-open capture against the unshadowed bar (the owner's fault of 2026-11-26).
    xp("xp/start-menu-shadow", include_bytes!("../assets/xp/start-menu-shadow.rgba")),
    // 26x168: TaskBand::Toolbar.Button, 6 states of 28 (normal, under the pointer, pressed, -, in
    // front, in front under the pointer; margins 17, 5, 15, 8; magenta see-through).
    xp("xp/task-button", include_bytes!("../assets/xp/task-button.rgba")),
    // 26x28: TaskBand.FlashButton (margins 4; magenta see-through).
    xp("xp/task-flash", include_bytes!("../assets/xp/task-flash.rgba")),
    // 110x28: TrayNotifyHoriz's background (margins 34, 10, 12, 12; red see-through).
    xp("xp/tray", include_bytes!("../assets/xp/tray.rgba")),
    // 19x120: the notification area's round arrow (GitHub issue 13), TrayNotifyHoriz::Button then
    // TrayNotifyHorizOpen::Button, each 3 states of 20 (normal, under the pointer, pressed; TrueSize,
    // alpha); `cut_xp_tray_chevron`.
    xp("xp/tray-chevron", include_bytes!("../assets/xp/tray-chevron.rgba")),
    // Quick Launch on XP's bar (`core::xp_quick`; `cut_xp_quick_launch`). 13x168:
    // TaskBar::Toolbar.Button (TaskBandButtonNoEdge), 6 states of 28 (normal, under the pointer,
    // pressed, disabled, checked, checked under the pointer; margins 8, 3, 18, 8; magenta
    // see-through). 8x72: TaskBar::Rebar.Chevron's glyph (TaskbarChevron), 6 states of 12 (magenta
    // see-through).
    xp("xp/quick-button", include_bytes!("../assets/xp/quick-button.rgba")),
    xp("xp/quick-chevron", include_bytes!("../assets/xp/quick-chevron.rgba")),
    // 16x32: Internet Explorer, then Show Desktop, as XP drew them on the band (cut from the XP
    // Reference PC's capture `xp-quick-launch/ql-on-locked-0tasks`): each pixel XP's PREMULTIPLIED
    // colour (the capture less the band's share) with the icon file's own alpha (iexplore.exe
    // 32528, explorer.exe 103), laid by `(d * (255 - a) + 127) / 255` (`core::xp_quick`).
    xp("xp/quick-icons", include_bytes!("../assets/xp/quick-icons.rgba")),
    // The Start menu. 120x63: StartPanel.UserPane (margins 59, 60, 62, 0; magenta see-through: the
    // rounded corners).
    xp("xp/menu-band", include_bytes!("../assets/xp/menu-band.rgba")),
    // 156x4: StartPanel.ProgList, the left column (margins 2, 153, 3, 0).
    xp("xp/menu-left", include_bytes!("../assets/xp/menu-left.rgba")),
    // 180x6: StartPanel.PlacesList, the right column (margins 172, 7, 3, 1).
    xp("xp/menu-right", include_bytes!("../assets/xp/menu-right.rgba")),
    // 97x39: StartPanel.Logoff, the bottom band (margins 49, 47, 0, 38).
    xp("xp/menu-logoff", include_bytes!("../assets/xp/menu-logoff.rgba")),
    // 72x48: StartPanel.LogoffButtons, normal then under the pointer (24x24 each: undock, log off,
    // turn off; alpha).
    xp("xp/menu-logoff-buttons", include_bytes!("../assets/xp/menu-logoff-buttons.rgba")),
    // 55x55: StartPanel.UserPicture, the user picture's frame (margins 6, 10, 6, 10; alpha).
    xp("xp/menu-user-frame", include_bytes!("../assets/xp/menu-user-frame.rgba")),
    // 4x2: StartPanel.MorePrograms, All Programs' part (margins 3, 0, 0, 1).
    xp("xp/menu-more", include_bytes!("../assets/xp/menu-more.rgba")),
    // 16x48: StartPanel.MoreProgramsArrow, normal then under the pointer (alpha).
    xp("xp/menu-more-arrow", include_bytes!("../assets/xp/menu-more-arrow.rgba")),
    // 48x48: the user picture, chess (one of XP's stock pictures, from the owner's XP).
    xp("xp/menu-user-picture", include_bytes!("../assets/xp/menu-user-picture.rgba")),
    // Cuts from the owner's start-open: the left separator (160x2), the right one (134x2), the
    // right column's ten icons (24x24 each, on the column's blue, stacked).
    xp("xp/menu-separator-left", include_bytes!("../assets/xp/menu-separator-left.rgba")),
    xp("xp/menu-separator-right", include_bytes!("../assets/xp/menu-separator-right.rgba")),
    xp("xp/menu-right-icons", include_bytes!("../assets/xp/menu-right-icons.rgba")),
    // The Start menu's fold-outs (All Programs, its folders, My Recent Documents; `core::xp_cascade`,
    // `core/tests/xp_foldouts_pc.rs`, `cut_xp_foldout_art`). 184x22: StartMenu::Toolbar's background
    // (StartGroupBackground; margins 6, 5, 3, 4). 8x6: StartMenu::Toolbar.Button (StartGroupToolbarButton),
    // 3 states of 2 rows (normal, under the pointer, pressed; margins 6, 1, 0, 0; red see-through).
    // 185x9: StartMenu::MenuBand.Seperator (StartGroupSeperator; margins 6, 1, 3, 0; alpha).
    xp("xp/menu-group", include_bytes!("../assets/xp/menu-group.rgba")),
    xp("xp/menu-group-button", include_bytes!("../assets/xp/menu-group-button.rgba")),
    xp("xp/menu-group-separator", include_bytes!("../assets/xp/menu-group-separator.rgba")),
    // 16x16: XP's folder picture (shell32 20) as XP laid it on a fold-out's row, cut from the XP
    // Reference PC's foldout-plain-allprograms: each pixel XP's PREMULTIPLIED colour (the capture
    // less white's share) with the icon file's own alpha.
    xp("xp/menu-group-folder", include_bytes!("../assets/xp/menu-group-folder.rgba")),
    // 5x21: Windows' drop shadow right of and below a fold-out, each pixel's share of black
    // (premultiplied black), measured on the XP Reference PC's allprograms-first against start-open:
    // the right shadow's first 5 rows, its row further down, the corner's 5 rows, the bottom shadow's
    // first 5 columns (a row each), its rows further right (first column).
    xp("xp/menu-cascade-shadow", include_bytes!("../assets/xp/menu-cascade-shadow.rgba")),
    // The window frame (Luna), every Bevel95 window under the XP style (XP folder windows; `core::luna`):
    // luna.msstyles' bitmaps as stored, brought in by `private/probes/xp-folders/to-art.ps1`.
    // 66x58: FrameCaption, active then inactive (29 rows each; margins 28, 35, 9, 17; magenta: the
    // rounded top corners). 66x58: FrameMaximized, the same.
    xp("xp/luna-frame-caption", include_bytes!("../assets/xp/luna-frame-caption.rgba")),
    xp("xp/luna-frame-maximized", include_bytes!("../assets/xp/luna-frame-maximized.rgba")),
    // 5x62: FrameLeft and FrameRight (2 states of 31; margins 2, 2). 49x10: FrameBottom (2 of 5;
    // margins 5, 5, 2, 2).
    xp("xp/luna-frame-left", include_bytes!("../assets/xp/luna-frame-left.rgba")),
    xp("xp/luna-frame-right", include_bytes!("../assets/xp/luna-frame-right.rgba")),
    xp("xp/luna-frame-bottom", include_bytes!("../assets/xp/luna-frame-bottom.rgba")),
    // 21x168: CaptionButton and CloseButton, 8 states of 21 (normal, hot, pressed, disabled, then
    // the same four inactive; alpha).
    xp("xp/luna-caption-button", include_bytes!("../assets/xp/luna-caption-button.rgba")),
    xp("xp/luna-close-button", include_bytes!("../assets/xp/luna-close-button.rgba")),
    // 13x104: the 13-pixel glyphs (96 DPI's), 8 states of 13 (magenta or alpha).
    xp("xp/luna-glyph-minimize", include_bytes!("../assets/xp/luna-glyph-minimize.rgba")),
    xp("xp/luna-glyph-maximize", include_bytes!("../assets/xp/luna-glyph-maximize.rgba")),
    xp("xp/luna-glyph-restore", include_bytes!("../assets/xp/luna-glyph-restore.rgba")),
    xp("xp/luna-glyph-close", include_bytes!("../assets/xp/luna-glyph-close.rgba")),
    xp("xp/luna-glyph-help", include_bytes!("../assets/xp/luna-glyph-help.rgba")),
    // The kit's Luna skin (`core::luna_controls`, 2026-12-02): luna.msstyles' control bitmaps as
    // stored, brought in by `private/probes/xp-programs/controls-to-art.ps1` (magenta made see-through).
    // 20x115 Button (5 states of 23: normal, hot, pressed, disabled, defaulted; margins 8, 8, 9, 9,
    // alpha); 13x156 CheckBox13 (12 of 13); 13x104 RadioButton13 (8 of 13); 22x20 GroupBox (margins
    // 4, tiled); 15x64 ComboButton (4 of 16, margins 3) and 10x28 its glyph (4 of 7); 48x48
    // TabPaneEdge; 10x600 TabBackground (the page's body, stretched); 15x64 SpinButtonBackgroundUp and
    // Down (4 of 16), 7x24 their glyphs (4 of 6).
    xp("xp/luna-push-button", include_bytes!("../assets/xp/luna-push-button.rgba")),
    xp("xp/luna-check-box", include_bytes!("../assets/xp/luna-check-box.rgba")),
    xp("xp/luna-radio-button", include_bytes!("../assets/xp/luna-radio-button.rgba")),
    xp("xp/luna-group-box", include_bytes!("../assets/xp/luna-group-box.rgba")),
    xp("xp/luna-combo-button", include_bytes!("../assets/xp/luna-combo-button.rgba")),
    xp("xp/luna-combo-glyph", include_bytes!("../assets/xp/luna-combo-glyph.rgba")),
    xp("xp/luna-tab-pane", include_bytes!("../assets/xp/luna-tab-pane.rgba")),
    xp("xp/luna-tab-body", include_bytes!("../assets/xp/luna-tab-body.rgba")),
    xp("xp/luna-spin-up", include_bytes!("../assets/xp/luna-spin-up.rgba")),
    xp("xp/luna-spin-down", include_bytes!("../assets/xp/luna-spin-down.rgba")),
    xp("xp/luna-spin-up-glyph", include_bytes!("../assets/xp/luna-spin-up-glyph.rgba")),
    xp("xp/luna-spin-down-glyph", include_bytes!("../assets/xp/luna-spin-down-glyph.rgba")),
    // XP's Solitaire: cards.dll's twelve new backs 54..65 (71x96, 24-bit photographs, magenta FF00FF
    // corners), raw RGB one after the other; brought in by `private/probes/xp-programs/backs-to-art.ps1`.
    xp("solitaire/xp-backs", include_bytes!("../assets/xp/solitaire-backs.rgb")),
    // XP's folder window: the rebar (`core::folder::xp_bar`), brought in by
    // `private/probes/xp-folders/to-art-folder.ps1` (each file the part's states stacked).
    // 320x13: Rebar's ToolbarBackground (margins 0, 0, 0, 4, stretched over the whole rebar).
    xp("xp/folder-rebar", include_bytes!("../assets/xp/folder-rebar.rgba")),
    // Toolbar.Button 20x138, ToolbarButtonsSplit 24x138, ToolbarButtonsSplitDropdown 11x138: 6
    // states of 23 (normal, hot, pressed, disabled, checked, hot and checked; magenta see-through).
    xp("xp/folder-button", include_bytes!("../assets/xp/folder-button.rgba")),
    xp("xp/folder-split", include_bytes!("../assets/xp/folder-split.rgba")),
    xp("xp/folder-split-dropdown", include_bytes!("../assets/xp/folder-split-dropdown.rgba")),
    // 5x18: the split button's arrow, 6 states of 3.
    xp("xp/folder-split-glyph", include_bytes!("../assets/xp/folder-split-glyph.rgba")),
    // 24x288: shell32's Standard Buttons pictures at 24 (bitmap 214, then 215 under the pointer):
    // Back, Forward, Up, Search, Folders, Views, normal then hot.
    xp("xp/folder-tools", include_bytes!("../assets/xp/folder-tools.rgba")),
    // 20x40: Go's arrow (shell32 230, then 231 under the pointer).
    xp("xp/folder-go", include_bytes!("../assets/xp/folder-go.rgba")),
    // 22x22: the flag at the menu band's end (shell32 240, its first frame).
    xp("xp/folder-throbber", include_bytes!("../assets/xp/folder-throbber.rgba")),
    // ComboButton 15x64 (4 states of 16: normal, hot, pressed, disabled; margins 3) and its glyph
    // 10x28 (4 of 7).
    xp("xp/folder-combo-button", include_bytes!("../assets/xp/folder-combo-button.rgba")),
    xp("xp/folder-combo-glyph", include_bytes!("../assets/xp/folder-combo-glyph.rgba")),
    // Details' header: ListViewHeader's item 18x54 (normal, hot, pressed; margins 8, 8, 3, 4; red
    // see-through) and the background right of the last column 1x17 (margins 0, 0, 0, 3).
    xp("xp/folder-header-item", include_bytes!("../assets/xp/folder-header-item.rgba")),
    xp("xp/folder-header-back", include_bytes!("../assets/xp/folder-header-back.rgba")),
    // Luna's scroll bar (`core::luna_scroll`; from `private/probes/xp-assets/parts`): the arrow
    // buttons 17x272 (up, down, left, right, each normal, hot, pressed, disabled), their glyphs 9x144,
    // the thumbs 15x88 (down) and 22x60 (across), their grippers 8x32 each, the tracks 17x68 each.
    xp("xp/scroll-arrows", include_bytes!("../assets/xp/scroll-arrows.rgba")),
    xp("xp/scroll-glyphs", include_bytes!("../assets/xp/scroll-glyphs.rgba")),
    xp("xp/scroll-thumb-v", include_bytes!("../assets/xp/scroll-thumb-v.rgba")),
    xp("xp/scroll-thumb-h", include_bytes!("../assets/xp/scroll-thumb-h.rgba")),
    xp("xp/scroll-gripper-v", include_bytes!("../assets/xp/scroll-gripper-v.rgba")),
    xp("xp/scroll-gripper-h", include_bytes!("../assets/xp/scroll-gripper-h.rgba")),
    xp("xp/scroll-track-v", include_bytes!("../assets/xp/scroll-track-v.rgba")),
    xp("xp/scroll-track-h", include_bytes!("../assets/xp/scroll-track-h.rgba")),
    // 18x90: Tab.TopTabItem (TABITEMTOP), 5 states of 18 (normal, hot, selected, disabled, focused;
    // margins 6, 6, 6, 6): the XP folder window's tabs (`core::folder::tabs`).
    xp("xp/tab-item", include_bytes!("../assets/xp/tab-item.rgba")),
    // The folder window's status bar (`core::folder::xp_files`, fourth round): StatusBackground 68x15
    // (margins 50, 17, 5, 9; tiled), StatusPane 3x15 (the divider; its outer column and two rows at
    // each end see-through; margins 0, 0, 2, 2; tiled), and the bar's right end 17x23 with the size
    // grip as the owner's XP drew it (cut from the capture folder-test-icons-statusbar: comctl32 draws
    // the grip in code).
    xp("xp/status-back", include_bytes!("../assets/xp/status-back.rgba")),
    xp("xp/status-pane", include_bytes!("../assets/xp/status-pane.rgba")),
    xp("xp/status-corner", include_bytes!("../assets/xp/status-corner.rgba")),
    // XP's Display Properties, Desktop tab (`core::display::form`, XP's own page; 2026-12-02): cut from
    // the owner's XP capture `winxp-truecolor-display-desktop` (the window alone, private/probes/
    // xp-display/cut-art.ps1). The monitor control 188x174 as XP drew it on the page (its screen
    // 152x112 at 17,22 see-through: Bevel95 draws the preview there; XP's shell32 holds no such
    // picture, the theme draws it); the Background list's 16x16 pictures: (None), a JPEG file, a
    // bitmap, a bitmap selected.
    xp("xp/display-monitor", include_bytes!("../assets/xp/display-monitor.rgba")),
    // 314x200 each: XP's Turn off computer and Log Off Windows as the owner's XP drew them (its own
    // window, no Luna frame: the blue bands, the title, the flag, the three or two pictures with their
    // labels, Cancel), cut whole from the captures `winxp-truecolor-turnoff-window` and
    // `-logoff-window` at (244, 134) (private/probes/xp-dialogs/cut.ps1; core/tests/xp_dialogs.rs).
    xp("xp/turn-off-window", include_bytes!("../assets/xp/turn-off-window.rgba")),
    xp("xp/log-off-window", include_bytes!("../assets/xp/log-off-window.rgba")),
    // 32x33: XP's Run picture as its Run box drew it (shell32's 32x32 icon one row taller, on the
    // dialog's face), from `winxp-truecolor-ctl-run` (the window's 14, 47).
    xp("xp/run-dialog-picture", include_bytes!("../assets/xp/run-dialog-picture.rgba")),
    xp("xp/display-none", include_bytes!("../assets/xp/display-none.rgba")),
    xp("xp/display-jpeg", include_bytes!("../assets/xp/display-jpeg.rgba")),
    xp("xp/display-bitmap", include_bytes!("../assets/xp/display-bitmap.rgba")),
    xp("xp/display-bitmap-sel", include_bytes!("../assets/xp/display-bitmap-sel.rgba")),
    // XP's message box icons, 32x32 RGBA (user32.dll 103, 101, 102, 104 of the owner's XP;
    // private/probes/xp-programs/msgbox-icons-to-art.ps1): every question and message Bevel95 shows
    // under the XP style (`core::luna_controls::message_icon`).
    xp("xp/msgbox-error", include_bytes!("../assets/xp/msgbox-error.rgba")),
    xp("xp/msgbox-warning", include_bytes!("../assets/xp/msgbox-warning.rgba")),
    xp("xp/msgbox-question", include_bytes!("../assets/xp/msgbox-question.rgba")),
    xp("xp/msgbox-information", include_bytes!("../assets/xp/msgbox-information.rgba")),
    // 32x32: the picture of XP's question before a delete for good (shell32.dll 161 of XP SP3, its
    // 8-bit image), its light gray (C0C0C0) see-through: XP loads it with that gray made the
    // dialog's face (measured on XP SP3's Confirm File Delete, 2026-12-08).
    xp("xp/confirm-delete-for-good", include_bytes!("../assets/xp/confirm-delete-for-good.rgba")),
    // The XP folder window's task pane (`core::folder::xp_tasks`; not luna's: XP SP3 draws it with
    // shellstyle.dll). 186x21: bitmap 112, a box's header (white to C6D3F7, the rounded top corners
    // see-through). 21x92: bitmaps 100 to 103, the round button, 4 states of 23 (collapse, its hot,
    // expand, its hot).
    xp("xp/taskpane-header", include_bytes!("../assets/xp/taskpane-header.rgba")),
    xp("xp/taskpane-button", include_bytes!("../assets/xp/taskpane-button.rgba")),
    // The task pane's 16-pixel link pictures (shell32 1007, 271, 319, 244, 267, 242, 241, 243, 265,
    // 17, 240, 35: the survey's `m-icons.txt`).
    xp("xp4/icon/task-system-information-16", include_bytes!("../assets/xp4/icons/task-system-information-16.rgba")),
    xp("xp4/icon/task-add-remove-16", include_bytes!("../assets/xp4/icons/task-add-remove-16.rgba")),
    xp("xp4/icon/task-new-folder-16", include_bytes!("../assets/xp4/icons/task-new-folder-16.rgba")),
    xp("xp4/icon/task-publish-16", include_bytes!("../assets/xp4/icons/task-publish-16.rgba")),
    xp("xp4/icon/task-share-16", include_bytes!("../assets/xp4/icons/task-share-16.rgba")),
    xp("xp4/icon/task-rename-16", include_bytes!("../assets/xp4/icons/task-rename-16.rgba")),
    xp("xp4/icon/task-move-16", include_bytes!("../assets/xp4/icons/task-move-16.rgba")),
    xp("xp4/icon/task-copy-16", include_bytes!("../assets/xp4/icons/task-copy-16.rgba")),
    xp("xp4/icon/task-e-mail-16", include_bytes!("../assets/xp4/icons/task-e-mail-16.rgba")),
    xp("xp4/icon/task-print-16", include_bytes!("../assets/xp4/icons/task-print-16.rgba")),
    xp("xp4/icon/task-delete-16", include_bytes!("../assets/xp4/icons/task-delete-16.rgba")),
    xp("xp4/icon/task-desktop-16", include_bytes!("../assets/xp4/icons/task-desktop-16.rgba")),
    // The Recycle Bin's Restore links (shell32 255, read off XP SP3's shell32.dll, 2026-12-07; its
    // Empty the Recycle Bin is shell32 32, `recycle-bin-empty-16`).
    xp("xp4/icon/task-restore-16", include_bytes!("../assets/xp4/icons/task-restore-16.rgba")),
    // The XP folder window's Folders tree (third round, step 2): luna's TreeView glyph (9x18: plus,
    // then minus, 9x9 each; luna.msstyles' 96-DPI bitmap); XP's open folder (shell32 5, a selected
    // folder in the tree) and the Desktop (shell32 35; its 16 is `task-desktop-16`).
    xp("xp/tree-glyph", include_bytes!("../assets/xp/tree-glyph.rgba")),
    xp("xp4/icon/folder-open-16", include_bytes!("../assets/xp4/icons/folder-open-16.rgba")),
    xp("xp4/icon/folder-open-32", include_bytes!("../assets/xp4/icons/folder-open-32.rgba")),
    xp("xp4/icon/folder-open-48", include_bytes!("../assets/xp4/icons/folder-open-48.rgba")),
    xp("xp4/icon/desktop-32", include_bytes!("../assets/xp4/icons/desktop-32.rgba")),
    xp("xp4/icon/desktop-48", include_bytes!("../assets/xp4/icons/desktop-48.rgba")),
    // Third round, step 3: the other drives (shell32 8 removable, 10 network, 6 the 5.25-inch floppy:
    // 8-bit only), Printers and Faxes (shell32 138) and XP's shortcut arrow (shell32 30: 4-bit only,
    // 16 and 32).
    xp("xp4/icon/drive-removable-16", include_bytes!("../assets/xp4/icons/drive-removable-16.rgba")),
    xp("xp4/icon/drive-removable-32", include_bytes!("../assets/xp4/icons/drive-removable-32.rgba")),
    xp("xp4/icon/drive-removable-48", include_bytes!("../assets/xp4/icons/drive-removable-48.rgba")),
    xp("xp4/icon/drive-network-16", include_bytes!("../assets/xp4/icons/drive-network-16.rgba")),
    xp("xp4/icon/drive-network-32", include_bytes!("../assets/xp4/icons/drive-network-32.rgba")),
    xp("xp4/icon/drive-network-48", include_bytes!("../assets/xp4/icons/drive-network-48.rgba")),
    // A network connection (2027-01-02): the two computers (netshell.dll 1918) with the picture of
    // the medium over them, as XP puts them together: local area (1903), dial-up (1902).
    xp("xp4/icon/connection-lan-16", include_bytes!("../assets/xp4/icons/connection-lan-16.rgba")),
    xp("xp4/icon/connection-lan-32", include_bytes!("../assets/xp4/icons/connection-lan-32.rgba")),
    xp("xp4/icon/connection-lan-48", include_bytes!("../assets/xp4/icons/connection-lan-48.rgba")),
    xp("xp4/icon/connection-dial-up-16", include_bytes!("../assets/xp4/icons/connection-dial-up-16.rgba")),
    xp("xp4/icon/connection-dial-up-32", include_bytes!("../assets/xp4/icons/connection-dial-up-32.rgba")),
    xp("xp4/icon/connection-dial-up-48", include_bytes!("../assets/xp4/icons/connection-dial-up-48.rgba")),
    xp("xp4/icon/drive-525-16", include_bytes!("../assets/xp4/icons/drive-525-16.rgba")),
    xp("xp4/icon/drive-525-32", include_bytes!("../assets/xp4/icons/drive-525-32.rgba")),
    xp("xp4/icon/drive-525-48", include_bytes!("../assets/xp4/icons/drive-525-48.rgba")),
    xp("xp4/icon/printers-16", include_bytes!("../assets/xp4/icons/printers-16.rgba")),
    xp("xp4/icon/printers-32", include_bytes!("../assets/xp4/icons/printers-32.rgba")),
    xp("xp4/icon/printers-48", include_bytes!("../assets/xp4/icons/printers-48.rgba")),
    xp("xp4/icon/shortcut-arrow-16", include_bytes!("../assets/xp4/icons/shortcut-arrow-16.rgba")),
    xp("xp4/icon/shortcut-arrow-32", include_bytes!("../assets/xp4/icons/shortcut-arrow-32.rgba")),
    // ---- XP upscaled above size 1 (brief 121): 4x masters, BEVEL95'S OWN ENLARGEMENTS of XP's
    // pictures, not Microsoft's. Each exactly 4 times its 1x Luna part, straight alpha, brought in
    // from the owner's kit by `tools/dev/xp-kit.ps1` (the private inventory names each one's
    // source: the owner's own upscales of their XP's pictures, pictures derived from them, stand-ins
    // until the owner's own, the flag and the normal task button redrawn by hand under the owner's
    // direction). Drawn by `core::xp4`, shrunk by area to the
    // size and laid by XP's theme rule with the margins times the size.
    xp("xp4/start-button-normal", include_bytes!("../assets/xp4/start-button-normal.rgba")),
    xp("xp4/start-button-hot", include_bytes!("../assets/xp4/start-button-hot.rgba")),
    xp("xp4/start-button-pressed", include_bytes!("../assets/xp4/start-button-pressed.rgba")),
    xp("xp4/start-word", include_bytes!("../assets/xp4/start-word.rgba")),
    xp("xp4/start-word-shadow", include_bytes!("../assets/xp4/start-word-shadow.rgba")),
    xp("xp4/start-flag", include_bytes!("../assets/xp4/start-flag.rgba")),
    xp("xp4/taskbar", include_bytes!("../assets/xp4/taskbar.rgba")),
    xp("xp4/task-button-normal", include_bytes!("../assets/xp4/task-button-normal.rgba")),
    xp("xp4/task-button-hot", include_bytes!("../assets/xp4/task-button-hot.rgba")),
    xp("xp4/task-button-in-front", include_bytes!("../assets/xp4/task-button-in-front.rgba")),
    xp("xp4/task-button-in-front-hot", include_bytes!("../assets/xp4/task-button-in-front-hot.rgba")),
    xp("xp4/task-button-flashing", include_bytes!("../assets/xp4/task-button-flashing.rgba")),
    xp("xp4/tray", include_bytes!("../assets/xp4/tray.rgba")),
    xp("xp4/menu-band", include_bytes!("../assets/xp4/menu-band.rgba")),
    xp("xp4/menu-user-frame", include_bytes!("../assets/xp4/menu-user-frame.rgba")),
    xp("xp4/menu-left", include_bytes!("../assets/xp4/menu-left.rgba")),
    xp("xp4/menu-right", include_bytes!("../assets/xp4/menu-right.rgba")),
    xp("xp4/menu-more", include_bytes!("../assets/xp4/menu-more.rgba")),
    xp("xp4/menu-more-arrow-normal", include_bytes!("../assets/xp4/menu-more-arrow-normal.rgba")),
    xp("xp4/menu-more-arrow-hot", include_bytes!("../assets/xp4/menu-more-arrow-hot.rgba")),
    xp("xp4/menu-logoff", include_bytes!("../assets/xp4/menu-logoff.rgba")),
    // (2026-12-08) Quick Launch's button (TaskBar::Toolbar.Button, under the icons and the "»"): one
    // strip of six 52x112 frames top to bottom in Luna's order (normal, under the pointer, pressed,
    // disabled, checked, checked under the pointer; the normal one see-through), 4 times the 13x168
    // of `xp/quick-button`.
    xp("xp4/quick-button", include_bytes!("../assets/xp4/quick-button.rgba")),
    // (2026-12-08) The notification area's round arrow, 76x80 each, 4 times a 19x20 frame of
    // `xp/tray-chevron`: closed (pointing left) and open, normal, under the pointer, pressed.
    xp("xp4/tray-chevron-closed-normal", include_bytes!("../assets/xp4/tray-chevron-closed-normal.rgba")),
    xp("xp4/tray-chevron-closed-hot", include_bytes!("../assets/xp4/tray-chevron-closed-hot.rgba")),
    xp("xp4/tray-chevron-closed-pressed", include_bytes!("../assets/xp4/tray-chevron-closed-pressed.rgba")),
    xp("xp4/tray-chevron-open-normal", include_bytes!("../assets/xp4/tray-chevron-open-normal.rgba")),
    xp("xp4/tray-chevron-open-hot", include_bytes!("../assets/xp4/tray-chevron-open-hot.rgba")),
    xp("xp4/tray-chevron-open-pressed", include_bytes!("../assets/xp4/tray-chevron-open-pressed.rgba")),
    // Brief 122: the Start menu's icons from the owner's own XP files, every native size of each
    // (16, 24, 32, 48 square; the left column's and the All Programs menu's have no 24, the default
    // program no 48), with the icon's own alpha, as XP stores them: not 4x masters. Drawn by
    // `core::xp4` in the UPSCALED way at the final size (a native size untouched, else the next larger
    // shrunk by area). Brought in by `tools/dev/xp-kit.ps1`; each icon's file and id are in the
    // private art inventory.
    xp("xp4/icon/control-panel-16", include_bytes!("../assets/xp4/icons/control-panel-16.rgba")),
    xp("xp4/icon/control-panel-24", include_bytes!("../assets/xp4/icons/control-panel-24.rgba")),
    xp("xp4/icon/control-panel-32", include_bytes!("../assets/xp4/icons/control-panel-32.rgba")),
    xp("xp4/icon/control-panel-48", include_bytes!("../assets/xp4/icons/control-panel-48.rgba")),
    xp("xp4/icon/e-mail-16", include_bytes!("../assets/xp4/icons/e-mail-16.rgba")),
    xp("xp4/icon/e-mail-32", include_bytes!("../assets/xp4/icons/e-mail-32.rgba")),
    xp("xp4/icon/e-mail-48", include_bytes!("../assets/xp4/icons/e-mail-48.rgba")),
    xp("xp4/icon/files-and-settings-transfer-16", include_bytes!("../assets/xp4/icons/files-and-settings-transfer-16.rgba")),
    xp("xp4/icon/files-and-settings-transfer-32", include_bytes!("../assets/xp4/icons/files-and-settings-transfer-32.rgba")),
    xp("xp4/icon/files-and-settings-transfer-48", include_bytes!("../assets/xp4/icons/files-and-settings-transfer-48.rgba")),
    xp("xp4/icon/folder-programs-16", include_bytes!("../assets/xp4/icons/folder-programs-16.rgba")),
    xp("xp4/icon/folder-programs-32", include_bytes!("../assets/xp4/icons/folder-programs-32.rgba")),
    xp("xp4/icon/folder-programs-48", include_bytes!("../assets/xp4/icons/folder-programs-48.rgba")),
    xp("xp4/icon/help-and-support-16", include_bytes!("../assets/xp4/icons/help-and-support-16.rgba")),
    xp("xp4/icon/help-and-support-24", include_bytes!("../assets/xp4/icons/help-and-support-24.rgba")),
    xp("xp4/icon/help-and-support-32", include_bytes!("../assets/xp4/icons/help-and-support-32.rgba")),
    xp("xp4/icon/help-and-support-48", include_bytes!("../assets/xp4/icons/help-and-support-48.rgba")),
    xp("xp4/icon/internet-16", include_bytes!("../assets/xp4/icons/internet-16.rgba")),
    xp("xp4/icon/internet-32", include_bytes!("../assets/xp4/icons/internet-32.rgba")),
    xp("xp4/icon/internet-48", include_bytes!("../assets/xp4/icons/internet-48.rgba")),
    xp("xp4/icon/log-off-16", include_bytes!("../assets/xp4/icons/log-off-16.rgba")),
    xp("xp4/icon/log-off-24", include_bytes!("../assets/xp4/icons/log-off-24.rgba")),
    xp("xp4/icon/log-off-32", include_bytes!("../assets/xp4/icons/log-off-32.rgba")),
    xp("xp4/icon/log-off-48", include_bytes!("../assets/xp4/icons/log-off-48.rgba")),
    xp("xp4/icon/msn-16", include_bytes!("../assets/xp4/icons/msn-16.rgba")),
    xp("xp4/icon/msn-32", include_bytes!("../assets/xp4/icons/msn-32.rgba")),
    xp("xp4/icon/msn-48", include_bytes!("../assets/xp4/icons/msn-48.rgba")),
    xp("xp4/icon/my-computer-16", include_bytes!("../assets/xp4/icons/my-computer-16.rgba")),
    xp("xp4/icon/my-computer-24", include_bytes!("../assets/xp4/icons/my-computer-24.rgba")),
    xp("xp4/icon/my-computer-32", include_bytes!("../assets/xp4/icons/my-computer-32.rgba")),
    xp("xp4/icon/my-computer-48", include_bytes!("../assets/xp4/icons/my-computer-48.rgba")),
    xp("xp4/icon/my-documents-16", include_bytes!("../assets/xp4/icons/my-documents-16.rgba")),
    xp("xp4/icon/my-documents-24", include_bytes!("../assets/xp4/icons/my-documents-24.rgba")),
    xp("xp4/icon/my-documents-32", include_bytes!("../assets/xp4/icons/my-documents-32.rgba")),
    xp("xp4/icon/my-documents-48", include_bytes!("../assets/xp4/icons/my-documents-48.rgba")),
    xp("xp4/icon/my-music-16", include_bytes!("../assets/xp4/icons/my-music-16.rgba")),
    xp("xp4/icon/my-music-24", include_bytes!("../assets/xp4/icons/my-music-24.rgba")),
    xp("xp4/icon/my-music-32", include_bytes!("../assets/xp4/icons/my-music-32.rgba")),
    xp("xp4/icon/my-music-48", include_bytes!("../assets/xp4/icons/my-music-48.rgba")),
    xp("xp4/icon/my-pictures-16", include_bytes!("../assets/xp4/icons/my-pictures-16.rgba")),
    xp("xp4/icon/my-pictures-24", include_bytes!("../assets/xp4/icons/my-pictures-24.rgba")),
    xp("xp4/icon/my-pictures-32", include_bytes!("../assets/xp4/icons/my-pictures-32.rgba")),
    xp("xp4/icon/my-pictures-48", include_bytes!("../assets/xp4/icons/my-pictures-48.rgba")),
    xp("xp4/icon/my-recent-documents-16", include_bytes!("../assets/xp4/icons/my-recent-documents-16.rgba")),
    xp("xp4/icon/my-recent-documents-24", include_bytes!("../assets/xp4/icons/my-recent-documents-24.rgba")),
    xp("xp4/icon/my-recent-documents-32", include_bytes!("../assets/xp4/icons/my-recent-documents-32.rgba")),
    xp("xp4/icon/my-recent-documents-48", include_bytes!("../assets/xp4/icons/my-recent-documents-48.rgba")),
    xp("xp4/icon/printers-and-faxes-16", include_bytes!("../assets/xp4/icons/printers-and-faxes-16.rgba")),
    xp("xp4/icon/printers-and-faxes-24", include_bytes!("../assets/xp4/icons/printers-and-faxes-24.rgba")),
    xp("xp4/icon/printers-and-faxes-32", include_bytes!("../assets/xp4/icons/printers-and-faxes-32.rgba")),
    xp("xp4/icon/printers-and-faxes-48", include_bytes!("../assets/xp4/icons/printers-and-faxes-48.rgba")),
    xp("xp4/icon/program-default-16", include_bytes!("../assets/xp4/icons/program-default-16.rgba")),
    xp("xp4/icon/program-default-32", include_bytes!("../assets/xp4/icons/program-default-32.rgba")),
    xp("xp4/icon/run-16", include_bytes!("../assets/xp4/icons/run-16.rgba")),
    xp("xp4/icon/run-24", include_bytes!("../assets/xp4/icons/run-24.rgba")),
    xp("xp4/icon/run-32", include_bytes!("../assets/xp4/icons/run-32.rgba")),
    xp("xp4/icon/run-48", include_bytes!("../assets/xp4/icons/run-48.rgba")),
    xp("xp4/icon/search-16", include_bytes!("../assets/xp4/icons/search-16.rgba")),
    xp("xp4/icon/search-24", include_bytes!("../assets/xp4/icons/search-24.rgba")),
    xp("xp4/icon/search-32", include_bytes!("../assets/xp4/icons/search-32.rgba")),
    xp("xp4/icon/search-48", include_bytes!("../assets/xp4/icons/search-48.rgba")),
    xp("xp4/icon/set-program-access-16", include_bytes!("../assets/xp4/icons/set-program-access-16.rgba")),
    xp("xp4/icon/set-program-access-24", include_bytes!("../assets/xp4/icons/set-program-access-24.rgba")),
    xp("xp4/icon/set-program-access-32", include_bytes!("../assets/xp4/icons/set-program-access-32.rgba")),
    xp("xp4/icon/set-program-access-48", include_bytes!("../assets/xp4/icons/set-program-access-48.rgba")),
    xp("xp4/icon/tour-windows-xp-16", include_bytes!("../assets/xp4/icons/tour-windows-xp-16.rgba")),
    xp("xp4/icon/tour-windows-xp-32", include_bytes!("../assets/xp4/icons/tour-windows-xp-32.rgba")),
    xp("xp4/icon/tour-windows-xp-48", include_bytes!("../assets/xp4/icons/tour-windows-xp-48.rgba")),
    xp("xp4/icon/turn-off-16", include_bytes!("../assets/xp4/icons/turn-off-16.rgba")),
    xp("xp4/icon/turn-off-24", include_bytes!("../assets/xp4/icons/turn-off-24.rgba")),
    xp("xp4/icon/turn-off-32", include_bytes!("../assets/xp4/icons/turn-off-32.rgba")),
    xp("xp4/icon/turn-off-48", include_bytes!("../assets/xp4/icons/turn-off-48.rgba")),
    xp("xp4/icon/windows-media-player-16", include_bytes!("../assets/xp4/icons/windows-media-player-16.rgba")),
    xp("xp4/icon/windows-media-player-32", include_bytes!("../assets/xp4/icons/windows-media-player-32.rgba")),
    xp("xp4/icon/windows-media-player-48", include_bytes!("../assets/xp4/icons/windows-media-player-48.rgba")),
    xp("xp4/icon/windows-messenger-16", include_bytes!("../assets/xp4/icons/windows-messenger-16.rgba")),
    xp("xp4/icon/windows-messenger-32", include_bytes!("../assets/xp4/icons/windows-messenger-32.rgba")),
    xp("xp4/icon/windows-messenger-48", include_bytes!("../assets/xp4/icons/windows-messenger-48.rgba")),
    // XP's own notification-area pictures (2026-12-03), the 32-bit 16x16 images of the owner's XP files,
    // brought in by `private/probes/tray-pictures/to-art.ps1`: the speaker and muted (stobject.dll 230,
    // 231); a cable connection (netshell.dll 193 idle, 192 the back screen lit, 191 the front one, 190
    // both, 195 unplugged); a wireless one (xpsp2res.dll 1003 idle, 1006, 1005, 1007, 1004 not
    // connected). XP's battery pictures are 2000's own pixel for pixel (powercfg.cpl 200, stobject.dll
    // 200, batmeter.dll's strip: `private/probes/tray-pictures/compare2000.ps1`): none here.
    // XP's Paint (mspaint.exe 2, its 32-bit 16, 32 and 48; the same tool).
    xp("xp4/icon/paint-16", include_bytes!("../assets/xp4/icons/paint-16.rgba")),
    xp("xp4/icon/paint-32", include_bytes!("../assets/xp4/icons/paint-32.rgba")),
    xp("xp4/icon/paint-48", include_bytes!("../assets/xp4/icons/paint-48.rgba")),
    xp("xp4/icon/tray-speaker-16",include_bytes!("../assets/xp4/icons/tray-speaker-16.rgba")),
    xp("xp4/icon/tray-speaker-muted-16", include_bytes!("../assets/xp4/icons/tray-speaker-muted-16.rgba")),
    xp("xp4/icon/tray-net-idle-16", include_bytes!("../assets/xp4/icons/tray-net-idle-16.rgba")),
    xp("xp4/icon/tray-net-send-16", include_bytes!("../assets/xp4/icons/tray-net-send-16.rgba")),
    xp("xp4/icon/tray-net-receive-16", include_bytes!("../assets/xp4/icons/tray-net-receive-16.rgba")),
    xp("xp4/icon/tray-net-both-16", include_bytes!("../assets/xp4/icons/tray-net-both-16.rgba")),
    xp("xp4/icon/tray-net-off-16", include_bytes!("../assets/xp4/icons/tray-net-off-16.rgba")),
    xp("xp4/icon/tray-wifi-idle-16", include_bytes!("../assets/xp4/icons/tray-wifi-idle-16.rgba")),
    xp("xp4/icon/tray-wifi-send-16", include_bytes!("../assets/xp4/icons/tray-wifi-send-16.rgba")),
    xp("xp4/icon/tray-wifi-receive-16", include_bytes!("../assets/xp4/icons/tray-wifi-receive-16.rgba")),
    xp("xp4/icon/tray-wifi-both-16", include_bytes!("../assets/xp4/icons/tray-wifi-both-16.rgba")),
    xp("xp4/icon/tray-wifi-off-16", include_bytes!("../assets/xp4/icons/tray-wifi-off-16.rgba")),
    // The XP desktop (a first version, 2026-11-29; private/probes/xp-desktop/notes.md): its own
    // icons, the native 32-bit 32x32 and 48x48 images from the owner's XP files as above (My
    // Documents, My Computer and Internet Explorer are the Start menu's rows of the same files):
    // My Network Places shell32 18, Recycle Bin shell32 32 (empty) and 33 (full), a folder
    // shell32 4. Brought in by `tools/dev/xp-kit.ps1`.
    xp("xp4/icon/folder-32", include_bytes!("../assets/xp4/icons/folder-32.rgba")),
    xp("xp4/icon/folder-48", include_bytes!("../assets/xp4/icons/folder-48.rgba")),
    // Windows Explorer: explorer.exe's icon 101 (the folder and the magnifying glass), 16, 32, 48
    // (2026-11-30, Quick Search under XP's style). Brought in by `tools/dev/xp-kit.ps1`.
    xp("xp4/icon/windows-explorer-16", include_bytes!("../assets/xp4/icons/windows-explorer-16.rgba")),
    xp("xp4/icon/windows-explorer-32", include_bytes!("../assets/xp4/icons/windows-explorer-32.rgba")),
    xp("xp4/icon/windows-explorer-48", include_bytes!("../assets/xp4/icons/windows-explorer-48.rgba")),
    // Show Desktop on XP's Quick Launch: explorer.exe's icon 103 (XP's Show Desktop.scf names
    // explorer.exe,3), its 32-bit 16, 32, 48; `core/tests/xp_pc.rs`, `cut_xp_quick_launch`.
    xp("xp4/icon/show-desktop-16", include_bytes!("../assets/xp4/icons/show-desktop-16.rgba")),
    xp("xp4/icon/show-desktop-32", include_bytes!("../assets/xp4/icons/show-desktop-32.rgba")),
    xp("xp4/icon/show-desktop-48", include_bytes!("../assets/xp4/icons/show-desktop-48.rgba")),
    // XP's own program icons for Bevel95's own programs under the XP style (2026-12-02): Calculator,
    // Minesweeper and Solitaire from XP's calc.exe, winmine.exe and sol.exe (the survey's cuts
    // `41-icon-*`, the 32-bit images), Notepad notepad.exe 2; 16, 32, 48. Brought in by
    // `private/probes/xp-programs/icons-to-art.ps1`.
    xp("xp4/icon/calculator-16", include_bytes!("../assets/xp4/icons/calculator-16.rgba")),
    xp("xp4/icon/calculator-32", include_bytes!("../assets/xp4/icons/calculator-32.rgba")),
    xp("xp4/icon/calculator-48", include_bytes!("../assets/xp4/icons/calculator-48.rgba")),
    xp("xp4/icon/minesweeper-16", include_bytes!("../assets/xp4/icons/minesweeper-16.rgba")),
    xp("xp4/icon/minesweeper-32", include_bytes!("../assets/xp4/icons/minesweeper-32.rgba")),
    xp("xp4/icon/minesweeper-48", include_bytes!("../assets/xp4/icons/minesweeper-48.rgba")),
    xp("xp4/icon/solitaire-16", include_bytes!("../assets/xp4/icons/solitaire-16.rgba")),
    xp("xp4/icon/solitaire-32", include_bytes!("../assets/xp4/icons/solitaire-32.rgba")),
    xp("xp4/icon/solitaire-48", include_bytes!("../assets/xp4/icons/solitaire-48.rgba")),
    xp("xp4/icon/notepad-16", include_bytes!("../assets/xp4/icons/notepad-16.rgba")),
    xp("xp4/icon/notepad-32", include_bytes!("../assets/xp4/icons/notepad-32.rgba")),
    xp("xp4/icon/notepad-48", include_bytes!("../assets/xp4/icons/notepad-48.rgba")),
    xp("xp4/icon/my-network-places-32", include_bytes!("../assets/xp4/icons/my-network-places-32.rgba")),
    xp("xp4/icon/my-network-places-48", include_bytes!("../assets/xp4/icons/my-network-places-48.rgba")),
    xp("xp4/icon/recycle-bin-empty-32", include_bytes!("../assets/xp4/icons/recycle-bin-empty-32.rgba")),
    xp("xp4/icon/recycle-bin-empty-48", include_bytes!("../assets/xp4/icons/recycle-bin-empty-48.rgba")),
    xp("xp4/icon/recycle-bin-full-32", include_bytes!("../assets/xp4/icons/recycle-bin-full-32.rgba")),
    xp("xp4/icon/recycle-bin-full-48", include_bytes!("../assets/xp4/icons/recycle-bin-full-48.rgba")),
    // XP's folder window (`core::xp_icons`): the file area's own icons, each the native 32-bit image
    // of the owner's XP file (shell32 1, a file of no known kind, has only 8-bit images): folder 4,
    // My Network Places 18, Recycle Bin 32 and 33 at 16; floppy 7, hard disk 9, CD 12, a text file
    // 152, no known kind 1, a program (user32 100) at 16, 32 and 48. Brought in by
    // `private/probes/xp-folders/to-art-folder.ps1`.
    xp("xp4/icon/folder-16", include_bytes!("../assets/xp4/icons/folder-16.rgba")),
    xp("xp4/icon/my-network-places-16", include_bytes!("../assets/xp4/icons/my-network-places-16.rgba")),
    xp("xp4/icon/recycle-bin-empty-16", include_bytes!("../assets/xp4/icons/recycle-bin-empty-16.rgba")),
    xp("xp4/icon/recycle-bin-full-16", include_bytes!("../assets/xp4/icons/recycle-bin-full-16.rgba")),
    xp("xp4/icon/drive-floppy-16", include_bytes!("../assets/xp4/icons/drive-floppy-16.rgba")),
    xp("xp4/icon/drive-floppy-32", include_bytes!("../assets/xp4/icons/drive-floppy-32.rgba")),
    xp("xp4/icon/drive-floppy-48", include_bytes!("../assets/xp4/icons/drive-floppy-48.rgba")),
    xp("xp4/icon/drive-fixed-16", include_bytes!("../assets/xp4/icons/drive-fixed-16.rgba")),
    xp("xp4/icon/drive-fixed-32", include_bytes!("../assets/xp4/icons/drive-fixed-32.rgba")),
    xp("xp4/icon/drive-fixed-48", include_bytes!("../assets/xp4/icons/drive-fixed-48.rgba")),
    xp("xp4/icon/drive-cd-16", include_bytes!("../assets/xp4/icons/drive-cd-16.rgba")),
    xp("xp4/icon/drive-cd-32", include_bytes!("../assets/xp4/icons/drive-cd-32.rgba")),
    xp("xp4/icon/drive-cd-48", include_bytes!("../assets/xp4/icons/drive-cd-48.rgba")),
    xp("xp4/icon/file-text-16", include_bytes!("../assets/xp4/icons/file-text-16.rgba")),
    xp("xp4/icon/file-text-32", include_bytes!("../assets/xp4/icons/file-text-32.rgba")),
    xp("xp4/icon/file-text-48", include_bytes!("../assets/xp4/icons/file-text-48.rgba")),
    xp("xp4/icon/file-unknown-16", include_bytes!("../assets/xp4/icons/file-unknown-16.rgba")),
    xp("xp4/icon/file-unknown-32", include_bytes!("../assets/xp4/icons/file-unknown-32.rgba")),
    xp("xp4/icon/file-unknown-48", include_bytes!("../assets/xp4/icons/file-unknown-48.rgba")),
    xp("xp4/icon/file-program-16", include_bytes!("../assets/xp4/icons/file-program-16.rgba")),
    xp("xp4/icon/file-program-32", include_bytes!("../assets/xp4/icons/file-program-32.rgba")),
    xp("xp4/icon/file-program-48", include_bytes!("../assets/xp4/icons/file-program-48.rgba")),
    // Bliss, XP's wallpaper: the disc's own file as it is (I386\BLISS.JP_ expanded, 51,127 bytes,
    // 800x600 baseline JPEG). Decoded by `core::jpeg` it equals the installed Bliss.bmp in every
    // pixel (Setup converted this file to that BMP), so the program carries 51 KB, not 1.44 MB.
    xp("xp/bliss", include_bytes!("../assets/xp/bliss.jpg")),
    // ---- BEVEL95'S OWN (the owner's), not Microsoft's file: the owner's own enlargement and crop of
    // Bliss (2026-11-30), 3840x2160 baseline JPEG, the XP desktop's larger master (`xp_desktop::ground`:
    // used above 800x600 with `xp_drawn = upscaled`).
    xp("xp/bliss-4k", include_bytes!("../assets/xp/bliss-4k.jpg")),
];
