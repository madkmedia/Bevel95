//! Mouse Properties. MAIN.CPL's bitmap 100, icons and AVI 100.
//! Four-bit indices, top to bottom, high nibble first. The cyan index
//! marks transparency. Only Files and Folders has its own palette.

use crate::Depth::TrueColor;
use crate::Look::{Win95, Win98, Win2000, WinXp};
use crate::{Art, EVERY_LOOK, Entry};

macro_rules! picture {
    ($what:literal, $looks:expr, $file:literal) => {
        Entry {
            what: concat!("mouse/", $what),
            looks: $looks,
            depth: TrueColor,
            art: Art::Bytes(include_bytes!(concat!("../assets/mouse/", $file, ".i4"))),
        }
    };
}

pub(crate) const ENTRIES: &[Entry] = &[
    // Only 95 has the thin navy line through the mouse.
    picture!("buttons", &[Win95], "buttons95"),
    picture!("buttons", &[Win98, Win2000, WinXp], "buttons"),
    // Still frames from each system. The angle of the crank varies as the box winds up.
    picture!("closed", &[Win95], "test95"),
    picture!("closed", &[Win98], "test98"),
    picture!("closed", &[Win2000], "test2000"),
    picture!("open", &[Win95, Win98], "jack"),
    picture!("open", &[Win2000], "jack2000"),
    picture!("speed", EVERY_LOOK, "speed"),
    picture!("trails", &[Win95, Win98, WinXp], "trails"),
    picture!("snap", &[Win2000], "snap"),
    picture!("files", &[Win2000], "files"),
    picture!("files16", &[Win2000], "files16"),
    picture!("closed", &[WinXp], "xp-closed"),
    picture!("open", &[WinXp], "xp-open"),
    picture!("speed", &[WinXp], "xp-speed"),
    picture!("snap", &[WinXp], "xp-snap"),
    picture!("hide", &[WinXp], "xp-hide"),
    picture!("locate", &[WinXp], "xp-locate"),
    Entry {
        what: "mouse/thumb",
        looks: &[WinXp],
        depth: TrueColor,
        art: Art::Bytes(include_bytes!("../assets/mouse/xp-thumb.rgba")),
    },
    Entry {
        what: "mouse/track",
        looks: &[WinXp],
        depth: TrueColor,
        art: Art::Bytes(include_bytes!("../assets/mouse/xp-track.rgba")),
    },
    Entry {
        what: "mouse/files-palette",
        looks: &[Win2000],
        depth: TrueColor,
        art: Art::Colors(&[0x040404, 0x4d4d4d, 0x555555, 0x868686, 0xa50021, 0xc0c0c0, 0xcccccc, 0xff0000, 0xffffff]),
    },
];
