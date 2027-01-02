//! The classic Properties window of files and folders, the Windows side shared by the folder
//! windows and the desktop (decisions.md, "File and folder Properties"):
//!
//! - **One way in**: every Properties of a program comes to `route`. Shift held (a menu entry, the
//!   toolbar button, Alt+Enter, the desktop's menu) opens Windows' own window for anything; so do
//!   the XP and 7 styles, shortcuts (.lnk, .url, .pif), drives, the Recycle Bin's items and the
//!   look's own icons. Files and folders in the 95, 98 and 2000 looks open Bevel95's, in the
//!   folder windows' program (`folders.exe`; the bar hands them over with `ARG`).
//! - **Read off every window's thread** (`read_one`, `read_several`, `count`): Windows' own calls,
//!   nothing written to read anything. A folder's contents are counted on a thread of their own,
//!   told as they grow, and stop when the window closes.
//! - **Written only on OK or Apply** (`set_attributes`), only the boxes the person changed, after
//!   the item is checked to be the same one the window opened for (`same_item`).

use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevel_core::colors16::Depth;
use bevel_core::desktop::ItemKind;
use bevel_core::drag::Identity;
use bevel_core::file_kinds::{self, Choice};
use bevel_core::file_props::{Counted, Facts, Several, Stamp, Version, plan, words};
use bevel_core::theme::Era;
use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, SYSTEMTIME};
use windows_sys::Win32::Globalization::{DATE_LONGDATE, GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, LOCALE_SLONGDATE};
use windows_sys::Win32::Storage::FileSystem::{
    FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, GetCompressedFileSizeW,
    GetDiskFreeSpaceW, GetFileAttributesExW, GetFileExInfoStandard, GetFileVersionInfoSizeW, GetFileVersionInfoW, GetShortPathNameW,
    GetVolumeInformationW, GetVolumePathNameW, SetFileAttributesW, VerLanguageNameW, VerQueryValueW, WIN32_FILE_ATTRIBUTE_DATA,
    WIN32_FIND_DATAW,
};
use windows_sys::Win32::UI::Shell::{ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NOTRUNCATE, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW};

use crate::file_ops::Target;
use crate::log::log;
use crate::util::wide;

/// What the bar hands the folder windows' program (`folders.exe --properties`): this, then "k"
/// (opened with a key) or "m", then each item as its path, a tab and its name as shown, one a line.
pub const ARG: &str = "::properties:";

/// Shift is held now (Shift+Properties: Windows' own window, for anything): as this thread's
/// input saw it, or on the keyboard now (the desktop's command reaches the bar's thread by a
/// posted message, whose thread did not see the key).
pub fn shift_held() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, VK_SHIFT};
    // SAFETY: plain queries of the key state.
    unsafe { GetKeyState(i32::from(VK_SHIFT)) < 0 || GetAsyncKeyState(i32::from(VK_SHIFT)) < 0 }
}

/// Whether Bevel95's own window is for `t`: a file or folder of the disk, not a shortcut, a
/// drive's root or an item of a Recycle Bin.
pub fn is_ours(t: &Target) -> bool {
    if !matches!(t.kind, ItemKind::File | ItemKind::Folder) || t.id.starts_with("::") || bevel_core::drag::in_recycle_bin(&t.id) {
        return false;
    }
    let p = Path::new(&t.id);
    if !p.is_absolute() || p.parent().is_none() {
        return false;
    }
    let ending = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    !(t.kind == ItemKind::File && matches!(ending.as_str(), "lnk" | "url" | "pif"))
}

/// Where a path handed over to the folder windows' program goes (`folders.exe --properties` or
/// its WM_COPYDATA form): the receiver repeats the routing test, as any process could send it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handed {
    /// Bevel95's window (a shortcut file found when it is read still goes to Windows' own).
    Ours,
    /// Windows' own Properties window, as an item of this kind (a drive's root, a Recycle Bin item).
    Windows(ItemKind),
    /// Nothing at all (no absolute path, or a `::` id): a log line without the path.
    Dropped,
}

/// The routing test for a handed-over path, without reading the disk (the window's thread).
pub fn handed(id: &str) -> Handed {
    let p = Path::new(id);
    if id.is_empty() || id.starts_with("::") || !p.is_absolute() {
        return Handed::Dropped;
    }
    if bevel_core::drag::in_recycle_bin(id) {
        return Handed::Windows(ItemKind::File);
    }
    if p.parent().is_none() {
        return Handed::Windows(ItemKind::Drive);
    }
    Handed::Ours
}

/// A file whose window is Windows' own: a shortcut (.lnk, .url, .pif); a folder of such a name
/// is a folder.
pub fn is_shortcut_file(id: &str, attrs: u32) -> bool {
    let ending = Path::new(id).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    attrs & plan::FOLDER == 0 && matches!(ending.as_str(), "lnk" | "url" | "pif")
}

/// Which items Bevel95's window shows and which Windows' (Shift held: all Windows'; `classic`:
/// the 95, 98 or 2000 look).
pub fn split(targets: &[Target], classic: bool, shift: bool) -> (Vec<Target>, Vec<Target>) {
    if shift || !classic {
        return (Vec::new(), targets.to_vec());
    }
    targets.iter().cloned().partition(is_ours)
}

/// Properties of `targets`: Bevel95's own window for its files and folders (`ours` opens it),
/// Windows' for the rest, and Windows' for everything while Shift is held.
pub fn route(targets: &[Target], classic: bool, ours: impl FnOnce(Vec<Target>)) {
    let shift = shift_held();
    let (mine, theirs) = split(targets, classic, shift);
    if shift {
        log("Properties with Shift: Windows' own window");
    }
    if !theirs.is_empty() {
        crate::file_ops::properties(&theirs);
    }
    if !mine.is_empty() {
        ours(mine);
    }
}

/// The text handed to the folder windows' program for `targets`.
pub fn arg_of(targets: &[Target], by_keyboard: bool) -> String {
    let mut s = format!("{ARG}{}", if by_keyboard { 'k' } else { 'm' });
    for t in targets {
        s.push('\n');
        s.push_str(&t.id.replace(['\n', '\t'], " "));
        s.push('\t');
        s.push_str(&t.name.replace(['\n', '\t'], " "));
    }
    s
}

/// `arg_of` read back: opened with a key, and each item's path and name.
pub fn parse_arg(arg: &str) -> Option<(bool, Vec<(String, String)>)> {
    let rest = arg.strip_prefix(ARG)?;
    let mut lines = rest.split('\n');
    let keys = lines.next()? == "k";
    let items: Vec<(String, String)> =
        lines.filter(|l| !l.is_empty()).map(|l| l.split_once('\t').map_or((l.to_string(), String::new()), |(p, n)| (p.to_string(), n.to_string()))).collect();
    (!items.is_empty()).then_some((keys, items))
}

/// The desktop's Properties of its files and folders: handed to the folder windows' program,
/// which opens the window (one place for it). False when that program could not be started.
pub fn ask_folders_program(targets: &[Target], by_keyboard: bool) -> bool {
    let Some(exe) = crate::file_ops::folders_exe() else {
        log("Properties: no folder windows' program beside this one; Windows' own window instead");
        return false;
    };
    let arg = arg_of(targets, by_keyboard);
    match std::process::Command::new(&exe).arg("--properties").arg(&arg).args(crate::log::flag_for(&exe)).spawn() {
        Ok(_) => true,
        Err(e) => {
            log(&format!("Properties: could not start the folder windows' program ({e}); Windows' own window instead"));
            false
        }
    }
}

/// What an item was when its window opened: its identity where the volume keeps one, else its
/// time of creation. A window acts only on the same item (`same_item`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemProof {
    pub identity: Option<Identity>,
    pub created: u64,
}

fn attributes_of(id: &str) -> Option<WIN32_FILE_ATTRIBUTE_DATA> {
    let p = wide(id);
    let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
    // SAFETY: a null-terminated path and a correctly sized out-struct.
    (unsafe { GetFileAttributesExW(p.as_ptr(), GetFileExInfoStandard, (&mut data as *mut WIN32_FILE_ATTRIBUTE_DATA).cast()) } != 0).then_some(data)
}

fn ticks(ft: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

/// The proof of the item at `id` now (None: nothing is there).
pub fn proof_of(id: &str) -> Option<ItemProof> {
    let data = attributes_of(id)?;
    Some(ItemProof { identity: crate::undo::identity_of(id), created: ticks(data.ftCreationTime) })
}

/// Whether `id` is still the item `proof` was taken of (gone, replaced or renamed elsewhere: no).
pub fn same_item(id: &str, proof: &ItemProof) -> bool {
    proof_of(id).is_some_and(|now| match (now.identity, proof.identity) {
        (Some(a), Some(b)) => a == b,
        _ => now.created == proof.created,
    })
}

/// Changes the boxes that differ between `from` and `to` on the item `id` (every other attribute
/// SetFileAttributesW carries written back as it is now: `plan::attribute_word`, `plan::SETTABLE`
/// names them and their source), after checking it is the item the window opened for. `Err`:
/// Windows' error number (`plan::GONE`: it is gone or another item is in its place).
pub fn set_attributes(id: &str, from: u32, to: u32, proof: &ItemProof) -> Result<(), u32> {
    if !same_item(id, proof) {
        log("Properties: the item is gone or another is in its place; nothing changed");
        return Err(plan::GONE);
    }
    let Some(data) = attributes_of(id) else { return Err(last_error()) };
    let Some(set) = plan::attribute_word(data.dwFileAttributes, from, to) else { return Ok(()) };
    let p = wide(id);
    // SAFETY: a null-terminated path.
    if unsafe { SetFileAttributesW(p.as_ptr(), set) } == 0 {
        let e = last_error();
        log(&format!("Properties: SetFileAttributesW failed (error {e})"));
        return Err(e);
    }
    log("Properties: attributes changed");
    Ok(())
}

/// The attribute word of `id` now (None: not there).
pub fn attributes_now(id: &str) -> Option<u32> {
    attributes_of(id).map(|d| d.dwFileAttributes)
}

fn last_error() -> u32 {
    // SAFETY: a plain query.
    unsafe { windows_sys::Win32::Foundation::GetLastError() }
}

/// Windows' words for error `code` (for the failure message), without Rust's " (os error N)".
pub fn error_words(code: u32) -> String {
    let words = std::io::Error::from_raw_os_error(code as i32).to_string();
    match words.rfind(" (os error ") {
        Some(at) => words[..at].trim_end().to_string(),
        None => words,
    }
}

fn text_of(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

/// The volume `id` is on: its root, its cluster size and whether it is FAT.
fn volume_of(id: &str) -> (u64, bool) {
    let p = wide(id);
    let mut root = [0u16; 300];
    // SAFETY: a null-terminated path and a buffer of the length given.
    if unsafe { GetVolumePathNameW(p.as_ptr(), root.as_mut_ptr(), root.len() as u32) } == 0 {
        return (4_096, false);
    }
    let (mut spc, mut bps, mut free, mut total) = (0u32, 0u32, 0u32, 0u32);
    // SAFETY: the root as Windows gave it, null-terminated; valid out-pointers.
    let cluster = if unsafe { GetDiskFreeSpaceW(root.as_ptr(), &mut spc, &mut bps, &mut free, &mut total) } != 0 { u64::from(spc) * u64::from(bps) } else { 4_096 };
    let mut fs = [0u16; 32];
    // SAFETY: as above; the buffers' lengths given.
    let fat = unsafe { GetVolumeInformationW(root.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), fs.as_mut_ptr(), fs.len() as u32) } != 0
        && text_of(&fs).to_ascii_uppercase().contains("FAT");
    (cluster.max(1), fat)
}

/// The room a file of `bytes` takes on a volume of `cluster`-byte clusters.
pub fn rounded(bytes: u64, cluster: u64) -> u64 {
    bytes.div_ceil(cluster) * cluster
}

/// A time in the person's long date and time, laid out by the look (`words::date_line`).
fn stamp_of(utc: u64, today: (i32, u32, u32)) -> Option<Stamp> {
    if utc == 0 {
        return None;
    }
    let st = system_time(crate::shell::local_time(utc));
    let date = format_date(&st, None)?;
    let is_today = (i32::from(st.wYear), u32::from(st.wMonth), u32::from(st.wDay)) == today;
    let today_text = if is_today {
        let picture = long_date_picture();
        picture.and_then(|p| words::picture_with_word(&p, "Today")).and_then(|p| format_date(&st, Some(&p)))
    } else {
        None
    };
    let time = format_time(&st)?;
    Some(Stamp { date, today: today_text, time })
}

/// Today's local date.
fn today() -> (i32, u32, u32) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let st = system_time(crate::shell::local_time((now + 11_644_473_600) * 10_000_000));
    (i32::from(st.wYear), u32::from(st.wMonth), u32::from(st.wDay))
}

/// A FILETIME (already local) as a SYSTEMTIME (the civil calendar; no call needed).
fn system_time(ft: u64) -> SYSTEMTIME {
    let secs = ft / 10_000_000;
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // 1601-01-01 was a Monday (Sunday is 0).
    let dow = ((days + 1) % 7) as u16;
    // Days from 1970-01-01, then the civil date (H. Hinnant's days_from_civil inverse).
    let z = days - 134_774 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    SYSTEMTIME {
        wYear: y as u16,
        wMonth: m as u16,
        wDayOfWeek: dow,
        wDay: d as u16,
        wHour: (rest / 3_600) as u16,
        wMinute: (rest / 60 % 60) as u16,
        wSecond: (rest % 60) as u16,
        wMilliseconds: 0,
    }
}

fn long_date_picture() -> Option<String> {
    let mut buf = [0u16; 100];
    // SAFETY: the user's locale (null) and a buffer of the length given.
    let n = unsafe { GetLocaleInfoEx(null(), LOCALE_SLONGDATE, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| text_of(&buf))
}

fn format_date(st: &SYSTEMTIME, picture: Option<&str>) -> Option<String> {
    let mut buf = [0u16; 120];
    let pic = picture.map(wide);
    let (flags, p) = match &pic {
        Some(p) => (0, p.as_ptr()),
        None => (DATE_LONGDATE, null()),
    };
    // SAFETY: a valid SYSTEMTIME, an optional null-terminated picture and a buffer of the length given.
    let n = unsafe { GetDateFormatEx(null(), flags, st, p, buf.as_mut_ptr(), buf.len() as i32, null()) };
    (n > 0).then(|| text_of(&buf))
}

fn format_time(st: &SYSTEMTIME) -> Option<String> {
    let mut buf = [0u16; 64];
    // SAFETY: a valid SYSTEMTIME and a buffer of the length given; the user's time format.
    let n = unsafe { GetTimeFormatEx(null(), 0, st, null(), buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| text_of(&buf))
}

/// The short (MS-DOS) name of `id`, in capitals as 95 and 98 showed it.
fn short_name(id: &str) -> String {
    let p = wide(id);
    let mut buf = vec![0u16; 1_024];
    // SAFETY: a null-terminated path and a buffer of the length given.
    let n = unsafe { GetShortPathNameW(p.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let whole = if n > 0 && n < buf.len() { text_of(&buf) } else { id.to_string() };
    Path::new(&whole).file_name().map(|n| n.to_string_lossy().to_uppercase()).unwrap_or_default()
}

/// What the item's picture is in the look (32x32).
fn picture_of(id: &str, folder: bool, era: Era, depth: Depth) -> Option<bevel_core::fb::Icon> {
    if folder {
        return bevel_core::desktop_art::picture(era, bevel_core::desktop_art::Art::Folder, false, 0);
    }
    let name = Path::new(id).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match file_kinds::decide(era, &name).picture {
        Choice::Look(kind) => file_kinds::picture(era, depth, kind, id, false),
        Choice::OwnOrProgram => crate::shell::own_picture(id, None)
            .and_then(|p| p.large.clone())
            .or_else(|| file_kinds::picture(era, depth, file_kinds::Kind::Program, id, false)),
        Choice::OwnOrLook => crate::shell::own_picture(id, None)
            .and_then(|p| p.large.clone())
            .or_else(|| file_kinds::picture(era, depth, file_kinds::Kind::Ending, id, false)),
        // (a shortcut to a network connection as its icon shows it: issue 128)
        Choice::Today => crate::shortcut::connection_kind(id)
            .and_then(|kind| file_kinds::picture(era, depth, kind, id, false))
            .or_else(|| crate::shell::large_file_icon(id)),
    }
}

/// The type name the look gives `id` (its own for a kind it knew, else today's).
fn type_name_of(id: &str, folder: bool, era: Era) -> String {
    if folder {
        return "File Folder".into();
    }
    let name = Path::new(id).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    file_kinds::decide(era, &name).type_name.map(str::to_string).or_else(|| crate::shell::names(id).map(|n| n.1)).unwrap_or_default()
}

fn assoc(ending: &str, what: i32) -> Option<String> {
    let e = wide(ending);
    let verb = wide("open");
    let mut buf = vec![0u16; 1_024];
    let mut len = buf.len() as u32;
    // SAFETY: null-terminated strings and a buffer of the length given.
    let hr = unsafe { AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN | ASSOCF_NOTRUNCATE, what, e.as_ptr(), verb.as_ptr(), buf.as_mut_ptr(), &mut len) };
    (hr == 0).then(|| text_of(&buf)).filter(|s| !s.is_empty())
}

/// 2000's "Opens with:": the registered program's name and its small picture.
fn opens_with(id: &str) -> Option<(String, Option<bevel_core::fb::Icon>)> {
    let ending = format!(".{}", Path::new(id).extension()?.to_string_lossy());
    let name = assoc(&ending, ASSOCSTR_FRIENDLYAPPNAME)?;
    let picture = assoc(&ending, ASSOCSTR_EXECUTABLE).and_then(|exe| crate::shell::own_picture(&exe, None)).and_then(|p| p.small.clone());
    Some((name, picture))
}

/// The item's version information (the Version page), if it has any.
fn version_of(id: &str) -> Option<Version> {
    let p = wide(id);
    let mut handle = 0u32;
    // SAFETY: a null-terminated path and a valid out-pointer.
    let size = unsafe { GetFileVersionInfoSizeW(p.as_ptr(), &mut handle) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: a buffer of the size Windows asked for.
    if unsafe { GetFileVersionInfoW(p.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let query = |sub: &str| -> Option<(*const u8, u32)> {
        let s = wide(sub);
        let mut out: *mut std::ffi::c_void = null_mut();
        let mut len = 0u32;
        // SAFETY: the block just read and a null-terminated sub-block name; the answer points into it.
        (unsafe { VerQueryValueW(data.as_ptr().cast(), s.as_ptr(), &mut out, &mut len) } != 0 && !out.is_null()).then_some((out as *const u8, len))
    };
    let (ptr, len) = query("\\VarFileInfo\\Translation")?;
    if len < 4 {
        return None;
    }
    // SAFETY: at least four bytes inside the block (the first language and code page).
    let (lang, cp) = unsafe { (u16::from_le_bytes([*ptr, *ptr.add(1)]), u16::from_le_bytes([*ptr.add(2), *ptr.add(3)])) };
    let string = |key: &str| -> Option<String> {
        let (ptr, len) = query(&format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\{key}"))?;
        // SAFETY: `len` UTF-16 characters inside the block.
        let units = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
        Some(text_of(units).trim().to_string()).filter(|s| !s.is_empty())
    };
    let mut items = Vec::new();
    // The names the Version page listed, in its order (alphabetical, as the PCs showed them).
    for (key, shown) in [
        ("Comments", "Comments"),
        ("CompanyName", "Company Name"),
        ("InternalName", "Internal Name"),
        ("", "Language"),
        ("LegalTrademarks", "Legal Trademarks"),
        ("OriginalFilename", "Original Filename"),
        ("PrivateBuild", "Private Build"),
        ("ProductName", "Product Name"),
        ("ProductVersion", "Product Version"),
        ("SpecialBuild", "Special Build"),
    ] {
        if key.is_empty() {
            let mut buf = [0u16; 100];
            // SAFETY: a buffer of the length given.
            let n = unsafe { VerLanguageNameW(u32::from(lang), buf.as_mut_ptr(), buf.len() as u32) };
            if n > 0 {
                items.push((shown.to_string(), text_of(&buf)));
            }
        } else if let Some(v) = string(key) {
            items.push((shown.to_string(), v));
        }
    }
    Some(Version {
        file_version: string("FileVersion").unwrap_or_default(),
        description: string("FileDescription").unwrap_or_default(),
        copyright: string("LegalCopyright").unwrap_or_default(),
        items,
    })
}

/// The attributes that say a file's contents are not on this PC (RECALL_ON_DATA_ACCESS,
/// RECALL_ON_OPEN, OFFLINE): reading them would download it (from a cloud folder) or wait for it.
const NOT_HERE: u32 = 0x40_0000 | 0x4_0000 | 0x1000;

/// Whether a file with the attribute word `attrs` is opened for its version information: never
/// a folder, never a file whose contents are not on this PC (no Version page for it, as for a
/// file without version information; the review of 2026-12-07, finding 3).
pub fn reads_version(attrs: u32) -> bool {
    attrs & plan::FOLDER == 0 && attrs & NOT_HERE == 0
}

/// How long the window waits for a file's version information before it opens without the
/// Version page (a slow file: the tab row never changes once the window shows, as on the
/// originals, where the sheet's pages were known before it showed).
const VERSION_PATIENCE: Duration = Duration::from_millis(500);

/// `version_of` on a thread of its own, waited for at most `VERSION_PATIENCE` (a late answer is
/// dropped).
fn version_in_time(id: &str) -> Option<Version> {
    let (tx, rx) = std::sync::mpsc::channel();
    let id = id.to_string();
    crate::worker::spawn("properties version", move || {
        let _ = tx.send(version_of(&id));
    })
    .ok()?;
    match rx.recv_timeout(VERSION_PATIENCE) {
        Ok(v) => v,
        Err(_) => {
            log("Properties: the version information was not read in time; no Version page");
            None
        }
    }
}

/// Everything the window shows of one file or folder, read now (off the window's thread).
/// `Err`: Windows' error number when it cannot be read (gone, or a path Windows cannot take).
pub fn read_one(id: &str, shown: &str, era: Era, depth: Depth) -> Result<(Facts, ItemProof), u32> {
    let data = attributes_of(id).ok_or_else(last_error)?;
    let folder = data.dwFileAttributes & 0x10 != 0;
    let (cluster, fat) = volume_of(id);
    let size = (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow);
    let on_disk = if folder {
        0
    } else {
        let p = wide(id);
        let mut high = 0u32;
        // SAFETY: a null-terminated path and a valid out-pointer.
        let low = unsafe { GetCompressedFileSizeW(p.as_ptr(), &mut high) };
        let real = if low == u32::MAX && last_error() != 0 { size } else { (u64::from(high) << 32) | u64::from(low) };
        rounded(real, cluster)
    };
    let today = today();
    let file_name = Path::new(id).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let program = !folder && matches!(file_kinds::decide(era, &file_name).picture, Choice::OwnOrProgram);
    let version = if reads_version(data.dwFileAttributes) { version_in_time(id) } else { None };
    let facts = Facts {
        id: id.to_string(),
        shown: if shown.is_empty() { file_name.clone() } else { shown.to_string() },
        folder,
        type_name: type_name_of(id, folder, era),
        parent: Path::new(id).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        size: if folder { 0 } else { size },
        on_disk,
        short_name: short_name(id),
        created: stamp_of(ticks(data.ftCreationTime), today),
        modified: stamp_of(ticks(data.ftLastWriteTime), today),
        accessed: stamp_of(ticks(data.ftLastAccessTime), today),
        attrs: data.dwFileAttributes,
        opens_with: if era == Era::Win2000 && !folder && !program { opens_with(id) } else { None },
        description: (era == Era::Win2000 && program).then(|| version.as_ref().map(|v| v.description.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| file_name.clone())),
        version,
        icon: picture_of(id, folder, era, depth),
        fat,
    };
    let proof = ItemProof { identity: crate::undo::identity_of(id), created: ticks(data.ftCreationTime) };
    Ok((facts, proof))
}

/// Several items at once (each `(path, name shown)`): their attributes, the type and folder they
/// share. Items not there any more are left out (the title names the first one found). `Err`:
/// Windows' error number when none of them can be read.
pub fn read_several(items: &[(String, String)], era: Era, depth: Depth) -> Result<(Several, Vec<ItemProof>), u32> {
    let mut list = Vec::new();
    let mut proofs = Vec::new();
    let mut types = Vec::new();
    let mut folders = Vec::new();
    let mut first = None;
    let mut first_error = None;
    for (id, name) in items {
        let Some(data) = attributes_of(id) else {
            first_error.get_or_insert_with(last_error);
            continue;
        };
        list.push((id.clone(), data.dwFileAttributes));
        proofs.push(ItemProof { identity: crate::undo::identity_of(id), created: ticks(data.ftCreationTime) });
        types.push(type_name_of(id, data.dwFileAttributes & 0x10 != 0, era));
        folders.push(Path::new(id).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
        first.get_or_insert_with(|| if name.is_empty() { Path::new(id).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default() } else { name.clone() });
    }
    if list.is_empty() {
        return Err(first_error.unwrap_or(plan::GONE));
    }
    let shared = |v: &[String]| v.iter().all(|t| t.eq_ignore_ascii_case(&v[0])).then(|| v[0].clone());
    let fat = volume_of(&list[0].0).1;
    let first = first.unwrap_or_default();
    Ok((
        Several { items: list, first, shared_type: shared(&types), shared_folder: shared(&folders), fat, icon: bevel_core::file_props::several_picture(era, depth) },
        proofs,
    ))
}

/// What a directory entry counts as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A folder: counted and gone into. Cloud folders (OneDrive, Dropbox, ProjFS and the like) are
    /// reparse points too, and are folders here: listing their entries downloads nothing.
    Folder,
    /// A real link to a folder (a junction, a symbolic link, a mount point): counted as one folder,
    /// never gone into (no loops, no other volumes); what it leads to is not counted.
    Link,
    /// A file (a link to a file too, with the size its entry gives).
    File,
}

/// FILE_ATTRIBUTE_REPARSE_POINT.
const REPARSE_POINT: u32 = 0x400;

/// What an entry with the attribute word `attrs` and the reparse tag `tag` (WIN32_FIND_DATAW's
/// dwReserved0, meaningful only for a reparse point) counts as. A link is a reparse point whose
/// tag is a name surrogate (IsReparseTagNameSurrogate: bit 0x20000000 of the tag): junctions and
/// mount points (0xA0000003), symbolic links (0xA000000C). Every other reparse point is what its
/// attributes say.
pub fn entry_kind(attrs: u32, tag: u32) -> Entry {
    if attrs & plan::FOLDER == 0 {
        Entry::File
    } else if attrs & REPARSE_POINT != 0 && tag & 0x2000_0000 != 0 {
        Entry::Link
    } else {
        Entry::Folder
    }
}

/// `path` in Windows' long form (`\\?\C:\...`, `\\?\UNC\server\share\...`), so a folder deeper
/// than 260 characters is still listed (as std::fs did).
fn long_form(path: &str) -> String {
    let p = path.replace('/', "\\");
    if p.starts_with("\\\\?\\") || p.starts_with("\\\\.\\") {
        p
    } else if let Some(rest) = p.strip_prefix("\\\\") {
        format!("\\\\?\\UNC\\{rest}")
    } else {
        format!("\\\\?\\{p}")
    }
}

fn name_of_entry(fd: &WIN32_FIND_DATAW) -> &[u16] {
    let n = fd.cFileName.iter().position(|&c| c == 0).unwrap_or(fd.cFileName.len());
    &fd.cFileName[..n]
}

fn size_of_entry(fd: &WIN32_FIND_DATAW) -> u64 {
    (u64::from(fd.nFileSizeHigh) << 32) | u64::from(fd.nFileSizeLow)
}

/// Lists `pattern` (a folder's `\*`, or one item's own path) with FindFirstFileExW, giving `each`
/// every entry but `.` and `..`: its name, attributes, reparse tag and size. `each` returns false
/// to stop. Nothing is opened: only the folder's entries are read.
fn find(pattern: &[u16], mut each: impl FnMut(&[u16], u32, u32, u64) -> bool) {
    let p: Vec<u16> = pattern.iter().copied().chain([0]).collect();
    let mut fd = WIN32_FIND_DATAW::default();
    // SAFETY: a null-terminated pattern and a correctly sized out-struct; the handle is closed below.
    let h = unsafe {
        FindFirstFileExW(p.as_ptr(), FindExInfoBasic, (&mut fd as *mut WIN32_FIND_DATAW).cast(), FindExSearchNameMatch, null(), FIND_FIRST_EX_LARGE_FETCH)
    };
    if h == INVALID_HANDLE_VALUE {
        return;
    }
    loop {
        let name = name_of_entry(&fd);
        let dots = name == [u16::from(b'.')] || name == [u16::from(b'.'), u16::from(b'.')];
        if !dots && !each(name, fd.dwFileAttributes, fd.dwReserved0, size_of_entry(&fd)) {
            break;
        }
        // SAFETY: the open search handle and the same out-struct.
        if unsafe { FindNextFileW(h, &mut fd) } == 0 {
            break;
        }
    }
    // SAFETY: the handle FindFirstFileExW gave.
    unsafe { FindClose(h) };
}

/// Counts `paths` (files and folders; folders with everything below them; real links inside
/// counted as one folder or file, never followed: `entry_kind`), telling `each` what is found so
/// far about every 100 ms and once at the end (`done`). Sizes are the directory entries' own.
/// Stops, telling nothing more, once `stop` is set. Never on a window's thread. The window's own
/// folder being a link: 0 files, 0 folders (what it leads to is not counted).
pub fn count(paths: &[String], stop: &AtomicBool, mut each: impl FnMut(Counted)) {
    let cluster = paths.first().map_or(4_096, |p| volume_of(p).0);
    let mut c = Counted::default();
    let mut last = Instant::now();
    // Folders still to list, in the long form, as Windows' own UTF-16 (a name that is no valid
    // text is still gone into).
    let mut stack: Vec<Vec<u16>> = Vec::new();
    // The window's own folder counts its contents only; several items count themselves too.
    let alone = paths.len() == 1;
    for p in paths {
        let p: Vec<u16> = long_form(p.trim_end_matches(['\\', '/'])).encode_utf16().collect();
        let mut own = None;
        find(&p, |_, attrs, tag, size| {
            own = Some((attrs, tag, size));
            false
        });
        let Some((attrs, tag, size)) = own else { continue };
        match entry_kind(attrs, tag) {
            Entry::Folder => {
                if !alone {
                    c.folders += 1;
                }
                stack.push(p);
            }
            Entry::Link => {
                if !alone {
                    c.folders += 1;
                }
            }
            Entry::File => {
                c.files += 1;
                c.bytes += size;
                c.on_disk += rounded(size, cluster);
            }
        }
    }
    while let Some(dir) = stack.pop() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let pattern: Vec<u16> = dir.iter().copied().chain("\\*".encode_utf16()).collect();
        find(&pattern, |name, attrs, tag, size| {
            if stop.load(Ordering::SeqCst) {
                return false;
            }
            match entry_kind(attrs, tag) {
                Entry::Folder => {
                    c.folders += 1;
                    stack.push(dir.iter().copied().chain([u16::from(b'\\')]).chain(name.iter().copied()).collect());
                }
                Entry::Link => c.folders += 1,
                Entry::File => {
                    c.files += 1;
                    c.bytes += size;
                    c.on_disk += rounded(size, cluster);
                }
            }
            if last.elapsed() >= Duration::from_millis(100) {
                last = Instant::now();
                each(c);
            }
            true
        });
    }
    if stop.load(Ordering::SeqCst) {
        return;
    }
    c.done = true;
    each(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, kind: ItemKind) -> Target {
        Target { id: id.into(), name: String::new(), kind }
    }

    /// The one rule: Shift or a style without the classic window: Windows' own for everything;
    /// else Bevel95's for files and folders, Windows' for shortcuts, drives, the Recycle Bin's
    /// items and the look's own icons.
    #[test]
    fn properties_go_where_the_rule_says() {
        let all = vec![
            t("C:\\a\\b.txt", ItemKind::File),
            t("C:\\a\\c", ItemKind::Folder),
            t("C:\\a\\d.lnk", ItemKind::File),
            t("C:\\a\\e.URL", ItemKind::File),
            t("C:\\", ItemKind::Drive),
            t("C:\\", ItemKind::Folder),
            t("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", ItemKind::System(bevel_core::desktop_icons::System::MyComputer)),
            t("C:\\$Recycle.Bin\\S-1\\$R1.txt", ItemKind::File),
        ];
        let (mine, theirs) = split(&all, true, false);
        assert_eq!(mine.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["C:\\a\\b.txt", "C:\\a\\c"]);
        assert_eq!(theirs.len(), 6);
        let (mine, theirs) = split(&all, true, true);
        assert!(mine.is_empty() && theirs.len() == all.len(), "Shift: Windows' own for anything");
        let (mine, _) = split(&all, false, false);
        assert!(mine.is_empty(), "XP and 7: Windows' own");
    }

    #[test]
    fn the_hand_over_text_reads_back() {
        let targets = vec![Target { id: "C:\\a\\b.txt".into(), name: "b".into(), kind: ItemKind::File }, Target { id: "C:\\a\\c".into(), name: "c".into(), kind: ItemKind::Folder }];
        let arg = arg_of(&targets, true);
        assert_eq!(parse_arg(&arg), Some((true, vec![("C:\\a\\b.txt".into(), "b".into()), ("C:\\a\\c".into(), "c".into())])));
        assert_eq!(parse_arg("C:\\x"), None);
        assert_eq!(parse_arg(&format!("{ARG}m")), None);
    }

    #[test]
    fn a_file_time_becomes_its_civil_date() {
        // 2026-12-06 21:24:06 (a Sunday): seconds since 1970, then since 1601.
        let secs: u64 = 1_796_592_246 + 11_644_473_600;
        let st = system_time(secs * 10_000_000);
        assert_eq!((st.wYear, st.wMonth, st.wDay, st.wDayOfWeek, st.wHour, st.wMinute, st.wSecond), (2026, 12, 6, 0, 21, 24, 6));
        let st = system_time(11_644_473_600 * 10_000_000);
        assert_eq!((st.wYear, st.wMonth, st.wDay, st.wDayOfWeek), (1970, 1, 1, 4));
        assert_eq!(rounded(15, 16_384), 16_384);
        assert_eq!(rounded(0, 4_096), 0);
    }

    /// Counting a scratch folder of the test's own; a stop is heard at once.
    #[test]
    fn a_folder_is_counted_and_can_be_stopped() {
        let dir = crate::log::installed_dir().join("file-props-count");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Inner")).unwrap();
        // (Not .txt names: the data files' list test reads every such name in the source as one.)
        for (n, len) in [("a.tst", 3usize), ("b.tst", 5), ("Inner\\c.tst", 7)] {
            std::fs::write(dir.join(n), vec![b'x'; len]).unwrap();
        }
        let stop = AtomicBool::new(false);
        let mut last = Counted::default();
        count(&[dir.to_string_lossy().into_owned()], &stop, |c| last = c);
        assert_eq!((last.files, last.folders, last.bytes, last.done), (3, 1, 15, true));
        stop.store(true, Ordering::SeqCst);
        let mut told = false;
        count(&[dir.to_string_lossy().into_owned()], &stop, |_| told = true);
        assert!(!told, "a stopped count tells nothing");
        // Attributes: only the box changed, after the item is found to be the same.
        let f = dir.join("a.tst").to_string_lossy().into_owned();
        let proof = proof_of(&f).unwrap();
        let before = attributes_now(&f).unwrap();
        assert_eq!(set_attributes(&f, before, before | 0x1, &proof), Ok(()));
        assert_eq!(attributes_now(&f).unwrap() & 0x1, 0x1);
        assert_eq!(set_attributes(&f, before | 0x1, before, &proof), Ok(()));
        assert_eq!(attributes_now(&f).unwrap() & 0x1, 0);
        // Another item in its place: refused.
        std::fs::remove_file(&f).unwrap();
        std::fs::write(&f, b"new").unwrap();
        let other = ItemProof { identity: proof.identity, created: proof.created.wrapping_sub(1) };
        if proof.identity.is_some() {
            assert_eq!(set_attributes(&f, 0, 0x1, &proof), Err(2), "a new file of the same name is another item");
        }
        assert_eq!(set_attributes(&dir.join("gone.tst").to_string_lossy(), 0, 1, &other), Err(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A junction inside a folder counts as one folder and is not gone into; the window's own
    /// folder being a junction counts 0 and 0 (the review of 2026-12-07, findings 4 and 8).
    #[test]
    fn a_junction_is_one_folder_never_followed() {
        let dir = crate::log::installed_dir().join("file-props-junction");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Counted").join("Inner")).unwrap();
        std::fs::create_dir_all(dir.join("Elsewhere")).unwrap();
        for (n, len) in [("Counted\\a.tst", 3usize), ("Counted\\Inner\\b.tst", 5), ("Elsewhere\\c.tst", 7), ("Elsewhere\\d.tst", 11)] {
            std::fs::write(dir.join(n), vec![b'x'; len]).unwrap();
        }
        let link = dir.join("Counted").join("Link");
        // mklink /J needs no rights; the console started without a window (`quiet`).
        let made = crate::quiet::command("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(dir.join("Elsewhere"))
            .stdout(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        assert!(made, "the junction could be made");
        let stop = AtomicBool::new(false);
        let mut last = Counted::default();
        count(&[dir.join("Counted").to_string_lossy().into_owned()], &stop, |c| last = c);
        assert_eq!((last.files, last.folders, last.bytes, last.done), (2, 2, 8, true), "Inner and the junction; c and d not counted");
        count(&[link.to_string_lossy().into_owned()], &stop, |c| last = c);
        assert_eq!((last.files, last.folders, last.bytes, last.done), (0, 0, 0, true), "a link's target is not counted");
        // Several items: the junction itself is one folder.
        count(&[link.to_string_lossy().into_owned(), dir.join("Counted\\a.tst").to_string_lossy().into_owned()], &stop, |c| last = c);
        assert_eq!((last.files, last.folders, last.bytes), (1, 1, 3));
        // The link goes, its target stays.
        let _ = std::fs::remove_dir(&link);
        assert!(dir.join("Elsewhere\\c.tst").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_links_are_told_from_cloud_folders() {
        const D: u32 = 0x10;
        const R: u32 = 0x400;
        assert_eq!(entry_kind(D | R, 0xA000_0003), Entry::Link, "a junction or mount point");
        assert_eq!(entry_kind(D | R, 0xA000_000C), Entry::Link, "a symbolic link");
        assert_eq!(entry_kind(D | R, 0x9000_001A), Entry::Folder, "a cloud files folder (no name surrogate)");
        assert_eq!(entry_kind(D | R, 0x9000_001C), Entry::Folder, "ProjFS");
        assert_eq!(entry_kind(D, 0xA000_0003), Entry::Folder, "the tag means nothing without the reparse bit");
        assert_eq!(entry_kind(R, 0xA000_000C), Entry::File, "a link to a file is a file");
        assert_eq!(entry_kind(0x20, 0), Entry::File);
        assert_eq!(long_form("C:\\a\\b"), "\\\\?\\C:\\a\\b");
        assert_eq!(long_form("\\\\server\\share\\x"), "\\\\?\\UNC\\server\\share\\x");
        assert_eq!(long_form("\\\\?\\C:\\a"), "\\\\?\\C:\\a");
    }

    /// The receiver of a hand-over repeats the routing test (finding 10).
    #[test]
    fn a_handed_over_path_is_routed_again() {
        assert_eq!(handed("C:\\a\\b.txt"), Handed::Ours);
        assert_eq!(handed("\\\\server\\share\\b.txt"), Handed::Ours, "network items as the folder windows: read off the window's thread");
        assert_eq!(handed("C:\\"), Handed::Windows(ItemKind::Drive));
        assert_eq!(handed("C:\\$Recycle.Bin\\S-1\\$R1.txt"), Handed::Windows(ItemKind::File));
        // (Not a bare .txt name: the data files' list test reads every such name in the source as one.)
        assert_eq!(handed("b.tst"), Handed::Dropped);
        assert_eq!(handed("..\\b.txt"), Handed::Dropped);
        assert_eq!(handed(""), Handed::Dropped);
        assert_eq!(handed("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), Handed::Dropped);
        assert!(is_shortcut_file("C:\\a\\b.LNK", 0x20));
        assert!(is_shortcut_file("C:\\a\\b.url", 0x20));
        assert!(!is_shortcut_file("C:\\a\\b.lnk", 0x10), "a folder of that name is a folder");
        assert!(!is_shortcut_file("C:\\a\\b.txt", 0x20));
    }

    #[test]
    fn windows_words_come_without_rusts_tail() {
        assert_eq!(error_words(5), "Access is denied.");
        assert!(!error_words(2).contains("os error"));
        // Online-only files are not opened for their version information.
        assert!(reads_version(0x20));
        assert!(!reads_version(0x20 | 0x40_0000));
        assert!(!reads_version(0x20 | 0x4_0000));
        assert!(!reads_version(0x20 | 0x1000));
        assert!(!reads_version(0x10));
    }
}
