//! Each Windows' own default mouse pointers (what a fresh install shows with no pointer scheme
//! chosen), for the look's pointers over the whole screen while Bevel95 runs (`core::pointers`).
//! Cut by `core/tests/cut_pointers.rs` (`cut_system_pointers`) from the files of the project's own
//! Windows: 95's and 98's USER.EXE, 2000's and XP's user32.dll (their CURSOR resources: 32 x 32,
//! one bit), Windows 7's default scheme ("Windows Aero": `Cursors\aero_*`, 32 and 48 pixels with
//! alpha, in `assets/seven/pointer`) and its user32.dll for the two roles that scheme leaves to it
//! (the I-beam and the cross), and Windows 3.1's display driver VGA.DRV (2026-12-10). Where two
//! Windows had the same picture, mask and hot spot, the entry answers for both. The private list of
//! sources is `private/art-inventory.md`.
//!
//! Rows: `#` black, `o` white, `.` see-through, `~` the screen inverted, other letters the
//! palette's colors. Each picture is cut to the box of its visible pixels (Windows 2000's and later
//! user32 store theirs 10 pixels in from the corner of 32 x 32). `.../hot`: for each size the
//! file held (the smaller first), its width, height and hot spot, one byte each from the top:
//! 0xWWHH_XXYY. `.../steps`: an animation's steps, frame * 65536 + its time in 1/60 s.

use crate::Depth::TrueColor;
use crate::{Art, Entry, Look, Rows};

// arrow of Windows 95, Windows 98: USER.EXE, cursor group 100 (cursor 20); hot spot (0, 0) in the 11x19 cut of the 32-pixel picture.
#[rustfmt::skip]
const ARROW_WIN95: Rows = Rows { w: 11, h: 19, palette: &[], rows: &[
    "#..........",
    "##.........",
    "#o#........",
    "#oo#.......",
    "#ooo#......",
    "#oooo#.....",
    "#ooooo#....",
    "#oooooo#...",
    "#ooooooo#..",
    "#oooooooo#.",
    "#ooooo#####",
    "#oo#oo#....",
    "#o#.#oo#...",
    "##..#oo#...",
    "#....#oo#..",
    ".....#oo#..",
    "......#oo#.",
    "......#oo#.",
    ".......##..",
] };

// arrow of Windows 2000, Windows XP: user32.dll, cursor group 100 (cursor 18); hot spot (0, 0) in the 12x21 cut of the 32-pixel picture.
#[rustfmt::skip]
const ARROW_WIN2000: Rows = Rows { w: 12, h: 21, palette: &[], rows: &[
    "#...........",
    "##..........",
    "#o#.........",
    "#oo#........",
    "#ooo#.......",
    "#oooo#......",
    "#ooooo#.....",
    "#oooooo#....",
    "#ooooooo#...",
    "#oooooooo#..",
    "#ooooooooo#.",
    "#oooooo#####",
    "#ooo#oo#....",
    "#oo##oo#....",
    "#o#..#oo#...",
    "##...#oo#...",
    "#.....#oo#..",
    "......#oo#..",
    ".......#oo#.",
    ".......#oo#.",
    "........##..",
] };

// arrow of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_arrow.cur (the default scheme "Windows Aero"); hot spot (0, 0) in the 12x19 cut of the 32-pixel picture, (1, 0) in the 18x27 cut of the 48-pixel picture.
// arrow of Windows 3.1: VGA.DRV, cursor group 32512 (cursor 1); hot spot (0, 0) in the 12x20 cut of the 32-pixel picture.
#[rustfmt::skip]
const ARROW_WIN31: Rows = Rows { w: 12, h: 20, palette: &[], rows: &[
    "##..........",
    "#o#.........",
    "#oo#........",
    "#ooo#.......",
    "#oooo#......",
    "#ooooo#.....",
    "#oooooo#....",
    "#ooooooo#...",
    "#oooooooo#..",
    "#ooooooooo#.",
    "#oooooo#####",
    "#ooo#oo#....",
    "#oo##oo#....",
    "#o#.##oo#...",
    "##...#oo#...",
    "#.....#oo#..",
    "......#oo#..",
    ".......#oo#.",
    ".......#oo#.",
    "........##..",
] };

// ibeam of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 101 (cursor 21); hot spot (3, 8) in the 7x16 cut of the 32-pixel picture.
#[rustfmt::skip]
const IBEAM_WIN95: Rows = Rows { w: 7, h: 16, palette: &[], rows: &[
    "~~~.~~~",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "~~~.~~~",
] };

// ibeam of Windows 7: user32.dll, cursor group 101 (cursor 73, 74); hot spot (1, 7) in the 7x16 cut of the 32-pixel picture, (4, 11) in the 14x25 cut of the 48-pixel picture.
#[rustfmt::skip]
const IBEAM_WIN7: Rows = Rows { w: 7, h: 16, palette: &[], rows: &[
    "~~~.~~~",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "~~~.~~~",
] };

#[rustfmt::skip]
const IBEAM_WIN7_48: Rows = Rows { w: 14, h: 25, palette: &[], rows: &[
    "~~~~~~..~~~~~~",
    "~~~~~~~~~~~~~~",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "......~~......",
    "~~~~~~~~~~~~~~",
    "~~~~~~..~~~~~~",
] };

// ibeam of Windows 3.1: VGA.DRV, cursor group 32513 (cursor 7); hot spot (3, 9) in the 7x17 cut of the 32-pixel picture.
#[rustfmt::skip]
const IBEAM_WIN31: Rows = Rows { w: 7, h: 17, palette: &[], rows: &[
    "~~~.~~~",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "...~...",
    "~~~.~~~",
] };

// wait of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 102 (cursor 22); hot spot (6, 10) in the 13x22 cut of the 32-pixel picture.
#[rustfmt::skip]
const WAIT_WIN95: Rows = Rows { w: 13, h: 22, palette: &[], rows: &[
    "#############",
    "##ooooooooo##",
    "#############",
    ".#ooooooooo#.",
    ".#ooooooooo#.",
    ".#oo#o#o#oo#.",
    ".#ooo#o#ooo#.",
    ".##ooo#ooo##.",
    "..##ooooo##..",
    "...##o#o##...",
    "....##o##....",
    "....##o##....",
    "...##ooo##...",
    "..##oo#oo##..",
    ".##ooooooo##.",
    ".#oooo#oooo#.",
    ".#ooo#o#ooo#.",
    ".#oo#o#o#oo#.",
    ".#o#o#o#o#o#.",
    "#############",
    "##ooooooooo##",
    "#############",
] };

// wait of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_busy.ani (the default scheme "Windows Aero"); hot spot (11, 11) in the 23x22 cut of the 32-pixel picture, (14, 14) in the 28x28 cut of the 48-pixel picture.
// wait of Windows 3.1: VGA.DRV, cursor group 32514 (cursor 2); hot spot (7, 13) in the 15x27 cut of the 32-pixel picture.
#[rustfmt::skip]
const WAIT_WIN31: Rows = Rows { w: 15, h: 27, palette: &[], rows: &[
    "###############",
    "###############",
    "##ooooooooooo##",
    ".#############.",
    ".##ooooooooo##.",
    ".##ooooooooo##.",
    ".##oooooo#oo##.",
    ".##o#o#o#o#o##.",
    ".##oo#o#o#oo##.",
    "..##oo#o#oo##..",
    "...##oo#oo##...",
    "....##ooo##....",
    ".....##o##.....",
    ".....##o##.....",
    ".....##o##.....",
    "....##ooo##....",
    "...##ooooo##...",
    "..##ooo#ooo##..",
    ".##ooooooooo##.",
    ".##oooo#oooo##.",
    ".##ooo#o#ooo##.",
    ".##oo#o#o#oo##.",
    ".##o#o#o#o#o##.",
    ".#############.",
    "##ooooooooooo##",
    "###############",
    "###############",
] };

// cross of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 103 (cursor 23); hot spot (8, 8) in the 17x17 cut of the 32-pixel picture.
#[rustfmt::skip]
const CROSS_WIN95: Rows = Rows { w: 17, h: 17, palette: &[], rows: &[
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "~~~~~~~~~~~~~~~~~",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
    "........~........",
] };

// cross of Windows 7: user32.dll, cursor group 103 (cursor 77, 78); hot spot (12, 12) in the 24x24 cut of the 32-pixel picture, (14, 13) in the 29x29 cut of the 48-pixel picture.
#[rustfmt::skip]
const CROSS_WIN7: Rows = Rows { w: 24, h: 24, palette: &[], rows: &[
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "~~~~~~~~~~~~~~~~~~~~~~~~",
    "~~~~~~~~~~~~~~~~~~~~~~~~",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
    "...........~~...........",
] };

#[rustfmt::skip]
const CROSS_WIN7_48: Rows = Rows { w: 29, h: 29, palette: &[], rows: &[
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~",
    "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~",
    "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
    ".............~~~.............",
] };

// cross of Windows 3.1: VGA.DRV, cursor group 32515 (cursor 10); hot spot (9, 9) in the 19x19 cut of the 32-pixel picture.
#[rustfmt::skip]
const CROSS_WIN31: Rows = Rows { w: 19, h: 19, palette: &[], rows: &[
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    "###################",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
    ".........#.........",
] };

// up of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 104 (cursor 24); hot spot (4, 0) in the 9x19 cut of the 32-pixel picture.
#[rustfmt::skip]
const UP_WIN95: Rows = Rows { w: 9, h: 19, palette: &[], rows: &[
    "....o....",
    "...o#o...",
    "..o###o..",
    ".o#####o.",
    "o#######o",
    "oooo#oooo",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...ooo...",
] };

// up of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_up.cur (the default scheme "Windows Aero"); hot spot (3, 0) in the 9x19 cut of the 32-pixel picture, (7, 0) in the 15x28 cut of the 48-pixel picture.
// up of Windows 3.1: VGA.DRV, cursor group 32516 (cursor 8); hot spot (6, 0) in the 14x28 cut of the 32-pixel picture.
#[rustfmt::skip]
const UP_WIN31: Rows = Rows { w: 14, h: 28, palette: &[], rows: &[
    "......##......",
    "......##......",
    ".....####.....",
    ".....####.....",
    "....##oo##....",
    "....##oo##....",
    "...##oooo##...",
    "...##oooo##...",
    "..##oooooo##..",
    "..##oooooo##..",
    ".##oooooooo##.",
    ".##oooooooo##.",
    "##oooooooooo##",
    "##oooooooooo##",
    "#####oooo#####",
    "#####oooo#####",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...##oooo##...",
    "...########...",
    "...########...",
] };

// size-nwse of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 105 (cursor 25); hot spot (7, 7) in the 15x15 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NWSE_WIN95: Rows = Rows { w: 15, h: 15, palette: &[], rows: &[
    "ooooooo........",
    "o#####o........",
    "o####o.........",
    "o###o..........",
    "o##o#o.........",
    "o#o.o#o........",
    "oo...o#o.......",
    "......o#o......",
    ".......o#o...oo",
    "........o#o.o#o",
    ".........o#o##o",
    "..........o###o",
    ".........o####o",
    "........o#####o",
    "........ooooooo",
] };

// size-nwse of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_nwse.cur (the default scheme "Windows Aero"); hot spot (8, 8) in the 17x17 cut of the 32-pixel picture, (12, 12) in the 25x25 cut of the 48-pixel picture.
// size-nwse of Windows 3.1: VGA.DRV, cursor group 32642 (cursor 3); hot spot (5, 5) in the 12x12 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NWSE_WIN31: Rows = Rows { w: 12, h: 12, palette: &[], rows: &[
    ".#######....",
    "#oooooo#....",
    "#ooooo#.....",
    "#oooo#......",
    "#ooooo#...##",
    "#oo#ooo#.#o#",
    "#o#.#ooo#oo#",
    "##...#ooooo#",
    "......#oooo#",
    ".....#ooooo#",
    "....#oooooo#",
    "....#######.",
] };

// size-nesw of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 106 (cursor 26); hot spot (7, 7) in the 15x15 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NESW_WIN95: Rows = Rows { w: 15, h: 15, palette: &[], rows: &[
    "........ooooooo",
    "........o#####o",
    ".........o####o",
    "..........o###o",
    ".........o#o##o",
    "........o#o.o#o",
    ".......o#o...oo",
    "......o#o......",
    "oo...o#o.......",
    "o#o.o#o........",
    "o##o#o.........",
    "o###o..........",
    "o####o.........",
    "o#####o........",
    "ooooooo........",
] };

// size-nesw of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_nesw.cur (the default scheme "Windows Aero"); hot spot (8, 8) in the 17x17 cut of the 32-pixel picture, (12, 12) in the 25x25 cut of the 48-pixel picture.
// size-nesw of Windows 3.1: VGA.DRV, cursor group 32643 (cursor 4); hot spot (5, 5) in the 12x12 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NESW_WIN31: Rows = Rows { w: 12, h: 12, palette: &[], rows: &[
    "....#######.",
    "....#oooooo#",
    ".....#ooooo#",
    "......#oooo#",
    "##...#ooooo#",
    "#o#.#ooo#oo#",
    "#oo#ooo#.#o#",
    "#ooooo#...##",
    "#oooo#......",
    "#ooooo#.....",
    "#oooooo#....",
    ".#######....",
] };

// size-we of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 107 (cursor 27); hot spot (10, 4) in the 21x9 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_WE_WIN95: Rows = Rows { w: 21, h: 9, palette: &[], rows: &[
    "....oo.........oo....",
    "...o#o.........o#o...",
    "..o##o.........o##o..",
    ".o###ooooooooooo###o.",
    "o###################o",
    ".o###ooooooooooo###o.",
    "..o##o.........o##o..",
    "...o#o.........o#o...",
    "....oo.........oo....",
] };

// size-we of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_ew.cur (the default scheme "Windows Aero"); hot spot (11, 4) in the 23x9 cut of the 32-pixel picture, (17, 7) in the 35x15 cut of the 48-pixel picture.
// size-we of Windows 3.1: VGA.DRV, cursor group 32644 (cursor 5); hot spot (7, 5) in the 16x10 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_WE_WIN31: Rows = Rows { w: 16, h: 10, palette: &[], rows: &[
    "....##....##....",
    "...#o#....#o#...",
    "..#oo#....#oo#..",
    ".#ooo######ooo#.",
    "#oooooooooooooo#",
    "#oooooooooooooo#",
    ".#ooo######ooo#.",
    "..#oo#....#oo#..",
    "...#o#....#o#...",
    "....##....##....",
] };

// size-ns of Windows 95, Windows 98: USER.EXE, cursor group 108 (cursor 28); hot spot (4, 9) in the 9x20 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NS_WIN95: Rows = Rows { w: 9, h: 20, palette: &[], rows: &[
    "....o....",
    "...o#o...",
    "..o###o..",
    ".o#####o.",
    "o#######o",
    "oooo#oooo",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "oooo#oooo",
    "o#######o",
    ".o#####o.",
    "..o###o..",
    "...o#o...",
    "....o....",
] };

// size-ns of Windows 2000, Windows XP: user32.dll, cursor group 108 (cursor 26); hot spot (4, 10) in the 9x21 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NS_WIN2000: Rows = Rows { w: 9, h: 21, palette: &[], rows: &[
    "....o....",
    "...o#o...",
    "..o###o..",
    ".o#####o.",
    "o#######o",
    "oooo#oooo",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "...o#o...",
    "oooo#oooo",
    "o#######o",
    ".o#####o.",
    "..o###o..",
    "...o#o...",
    "....o....",
] };

// size-ns of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_ns.cur (the default scheme "Windows Aero"); hot spot (4, 11) in the 9x23 cut of the 32-pixel picture, (7, 17) in the 15x35 cut of the 48-pixel picture.
// size-ns of Windows 3.1: VGA.DRV, cursor group 32645 (cursor 6); hot spot (5, 8) in the 12x18 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_NS_WIN31: Rows = Rows { w: 12, h: 18, palette: &[], rows: &[
    ".....##.....",
    "....#oo#....",
    "...#oooo#...",
    "..#oooooo#..",
    ".#oooooooo#.",
    "#oooooooooo#",
    "#####oo#####",
    "....#oo#....",
    "....#oo#....",
    "....#oo#....",
    "....#oo#....",
    "#####oo#####",
    "#oooooooooo#",
    ".#oooooooo#.",
    "..#oooooo#..",
    "...#oooo#...",
    "....#oo#....",
    ".....##.....",
] };

// size-all of Windows 95, Windows 98: USER.EXE, cursor group 109 (cursor 29); hot spot (10, 10) in the 21x21 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_ALL_WIN95: Rows = Rows { w: 21, h: 21, palette: &[], rows: &[
    "..........o..........",
    ".........o#o.........",
    "........o###o........",
    ".......o#####o.......",
    "......o#######o......",
    "......ooooooooo......",
    "....oo...o#o...oo....",
    "...o#o...o#o...o#o...",
    "..o##o...o#o...o##o..",
    ".o###ooooo#ooooo###o.",
    "o###################o",
    ".o###ooooo#ooooo###o.",
    "..o##o...o#o...o##o..",
    "...o#o...o#o...o#o...",
    "....oo...o#o...oo....",
    "......ooooooooo......",
    "......o#######o......",
    ".......o#####o.......",
    "........o###o........",
    ".........o#o.........",
    "..........o..........",
] };

// size-all of Windows 2000, Windows XP: user32.dll, cursor group 109 (cursor 27); hot spot (10, 10) in the 21x21 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_ALL_WIN2000: Rows = Rows { w: 21, h: 21, palette: &[], rows: &[
    "..........o..........",
    ".........o#o.........",
    "........o###o........",
    ".......o#####o.......",
    "......o#######o......",
    "......oooo#oooo......",
    "....oo...o#o...oo....",
    "...o#o...o#o...o#o...",
    "..o##o...o#o...o##o..",
    ".o###ooooo#ooooo###o.",
    "o###################o",
    ".o###ooooo#ooooo###o.",
    "..o##o...o#o...o##o..",
    "...o#o...o#o...o#o...",
    "....oo...o#o...oo....",
    "......oooo#oooo......",
    "......o#######o......",
    ".......o#####o.......",
    "........o###o........",
    ".........o#o.........",
    "..........o..........",
] };

// size-all of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_move.cur (the default scheme "Windows Aero"); hot spot (11, 11) in the 23x23 cut of the 32-pixel picture, (17, 18) in the 35x35 cut of the 48-pixel picture.
// size-all of Windows 3.1: VGA.DRV, cursor group 32640 (cursor 11); hot spot (11, 12) in the 24x24 cut of the 32-pixel picture.
#[rustfmt::skip]
const SIZE_ALL_WIN31: Rows = Rows { w: 24, h: 24, palette: &[], rows: &[
    "...........##...........",
    "..........#oo#..........",
    ".........#oooo#.........",
    "........#oooooo#........",
    ".......#oooooooo#.......",
    ".......####oo####.......",
    "..........#oo#..........",
    "....##....#oo#....##....",
    "...#o#....#oo#....#o#...",
    "..#oo#....#oo#....#oo#..",
    ".#ooo######oo######ooo#.",
    "#oooooooooooooooooooooo#",
    "#oooooooooooooooooooooo#",
    ".#ooo######oo######ooo#.",
    "..#oo#....#oo#....#oo#..",
    "...#o#....#oo#....#o#...",
    "....##....#oo#....##....",
    "..........#oo#..........",
    ".......####oo####.......",
    ".......#oooooooo#.......",
    "........#oooooo#........",
    ".........#oooo#.........",
    "..........#oo#..........",
    "...........##...........",
] };

// no of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 110 (cursor 30); hot spot (9, 9) in the 20x20 cut of the 32-pixel picture.
#[rustfmt::skip]
const NO_WIN95: Rows = Rows { w: 20, h: 20, palette: &[], rows: &[
    ".......oooooo.......",
    ".....oo######oo.....",
    "....o##########o....",
    "...o####oooo####o...",
    "..o###oo....oo###o..",
    ".o#####o......o###o.",
    ".o##o###o......o##o.",
    "o###oo###o.....o###o",
    "o##o..o###o.....o##o",
    "o##o...o###o....o##o",
    "o##o....o###o...o##o",
    "o##o.....o###o..o##o",
    "o###o.....o###oo###o",
    ".o##o......o###o##o.",
    ".o###o......o#####o.",
    "..o###oo....oo###o..",
    "...o####oooo####o...",
    "....o##########o....",
    ".....oo######oo.....",
    ".......oooooo.......",
] };

// no of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_unavail.cur (the default scheme "Windows Aero"); hot spot (8, 8) in the 16x16 cut of the 32-pixel picture, (11, 11) in the 24x24 cut of the 48-pixel picture.
// hand of Windows 98: USER.EXE, cursor group 114 (cursor 34); hot spot (5, 0) in the 17x22 cut of the 32-pixel picture.
#[rustfmt::skip]
const HAND_WIN98: Rows = Rows { w: 17, h: 22, palette: &[], rows: &[
    ".....##..........",
    "....#oo#.........",
    "....#oo#.........",
    "....#oo#.........",
    "....#oo#.........",
    "....#oo###.......",
    "....#oo#oo###....",
    "....#oo#oo#oo##..",
    "....#oo#oo#oo#o#.",
    "###.#oo#oo#oo#oo#",
    "#oo##oooooooo#oo#",
    "#ooo#ooooooooooo#",
    ".#oo#ooooooooooo#",
    "..#o#ooooooooooo#",
    "..#ooooooooooooo#",
    "...#oooooooooooo#",
    "...#ooooooooooo#.",
    "....#oooooooooo#.",
    "....#oooooooooo#.",
    ".....#oooooooo#..",
    ".....#oooooooo#..",
    ".....##########..",
] };

// hand of Windows 2000, Windows XP: user32.dll, cursor group 114 (cursor 32); hot spot (5, 1) in the 17x22 cut of the 32-pixel picture.
#[rustfmt::skip]
const HAND_WIN2000: Rows = Rows { w: 17, h: 22, palette: &[], rows: &[
    ".....##..........",
    "....#oo#.........",
    "....#oo#.........",
    "....#oo#.........",
    "....#oo#.........",
    "....#oo###.......",
    "....#oo#oo###....",
    "....#oo#oo#oo##..",
    "....#oo#oo#oo#o#.",
    "###.#oo#oo#oo#oo#",
    "#oo##oooooooo#oo#",
    "#ooo#ooooooooooo#",
    ".#oo#ooooooooooo#",
    "..#o#ooooooooooo#",
    "..#ooooooooooooo#",
    "...#oooooooooooo#",
    "...#ooooooooooo#.",
    "....#oooooooooo#.",
    "....#oooooooooo#.",
    ".....#oooooooo#..",
    ".....#oooooooo#..",
    ".....##########..",
] };

// hand of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_link.cur (the default scheme "Windows Aero"); hot spot (4, 0) in the 17x22 cut of the 32-pixel picture, (9, 0) in the 23x33 cut of the 48-pixel picture.
// app-starting of Windows 95, Windows 98: USER.EXE, cursor group 111 (cursor 31); hot spot (0, 0) in the 22x19 cut of the 32-pixel picture.
#[rustfmt::skip]
const APP_STARTING_WIN95: Rows = Rows { w: 22, h: 19, palette: &[], rows: &[
    "#.....................",
    "##..........##########",
    "#o#.........##oooooo##",
    "#oo#........##########",
    "#ooo#........#oooooo#.",
    "#oooo#.......#oooooo#.",
    "#ooooo#......#ooo#oo#.",
    "#oooooo#.....##o#oo##.",
    "#ooooooo#.....##oo##..",
    "#oooooooo#.....##o#...",
    "#ooooo#####...##oo##..",
    "#oo#oo#......##oooo##.",
    "#o#.#oo#.....#oo#ooo#.",
    "##..#oo#.....#o#o#oo#.",
    "#....#oo#....##o#o#o#.",
    ".....#oo#...##########",
    "......#oo#..##oooooo##",
    "......#oo#..##########",
    ".......##.............",
] };

// app-starting of Windows 2000, Windows XP: user32.dll, cursor group 111 (cursor 29); hot spot (0, 0) in the 22x21 cut of the 32-pixel picture.
#[rustfmt::skip]
const APP_STARTING_WIN2000: Rows = Rows { w: 22, h: 21, palette: &[], rows: &[
    "#.....................",
    "##..........##########",
    "#o#.........##oooooo##",
    "#oo#........##########",
    "#ooo#........#oooooo#.",
    "#oooo#.......#oooooo#.",
    "#ooooo#......#ooo#oo#.",
    "#oooooo#.....##o#oo##.",
    "#ooooooo#.....##oo##..",
    "#oooooooo#.....##o#...",
    "#ooooooooo#...##oo##..",
    "#oooooo#####.##oooo##.",
    "#ooo#oo#.....#oo#ooo#.",
    "#oo##oo#.....#o#o#oo#.",
    "#o#..#oo#....##o#o#o#.",
    "##...#oo#...##########",
    "#.....#oo#..##oooooo##",
    "......#oo#..##########",
    ".......#oo#...........",
    ".......#oo#...........",
    "........##............",
] };

// app-starting of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_working.ani (the default scheme "Windows Aero"); hot spot (0, 8) in the 24x27 cut of the 32-pixel picture, (1, 11) in the 33x42 cut of the 48-pixel picture.
// help of Windows 95, Windows 98, Windows 2000, Windows XP: USER.EXE, cursor group 112 (cursor 32); hot spot (0, 0) in the 22x19 cut of the 32-pixel picture.
#[rustfmt::skip]
const HELP_WIN95: Rows = Rows { w: 22, h: 19, palette: &[], rows: &[
    "#.....................",
    "##..........ooooooo...",
    "#o#........o#######o..",
    "#oo#......o###oo####o.",
    "#ooo#....o###o..o####o",
    "#oooo#...o###o..o####o",
    "#ooooo#..o###o..o####o",
    "#oooooo#.o###o..o###o.",
    "#ooooooo#ooooo.o###o..",
    "#oooooooo#....o###o...",
    "#ooooo#####..o###o....",
    "#oo#oo#......o###o....",
    "#o#.#oo#.....o###o....",
    "##..#oo#......ooo.....",
    "#....#oo#....o###o....",
    ".....#oo#...o#####o...",
    "......#oo#...o###o....",
    "......#oo#....ooo.....",
    ".......##.............",
] };

// help of Windows 7: Windows 7 SP1 disc, install.wim image 4, Windows\Cursors\aero_helpsel.cur (the default scheme "Windows Aero"); hot spot (0, 0) in the 21x23 cut of the 32-pixel picture, (1, 2) in the 30x33 cut of the 48-pixel picture.
#[rustfmt::skip]
pub(crate) const ENTRIES: &[Entry] = &[
    // Mouse Properties. Each PC's own installed scheme list and 32 px USER
    // cursor resources, CUR and ANI pictures. Equal records share the same
    // offset, including every picture of Windows 2000 and XP.
    Entry { what: "pointer/schemes", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/pointer-schemes.idx")) },
    Entry { what: "pointer/arrow", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Rows(&ARROW_WIN95) },
    Entry { what: "pointer/arrow/hot", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Colors(&[0x0B13_0000]) },
    Entry { what: "pointer/arrow", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&ARROW_WIN2000) },
    Entry { what: "pointer/arrow/hot", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0C15_0000]) },
    // The 32-pixel picture cut to 12x19, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/arrow", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/arrow.rgba")) },
    // The 48-pixel picture cut to 18x27, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/arrow-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/arrow-48.rgba")) },
    Entry { what: "seven/pointer/arrow/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x0C13_0000, 0x121B_0100]) },
    Entry { what: "pointer/arrow", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&ARROW_WIN31) },
    Entry { what: "pointer/arrow/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0C14_0000]) },
    Entry { what: "pointer/ibeam", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&IBEAM_WIN95) },
    Entry { what: "pointer/ibeam/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0710_0308]) },
    Entry { what: "pointer/ibeam", looks: &[Look::Win7], depth: TrueColor, art: Art::Rows(&IBEAM_WIN7) },
    Entry { what: "pointer/ibeam-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Rows(&IBEAM_WIN7_48) },
    Entry { what: "pointer/ibeam/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x0710_0107, 0x0E19_040B]) },
    Entry { what: "pointer/ibeam", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&IBEAM_WIN31) },
    Entry { what: "pointer/ibeam/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0711_0309]) },
    Entry { what: "pointer/wait", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&WAIT_WIN95) },
    Entry { what: "pointer/wait/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0D16_060A]) },
    // The 32-pixel picture cut to 23x22, 18 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/wait", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/wait.rgba")) },
    // The 48-pixel picture cut to 28x28, 18 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/wait-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/wait-48.rgba")) },
    Entry { what: "seven/pointer/wait/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1716_0B0B, 0x1C1C_0E0E]) },
    Entry { what: "seven/pointer/wait/steps", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x0000_0003, 0x0001_0003, 0x0002_0003, 0x0003_0003, 0x0004_0003, 0x0005_0003, 0x0006_0003, 0x0007_0003, 0x0008_0003, 0x0009_0003, 0x000A_0003, 0x000B_0003, 0x000C_0003, 0x000D_0003, 0x000E_0003, 0x000F_0003, 0x0010_0003, 0x0011_0003]) },
    Entry { what: "pointer/wait", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&WAIT_WIN31) },
    Entry { what: "pointer/wait/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0F1B_070D]) },
    Entry { what: "pointer/cross", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&CROSS_WIN95) },
    Entry { what: "pointer/cross/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1111_0808]) },
    Entry { what: "pointer/cross", looks: &[Look::Win7], depth: TrueColor, art: Art::Rows(&CROSS_WIN7) },
    Entry { what: "pointer/cross-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Rows(&CROSS_WIN7_48) },
    Entry { what: "pointer/cross/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1818_0C0C, 0x1D1D_0E0D]) },
    Entry { what: "pointer/cross", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&CROSS_WIN31) },
    Entry { what: "pointer/cross/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x1313_0909]) },
    Entry { what: "pointer/up", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&UP_WIN95) },
    Entry { what: "pointer/up/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0913_0400]) },
    // The 32-pixel picture cut to 9x19, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/up", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/up.rgba")) },
    // The 48-pixel picture cut to 15x28, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/up-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/up-48.rgba")) },
    Entry { what: "seven/pointer/up/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x0913_0300, 0x0F1C_0700]) },
    Entry { what: "pointer/up", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&UP_WIN31) },
    Entry { what: "pointer/up/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0E1C_0600]) },
    Entry { what: "pointer/size-nwse", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&SIZE_NWSE_WIN95) },
    Entry { what: "pointer/size-nwse/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0F0F_0707]) },
    // The 32-pixel picture cut to 17x17, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-nwse", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-nwse.rgba")) },
    // The 48-pixel picture cut to 25x25, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-nwse-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-nwse-48.rgba")) },
    Entry { what: "seven/pointer/size-nwse/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1111_0808, 0x1919_0C0C]) },
    Entry { what: "pointer/size-nwse", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&SIZE_NWSE_WIN31) },
    Entry { what: "pointer/size-nwse/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0C0C_0505]) },
    Entry { what: "pointer/size-nesw", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&SIZE_NESW_WIN95) },
    Entry { what: "pointer/size-nesw/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0F0F_0707]) },
    // The 32-pixel picture cut to 17x17, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-nesw", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-nesw.rgba")) },
    // The 48-pixel picture cut to 25x25, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-nesw-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-nesw-48.rgba")) },
    Entry { what: "seven/pointer/size-nesw/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1111_0808, 0x1919_0C0C]) },
    Entry { what: "pointer/size-nesw", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&SIZE_NESW_WIN31) },
    Entry { what: "pointer/size-nesw/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0C0C_0505]) },
    Entry { what: "pointer/size-we", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&SIZE_WE_WIN95) },
    Entry { what: "pointer/size-we/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1509_0A04]) },
    // The 32-pixel picture cut to 23x9, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-we", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-we.rgba")) },
    // The 48-pixel picture cut to 35x15, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-we-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-we-48.rgba")) },
    Entry { what: "seven/pointer/size-we/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1709_0B04, 0x230F_1107]) },
    Entry { what: "pointer/size-we", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&SIZE_WE_WIN31) },
    Entry { what: "pointer/size-we/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x100A_0705]) },
    Entry { what: "pointer/size-ns", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Rows(&SIZE_NS_WIN95) },
    Entry { what: "pointer/size-ns/hot", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Colors(&[0x0914_0409]) },
    Entry { what: "pointer/size-ns", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&SIZE_NS_WIN2000) },
    Entry { what: "pointer/size-ns/hot", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x0915_040A]) },
    // The 32-pixel picture cut to 9x23, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-ns", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-ns.rgba")) },
    // The 48-pixel picture cut to 15x35, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-ns-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-ns-48.rgba")) },
    Entry { what: "seven/pointer/size-ns/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x0917_040B, 0x0F23_0711]) },
    Entry { what: "pointer/size-ns", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&SIZE_NS_WIN31) },
    Entry { what: "pointer/size-ns/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x0C12_0508]) },
    Entry { what: "pointer/size-all", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Rows(&SIZE_ALL_WIN95) },
    Entry { what: "pointer/size-all/hot", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Colors(&[0x1515_0A0A]) },
    Entry { what: "pointer/size-all", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&SIZE_ALL_WIN2000) },
    Entry { what: "pointer/size-all/hot", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1515_0A0A]) },
    // The 32-pixel picture cut to 23x23, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-all", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-all.rgba")) },
    // The 48-pixel picture cut to 35x35, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/size-all-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/size-all-48.rgba")) },
    Entry { what: "seven/pointer/size-all/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1717_0B0B, 0x2323_1112]) },
    Entry { what: "pointer/size-all", looks: &[Look::Win31], depth: TrueColor, art: Art::Rows(&SIZE_ALL_WIN31) },
    Entry { what: "pointer/size-all/hot", looks: &[Look::Win31], depth: TrueColor, art: Art::Colors(&[0x1818_0B0C]) },
    Entry { what: "pointer/no", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&NO_WIN95) },
    Entry { what: "pointer/no/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1414_0909]) },
    // The 32-pixel picture cut to 16x16, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/no", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/no.rgba")) },
    // The 48-pixel picture cut to 24x24, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/no-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/no-48.rgba")) },
    Entry { what: "seven/pointer/no/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1010_0808, 0x1818_0B0B]) },
    Entry { what: "pointer/hand", looks: &[Look::Win98], depth: TrueColor, art: Art::Rows(&HAND_WIN98) },
    Entry { what: "pointer/hand/hot", looks: &[Look::Win98], depth: TrueColor, art: Art::Colors(&[0x1116_0500]) },
    Entry { what: "pointer/hand", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&HAND_WIN2000) },
    Entry { what: "pointer/hand/hot", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1116_0501]) },
    // The 32-pixel picture cut to 17x22, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/hand", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/hand.rgba")) },
    // The 48-pixel picture cut to 23x33, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/hand-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/hand-48.rgba")) },
    Entry { what: "seven/pointer/hand/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1116_0400, 0x1721_0900]) },
    Entry { what: "pointer/app-starting", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Rows(&APP_STARTING_WIN95) },
    Entry { what: "pointer/app-starting/hot", looks: &[Look::Win95, Look::Win98], depth: TrueColor, art: Art::Colors(&[0x1613_0000]) },
    Entry { what: "pointer/app-starting", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&APP_STARTING_WIN2000) },
    Entry { what: "pointer/app-starting/hot", looks: &[Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1615_0000]) },
    // The 32-pixel picture cut to 24x27, 18 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/app-starting", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/app-starting.rgba")) },
    // The 48-pixel picture cut to 33x42, 18 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/app-starting-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/app-starting-48.rgba")) },
    Entry { what: "seven/pointer/app-starting/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x181B_0008, 0x212A_010B]) },
    Entry { what: "seven/pointer/app-starting/steps", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x0000_0002, 0x0001_0002, 0x0002_0002, 0x0003_0002, 0x0004_0002, 0x0005_0002, 0x0006_0002, 0x0007_0002, 0x0008_0002, 0x0009_0002, 0x000A_0002, 0x000B_0002, 0x000C_0002, 0x000D_0002, 0x000E_0002, 0x000F_0002, 0x0010_0002, 0x0011_0002]) },
    Entry { what: "pointer/help", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Rows(&HELP_WIN95) },
    Entry { what: "pointer/help/hot", looks: &[Look::Win95, Look::Win98, Look::Win2000, Look::WinXp], depth: TrueColor, art: Art::Colors(&[0x1613_0000]) },
    // The 32-pixel picture cut to 21x23, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/help", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/help.rgba")) },
    // The 48-pixel picture cut to 30x33, 1 frame(s), R G B A (straight alpha).
    Entry { what: "seven/pointer/help-48", looks: &[Look::Win7], depth: TrueColor, art: Art::Bytes(include_bytes!("../assets/seven/pointer/help-48.rgba")) },
    Entry { what: "seven/pointer/help/hot", looks: &[Look::Win7], depth: TrueColor, art: Art::Colors(&[0x1517_0000, 0x1E21_0102]) },
];
