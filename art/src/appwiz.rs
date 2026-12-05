//! Add/Remove Programs' pictures (used by `core::appwiz`): the applet's own small picture, the Install
//! and Uninstall pictures of 95's and 98's Install/Uninstall page, and the Startup Disk page's.
//!
//! Read out of the Reference PCs' own files, pixel for pixel as stored (`tools/dev/icons.ps1`;
//! `private/probes/appwiz`): APPWIZ.CPL's icons 1500 (16x16), 1502 and 1503 (32x32, 4 bits), identical
//! in 95's, 98's and 2000's files; SETUPX.DLL's icon 105 (95's and 98's alike).

use crate::{Art, Depth, Entry, Look, Rows};

#[rustfmt::skip]
const APPWIZ_SMALL: Rows = Rows {
    w: 16,
    h: 16,
    palette: &[(b'a', 0x808080), (b'b', 0x000000), (b'c', 0x000080), (b'd', 0xC0C0C0), (b'e', 0xFF0000), (b'f', 0xFFFFFF), (b'g', 0x00FF00), (b'h', 0x008000), (b'i', 0xFF00FF), (b'j', 0xFFFF00)],
    rows: &[
        "aaaaaaaaaaab....",
        "accccccccccb....",
        "accccccccccb....",
        "adddeddddddb....",
        "afffefffffdb....",
        "afeefeeaaaaaaaab",
        "affeeccccccccccb",
        "afefeccccccccccb",
        "afffaddddddddddb",
        "adddafffffffffdb",
        "bbbbafghhffiifdb",
        "....afhjhfejefdb",
        "....affhhffeefdb",
        "....afffffffffdb",
        "....addddddddddb",
        "....bbbbbbbbbbbb",
    ],
};

#[rustfmt::skip]
const APPWIZ_INSTALL: Rows = Rows {
    w: 32,
    h: 32,
    palette: &[(b'a', 0x808080), (b'b', 0xC0C0C0), (b'c', 0xFFFFFF), (b'd', 0x000000), (b'e', 0x0000FF), (b'f', 0x00FFFF), (b'g', 0x000080), (b'h', 0xFFFF00)],
    rows: &[
        "...........aaaaaaaaaaaaaaaa.....",
        "..........abbbbbbbbbbbbbbcad....",
        ".........acccccccccccccccaad....",
        "........acbbbbbbbbbbbbbbbaad....",
        "........acaaaaaaaaaaaaacbaad....",
        "........acadddddddddddacbaad....",
        "........acadeeeeeeeeeeacbaad....",
        "........acadefeeeeeeeeacbaad....",
        "........acadefeeeeeeeeacbaad....",
        "........acadeeeeeeeeeeacbaad....",
        "....ad..acadeeeeeeeeeeacbaad....",
        "...acd..aaaaaeeeeeeeeeacbaad....",
        "..acbd.accccbdgeeeeeeeacbaad....",
        ".acbabdaccccbddaaaaaaaacbaad....",
        "acbabbbdaaaaadbbccccccccbaadaaa.",
        "ababbbaabcccddaabbbbbbbbbadaabad",
        "aabaaaaabbcdgdddddddddddddaabaad",
        ".aacccccdbdggdaaaaaaaaaaaaabaaad",
        "..acccccddgggdbbcccccccccccaaaad",
        "..geeeeedggggdaabbbbbbbbbbbaaaad",
        "..geeeeeggggadaaddddddddddbaaaad",
        "..geeeeegggbadaabdabcbaadabaaad.",
        "..geeeeeggbbadaadaaaaaadaaaaad..",
        "..geeeeegbbbadadhchchchaaaaad...",
        "..acccccabbbaddddddddddddddd....",
        "..acccccabbbad..................",
        "..acccccabbbad..................",
        "..acccccabbad.......aaaaaaaaad..",
        "..acccccabad.......achchchchd...",
        "..acccccaad.......abbbaabbad....",
        "..abbbbbad.......abbbacbaad.....",
        "..ddddddd.......dddddddddd......",
    ],
};

#[rustfmt::skip]
const APPWIZ_UNINSTALL: Rows = Rows {
    w: 32,
    h: 32,
    palette: &[(b'a', 0x808080), (b'b', 0x000080), (b'c', 0xFFFFFF), (b'd', 0xC0C0C0), (b'e', 0x000000), (b'f', 0x0000FF), (b'g', 0x008000)],
    rows: &[
        "....aaaaaaaaaaaaaaaaaaaa........",
        "....abbbbbbbbaaccccccccdaa......",
        "....abbbbbbbacdacccccccceeea....",
        "..aaaddddddacccdaccccceecccde...",
        ".accadcccdacccccdacceecfccccae..",
        ".acaadccdaccccccfdeeccfccfccae..",
        ".accddcdaccccccfccfccfccfcaade..",
        ".addccdaccccccfccfccfccfaaccde..",
        ".addddccddcccfccfccfcaaacccdae..",
        "..adddddccddfccfccfccaccccddde..",
        "..adddddddccddfccfccfaccdddcce..",
        "..adddddddddccddfccfcaddcccaae..",
        "..adddddddddddccdddddcccaaaaae..",
        "...addddddddggddcccccaaaaaaae...",
        "...addddddgggggdgddaaaaaaaaae...",
        "...addggggdddggggddaaaaaaaaae...",
        "...adddgggddddgggddaaaaaaaaae...",
        "....adggggdddggggddaaaaaaaae....",
        "....adggdgdddddddddaaaaaaaae....",
        "....adggddddddddgddaaaaaaaae....",
        "....adggddddgdddgddaaaaaaaae....",
        ".....adgdddggddagddaaaaaaae.....",
        ".....addgdgggggggddaaaaaaae.....",
        ".....adddddgggggdddaaaaaaae.....",
        ".....aaaddddgddddddaaaaaaae.....",
        "......eeaadddddddddaaaaaae......",
        "........eeaadddddddaaaaaae......",
        "..........eeaadddddaaaaaae......",
        "............eeaadddaaaaaae......",
        "..............eeaadaaaaee.......",
        "................eeaaaee.........",
        "..................eee...........",
    ],
};

#[rustfmt::skip]
const APPWIZ_STARTUP_DISK: Rows = Rows {
    w: 32,
    h: 32,
    palette: &[(b'a', 0x808080), (b'b', 0xFFFFFF), (b'c', 0x000000), (b'd', 0xC0C0C0), (b'e', 0xFF0000), (b'f', 0x008000), (b'g', 0x0000FF), (b'h', 0xFFFF00)],
    rows: &[
        ".aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.",
        "abbbbbbbbbbbbbbbbbbbbbbbbbbbbbac",
        "abdddbbbbbbbbbbbbbbbbbbbbbbccdac",
        "abdddbbbbbbbbbbbbccccbbbbbbccdac",
        "abdddbbbbbbbbbbccccccccbbbbdddac",
        "abdddbbbcbbbbbccceccfcccbbbdddac",
        "abdddbbbcbcbcccceeccffccbbbdddac",
        "abdddbbbbbcccccceeccffccbbbdddac",
        "abdddbbbebbbbbcceccccfccbbbdddac",
        "abdddbbbebebeeccccccccccbbbdddac",
        "abdddbbbbbeeeecccgcchcccbbbdddac",
        "abdddbbbgbbbbbccggcchhccbbbdddac",
        "abdddbbbgbgbggccggcchhccbbbdddac",
        "abdddbbbbbggggccgcccchccbbbdddac",
        "abdddbbbcbbbbbccccccccccbbbdddac",
        "abdddbbbcbcbcccccbbbbcccbbbdddac",
        "abdddbbbbbcccccbbbbbbbbcbbbdddac",
        "abddddbbbbbbbbbbbbbbbbbbbbddddac",
        "abddddddddddddddddddddddddddddac",
        "abddddddddddddddddddddddddddddac",
        "abddddddddddddddddddddddddddddac",
        "abddddddddaaaaaaaaaaaaaaaaddddac",
        "abdddddddaaaaaaaaaaaacddddbdddac",
        "abdddddddaaccccaaaaaacddddbdddac",
        "abdddddddaacaadaaaaaacddddbdddac",
        "abdddddddaacaadaaaaaacddddbdddac",
        "abdddddddaacaadaaaaaacddddbdddac",
        "abdddddddaacaadaaaaaacddddbdddac",
        "abdddddddaacdddaaaaaacddddbdddac",
        "abdddddddaaaaaaaaaaaacddddbdddac",
        "aaaaaaaaacccccccccccccaaaaaaaaac",
        ".ccccccccccccccccccccccccccccccc",
    ],
};

#[rustfmt::skip]
pub(crate) const ENTRIES: &[Entry] = &[
    Entry { what: "appwiz/small", looks: crate::EVERY_LOOK, depth: Depth::TrueColor, art: Art::Rows(&APPWIZ_SMALL) },
    Entry { what: "appwiz/install", looks: crate::EVERY_LOOK, depth: Depth::TrueColor, art: Art::Rows(&APPWIZ_INSTALL) },
    Entry { what: "appwiz/uninstall", looks: crate::EVERY_LOOK, depth: Depth::TrueColor, art: Art::Rows(&APPWIZ_UNINSTALL) },
    Entry { what: "appwiz/startup-disk", looks: &[Look::Win95, Look::Win98], depth: Depth::TrueColor, art: Art::Rows(&APPWIZ_STARTUP_DISK) },
];
