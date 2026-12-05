//! Windows' own Recycle Bin, read and changed only through the shell's documented namespace: the
//! Recycle Bin's folder object (`CSIDL_BITBUCKET`), its items' details (`IShellFolder2::
//! GetDetailsEx`) and the shell's own verbs on its items (`undelete` = Restore, `delete` = delete
//! for good), and `SHEmptyRecycleBinW` for Empty Recycle Bin. Nothing here reads the
//! `$Recycle.Bin` folders or their index files, and nothing deletes or moves a file itself.
//!
//! An item is known by the shell's own identity for it: its parsing name (`SHGDN_FORPARSING`, the
//! Recycle Bin's own name for that one deleted item, unique however many items share a display
//! name), kept with the prefix `ID_PREFIX` so that no code that takes an id for a path can ever
//! open, copy or delete it as a file. A command is carried out only on the items whose identity is
//! still in the Recycle Bin when it runs; if any is gone, the whole command is refused.
//!
//! Every call here is made off the window's thread (the folder program's reading threads and its
//! file jobs, `file_ops::on_thread`), with COM made usable on that thread.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{FILETIME, PROPERTYKEY};
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Variant::{VARIANT, VariantClear};
use windows_sys::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows_sys::Win32::UI::Shell::{
    CMF_NORMAL, CMINVOKECOMMANDINFO, CSIDL_BITBUCKET, SHCONTF_FOLDERS, SHCONTF_INCLUDEHIDDEN, SHCONTF_NONFOLDERS, SHGDN_FORPARSING,
    SHGDN_INFOLDER, SHGetDesktopFolder, SHGetFolderLocation, StrRetToBufW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, HMENU};
use windows_sys::core::{GUID, HRESULT};

use crate::com::{method, release};
use crate::log::log;

/// Every Recycle Bin item's id begins so: an id is never a path any file code would act on.
pub const ID_PREFIX: &str = "::recycled::";

/// The Recycle Bin's own place id (the desktop's and the folder program's).
pub const BIN_ID: &str = "::recycle-bin";

/// One item of the Recycle Bin, as the shell describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinItem {
    /// `ID_PREFIX` + the shell's parsing name for the item.
    pub id: String,
    /// Its name as the Recycle Bin shows it (Explorer's rule for extensions).
    pub name: String,
    /// The folder it was deleted from (the "Original Location" column).
    pub origin: String,
    /// When it was deleted, a FILETIME in local time (0: not known).
    pub deleted: u64,
    /// Its size in bytes (a folder: as the shell gives it, often 0).
    pub size: u64,
    pub folder: bool,
    /// The shell's own type name for it (the look may give its own instead).
    pub type_text: String,
    /// Its file's ending, lower case, without the dot (empty for a folder or none).
    pub extension: String,
}

impl BinItem {
    /// The shell's parsing name inside the id.
    pub fn parsing_name(&self) -> &str {
        parsing_of(&self.id).unwrap_or("")
    }
}

/// The parsing name an id holds, if it is a Recycle Bin item's id.
pub fn parsing_of(id: &str) -> Option<&str> {
    id.strip_prefix(ID_PREFIX)
}

/// Whether `id` is a Recycle Bin item's.
pub fn is_bin_item(id: &str) -> bool {
    id.starts_with(ID_PREFIX)
}

const IID_SHELL_FOLDER: GUID = GUID::from_u128(0x000214E6_0000_0000_C000_000000000046);
const IID_SHELL_FOLDER2: GUID = GUID::from_u128(0x93F2F68C_1D1B_11D3_A30E_00C04F79ABD1);
const IID_CONTEXT_MENU: GUID = GUID::from_u128(0x000214E4_0000_0000_C000_000000000046);
/// IUnknown's QueryInterface; IShellFolder's EnumObjects, BindToObject, GetAttributesOf,
/// GetUIObjectOf, GetDisplayNameOf; IShellFolder2's GetDetailsEx; IEnumIDList's Next;
/// IContextMenu's QueryContextMenu and InvokeCommand.
const QUERY_INTERFACE: usize = 0;
const ENUM_OBJECTS: usize = 4;
const BIND_TO_OBJECT: usize = 5;
const GET_ATTRIBUTES_OF: usize = 9;
const GET_UI_OBJECT_OF: usize = 10;
const GET_DISPLAY_NAME_OF: usize = 11;
const GET_DETAILS_EX: usize = 17;
const NEXT: usize = 3;
const QUERY_CONTEXT_MENU: usize = 3;
const INVOKE_COMMAND: usize = 4;
type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type EnumObjects = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut *mut c_void) -> HRESULT;
type BindToObject = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type GetAttributesOf = unsafe extern "system" fn(*mut c_void, u32, *const *const ITEMIDLIST, *mut u32) -> HRESULT;
type GetUiObjectOf =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const *const ITEMIDLIST, *const GUID, *mut u32, *mut *mut c_void) -> HRESULT;
type GetDisplayNameOf = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, u32, *mut STRRET) -> HRESULT;
type GetDetailsEx = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, *const PROPERTYKEY, *mut VARIANT) -> HRESULT;
type Next = unsafe extern "system" fn(*mut c_void, u32, *mut *mut ITEMIDLIST, *mut u32) -> HRESULT;
type QueryContextMenu = unsafe extern "system" fn(*mut c_void, HMENU, u32, u32, u32, u32) -> HRESULT;
type InvokeCommand = unsafe extern "system" fn(*mut c_void, *const CMINVOKECOMMANDINFO) -> HRESULT;

/// SFGAO_FOLDER (Win32::System::SystemServices, a feature this crate does not take for one value).
const SFGAO_FOLDER: u32 = 0x2000_0000;
/// CMINVOKECOMMANDINFO's mask: the work done before InvokeCommand returns (so a file job counts
/// until it is done).
const CMIC_MASK_NOASYNC: u32 = 0x0000_0100;

/// The Recycle Bin's own columns, as the shell documents them (shell's SCID_OriginalLocation and
/// SCID_DateDeleted: FMTID_Displaced, pids 2 and 3), and the system's Size and Item Type Text.
const KEY_ORIGIN: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871), pid: 2 };
const KEY_DELETED: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871), pid: 3 };
const KEY_SIZE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), pid: 12 };
const KEY_TYPE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), pid: 4 };

/// VARIANT types read here.
const VT_I4: u16 = 3;
const VT_DATE: u16 = 7;
const VT_BSTR: u16 = 8;
const VT_UI4: u16 = 19;
const VT_I8: u16 = 20;
const VT_UI8: u16 = 21;
const VT_FILETIME: u16 = 64;

/// The Recycle Bin's shell folder (an IShellFolder reference the caller releases), or null.
///
/// # Safety
/// COM must be usable on the calling thread.
unsafe fn open_bin() -> *mut c_void {
    // SAFETY: documented calls through their tables; every reference made here is let go or
    // handed back.
    unsafe {
        let mut desktop: *mut c_void = null_mut();
        if SHGetDesktopFolder(&mut desktop) < 0 || desktop.is_null() {
            return null_mut();
        }
        let mut pidl: *mut ITEMIDLIST = null_mut();
        let mut bin: *mut c_void = null_mut();
        if SHGetFolderLocation(null_mut(), CSIDL_BITBUCKET as i32, null_mut(), 0, &mut pidl) >= 0 && !pidl.is_null() {
            method::<BindToObject>(desktop, BIND_TO_OBJECT)(desktop, pidl, null_mut(), &IID_SHELL_FOLDER, &mut bin);
            CoTaskMemFree(pidl as *const c_void);
        }
        release(desktop);
        bin
    }
}

/// A STRRET as text.
///
/// # Safety
/// `name` must come from GetDisplayNameOf for `child`.
unsafe fn text_of(name: &mut STRRET, child: *const ITEMIDLIST) -> Option<String> {
    let mut buf = [0u16; 1024];
    // SAFETY: as the caller promises; the buffer's length is given.
    if unsafe { StrRetToBufW(name, child, buf.as_mut_ptr(), buf.len() as u32) } < 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// Every child of the Recycle Bin with its parsing name: the item lists are the caller's to free.
///
/// # Safety
/// `bin` must be the Recycle Bin's live IShellFolder.
unsafe fn children(bin: *mut c_void) -> Option<Vec<(*mut ITEMIDLIST, String)>> {
    // SAFETY: as the caller promises.
    unsafe {
        let mut list: *mut c_void = null_mut();
        let flags = (SHCONTF_FOLDERS | SHCONTF_NONFOLDERS | SHCONTF_INCLUDEHIDDEN) as u32;
        let hr = method::<EnumObjects>(bin, ENUM_OBJECTS)(bin, null_mut(), flags, &mut list);
        if hr < 0 {
            return None;
        }
        let mut out = Vec::new();
        // S_FALSE with no list: an empty Recycle Bin.
        if list.is_null() {
            return Some(out);
        }
        loop {
            let mut child: *mut ITEMIDLIST = null_mut();
            let mut got = 0u32;
            if method::<Next>(list, NEXT)(list, 1, &mut child, &mut got) != 0 || got == 0 || child.is_null() {
                break;
            }
            let mut name = STRRET::default();
            let parsed = if method::<GetDisplayNameOf>(bin, GET_DISPLAY_NAME_OF)(bin, child, SHGDN_FORPARSING, &mut name) >= 0 {
                text_of(&mut name, child)
            } else {
                None
            };
            match parsed.filter(|p| !p.is_empty()) {
                Some(p) => out.push((child, p)),
                None => CoTaskMemFree(child as *const c_void),
            }
        }
        release(list);
        Some(out)
    }
}

/// A VARIANT's text, if it holds one.
fn variant_text(v: &VARIANT) -> Option<String> {
    // SAFETY: the union member read is the one its type names.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        if inner.vt != VT_BSTR || inner.Anonymous.bstrVal.is_null() {
            return None;
        }
        let p = inner.Anonymous.bstrVal;
        let len = windows_sys::Win32::Foundation::SysStringLen(p) as usize;
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)))
    }
}

/// A VARIANT's number, if it holds one.
fn variant_number(v: &VARIANT) -> Option<u64> {
    // SAFETY: the union member read is the one its type names.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_UI8 | VT_I8 => Some(inner.Anonymous.ullVal),
            VT_UI4 | VT_I4 => Some(u64::from(inner.Anonymous.lVal as u32)),
            _ => None,
        }
    }
}

/// A VARIANT's time as a local FILETIME. The shell gives Date Deleted as a VT_DATE in UTC (tried
/// on this PC: five hours off local time otherwise), a VT_FILETIME is in UTC too.
fn variant_time(v: &VARIANT) -> Option<u64> {
    // SAFETY: the union member read is the one its type names; plain conversions.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_DATE | VT_FILETIME => {
                let utc = if inner.vt == VT_DATE { ole_date_to_filetime(inner.Anonymous.date)? } else { inner.Anonymous.ullVal };
                let ft = FILETIME { dwLowDateTime: utc as u32, dwHighDateTime: (utc >> 32) as u32 };
                let mut local = FILETIME::default();
                (FileTimeToLocalFileTime(&ft, &mut local) != 0)
                    .then(|| (u64::from(local.dwHighDateTime) << 32) | u64::from(local.dwLowDateTime))
            }
            _ => None,
        }
    }
}

/// An OLE automation date (days since 1899-12-30, the fraction the time of day; never before it
/// here) as a FILETIME (100 ns steps since 1601-01-01, 109,205 days earlier), to the millisecond.
pub fn ole_date_to_filetime(date: f64) -> Option<u64> {
    if !date.is_finite() || date < 0.0 {
        return None;
    }
    let ms = ((date + 109_205.0) * 86_400_000.0).round();
    Some(ms as u64 * 10_000)
}

/// One detail of `child` by its key, handed to `f`.
///
/// # Safety
/// `folder2` must be the Recycle Bin's live IShellFolder2 and `child` one of its item lists.
unsafe fn detail<T>(folder2: *mut c_void, child: *const ITEMIDLIST, key: &PROPERTYKEY, f: impl FnOnce(&VARIANT) -> Option<T>) -> Option<T> {
    // SAFETY: as the caller promises; the VARIANT is cleared after it is read.
    unsafe {
        let mut v = VARIANT::default();
        if method::<GetDetailsEx>(folder2, GET_DETAILS_EX)(folder2, child, key, &mut v) < 0 {
            return None;
        }
        let out = f(&v);
        VariantClear(&mut v);
        out
    }
}

/// A file's ending from the parsing name (the item's own file in the Recycle Bin keeps it).
pub fn ending_of(parsing: &str) -> String {
    let name = parsing.rsplit(['\\', '/']).next().unwrap_or("");
    match name.rfind('.') {
        Some(k) if k > 0 && k + 1 < name.len() => name[k + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// Everything in the Recycle Bin now, as the shell describes it. `None` when the Recycle Bin
/// could not be read at all (a reader then keeps what it showed). Off the window's thread.
pub fn read() -> Option<Vec<BinItem>> {
    crate::com::init();
    // SAFETY: COM objects through their documented tables; every reference and item list made
    // here is let go before the return.
    unsafe {
        let bin = open_bin();
        if bin.is_null() {
            log("Recycle Bin: its shell folder could not be opened");
            return None;
        }
        let mut folder2: *mut c_void = null_mut();
        method::<QueryInterface>(bin, QUERY_INTERFACE)(bin, &IID_SHELL_FOLDER2, &mut folder2);
        let Some(kids) = children(bin) else {
            if !folder2.is_null() {
                release(folder2);
            }
            release(bin);
            log("Recycle Bin: its items could not be listed");
            return None;
        };
        let mut out = Vec::with_capacity(kids.len());
        for (child, parsing) in kids {
            let c = child as *const ITEMIDLIST;
            let mut name = STRRET::default();
            let shown = if method::<GetDisplayNameOf>(bin, GET_DISPLAY_NAME_OF)(bin, c, SHGDN_INFOLDER, &mut name) >= 0 {
                text_of(&mut name, c)
            } else {
                None
            };
            let mut attributes = SFGAO_FOLDER;
            let folder = method::<GetAttributesOf>(bin, GET_ATTRIBUTES_OF)(bin, 1, &c, &mut attributes) >= 0 && attributes & SFGAO_FOLDER != 0;
            let (origin, deleted, size, type_text) = if folder2.is_null() {
                (String::new(), 0, 0, String::new())
            } else {
                (
                    detail(folder2, c, &KEY_ORIGIN, variant_text).unwrap_or_default(),
                    detail(folder2, c, &KEY_DELETED, variant_time).unwrap_or(0),
                    detail(folder2, c, &KEY_SIZE, variant_number).unwrap_or(0),
                    detail(folder2, c, &KEY_TYPE, variant_text).unwrap_or_default(),
                )
            };
            let extension = if folder { String::new() } else { ending_of(&parsing) };
            out.push(BinItem {
                id: format!("{ID_PREFIX}{parsing}"),
                name: shown.unwrap_or_default(),
                origin,
                deleted,
                size,
                folder,
                type_text,
                extension,
            });
            CoTaskMemFree(child as *const c_void);
        }
        if !folder2.is_null() {
            release(folder2);
        }
        release(bin);
        Some(out)
    }
}

/// What a command on Recycle Bin items did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Carried out on every item named (Windows' answer).
    Done(HRESULT),
    /// One or more of the items named are no longer in the Recycle Bin (restored, deleted or
    /// emptied elsewhere meanwhile): nothing was done.
    Gone { asked: usize, found: usize },
    /// The Recycle Bin could not be read, or gave no menu: nothing was done.
    Failed,
    /// Nothing was named.
    Nothing,
}

/// Restore (the shell's `undelete` verb: each item back to its original place; Windows makes a
/// folder that is gone again and asks before a file that took the name is replaced).
pub fn restore(ids: &[String]) -> Outcome {
    act(ids, Work::Verb(b"undelete\0"))
}

/// Delete for good, after the look's own question: Windows' file machinery (`IFileOperation`'s
/// DeleteItems on the items' own data object, without FOF_ALLOWUNDO, with FOF_NOCONFIRMATION so
/// Windows does not ask a second time; its progress window and its error messages stay). The
/// shell's own `delete` verb was tried first: it asks Windows' own question whatever the caller
/// says (CMIC_MASK_FLAG_NO_UI is not honoured). This deletes the items for good.
pub fn delete_for_good(ids: &[String]) -> Outcome {
    act(ids, Work::DeleteForGood)
}

/// Windows' own Properties of the items (the shell's `properties` verb on them).
pub fn properties(ids: &[String]) -> Outcome {
    act(ids, Work::Verb(b"properties\0"))
}

/// What `act` does with the items once they are all found.
enum Work {
    Verb(&'static [u8]),
    DeleteForGood,
}

const CLSID_FILE_OPERATION: GUID = GUID::from_u128(0x3AD05575_8857_4850_9277_11B85BDB8E09);
const IID_FILE_OPERATION: GUID = GUID::from_u128(0x947AAB5F_0A5C_4C13_B4D6_4BF7836FC9F8);
const IID_DATA_OBJECT: GUID = GUID::from_u128(0x0000010E_0000_0000_C000_000000000046);
/// IFileOperation's SetOperationFlags, DeleteItems, PerformOperations, GetAnyOperationsAborted.
const SET_OPERATION_FLAGS: usize = 5;
const DELETE_ITEMS: usize = 19;
const PERFORM_OPERATIONS: usize = 21;
type SetOperationFlags = unsafe extern "system" fn(*mut c_void, u32) -> HRESULT;
type DeleteItems = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT;
type PerformOperations = unsafe extern "system" fn(*mut c_void) -> HRESULT;
/// FOF_NOCONFIRMATION (Windows' own question: Bevel95 asked the look's), FOF_NOCONFIRMMKDIR.
const DELETE_FLAGS: u32 = 0x0010 | 0x0200;

/// The items (`picked`, children of `bin`) deleted for good through IFileOperation.
///
/// # Safety
/// `bin` must be the Recycle Bin's live IShellFolder and `picked` its children.
unsafe fn delete_items(bin: *mut c_void, picked: &[*const ITEMIDLIST]) -> HRESULT {
    use windows_sys::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    // SAFETY: as the caller promises; every reference made here is let go.
    unsafe {
        let mut data: *mut c_void = null_mut();
        let hr = method::<GetUiObjectOf>(bin, GET_UI_OBJECT_OF)(bin, null_mut(), picked.len() as u32, picked.as_ptr(), &IID_DATA_OBJECT, null_mut(), &mut data);
        if hr < 0 || data.is_null() {
            return if hr < 0 { hr } else { -1 };
        }
        let mut op: *mut c_void = null_mut();
        let hr = CoCreateInstance(&CLSID_FILE_OPERATION, null_mut(), CLSCTX_ALL, &IID_FILE_OPERATION, &mut op);
        if hr < 0 || op.is_null() {
            release(data);
            return if hr < 0 { hr } else { -1 };
        }
        let mut hr = method::<SetOperationFlags>(op, SET_OPERATION_FLAGS)(op, DELETE_FLAGS);
        if hr >= 0 {
            hr = method::<DeleteItems>(op, DELETE_ITEMS)(op, data);
        }
        if hr >= 0 {
            hr = method::<PerformOperations>(op, PERFORM_OPERATIONS)(op);
        }
        release(op);
        release(data);
        hr
    }
}

/// Which of `wanted` (parsing names) are among `present`: `Some` with them in `wanted`'s order
/// only when every one is there (an item gone refuses the whole command).
pub fn all_present<'a>(wanted: &[&'a str], present: &[&str]) -> Option<Vec<&'a str>> {
    let mut out = Vec::new();
    for w in wanted {
        if !present.iter().any(|p| p.eq_ignore_ascii_case(w)) {
            return None;
        }
        if !out.iter().any(|o: &&str| o.eq_ignore_ascii_case(w)) {
            out.push(*w);
        }
    }
    Some(out)
}

fn act(ids: &[String], work: Work) -> Outcome {
    let changes = !matches!(work, Work::Verb(v) if v == b"properties\0");
    let outcome = act_now(ids, work);
    // The program's after-change hook (its windows read again), as after every file command.
    if changes && matches!(outcome, Outcome::Done(_)) {
        crate::file_ops::changed();
    }
    outcome
}

fn act_now(ids: &[String], work: Work) -> Outcome {
    let wanted: Vec<&str> = ids.iter().filter_map(|i| parsing_of(i)).collect();
    if wanted.is_empty() {
        return Outcome::Nothing;
    }
    crate::com::init();
    let word = match work {
        Work::Verb(verb) => String::from_utf8_lossy(&verb[..verb.len() - 1]).into_owned(),
        Work::DeleteForGood => "delete for good".to_string(),
    };
    // SAFETY: COM objects through their documented tables; every reference, item list and menu
    // made here is let go.
    unsafe {
        let bin = open_bin();
        if bin.is_null() {
            log(&format!("Recycle Bin {word}: its shell folder could not be opened; nothing done"));
            return Outcome::Failed;
        }
        let Some(kids) = children(bin) else {
            release(bin);
            log(&format!("Recycle Bin {word}: its items could not be listed; nothing done"));
            return Outcome::Failed;
        };
        let present: Vec<&str> = kids.iter().map(|(_, p)| p.as_str()).collect();
        let outcome = match all_present(&wanted, &present) {
            None => {
                let found = wanted.iter().filter(|w| present.iter().any(|p| p.eq_ignore_ascii_case(w))).count();
                log(&format!("Recycle Bin {word}: {} of {} item(s) are no longer there; nothing done", wanted.len() - found, wanted.len()));
                Outcome::Gone { asked: wanted.len(), found }
            }
            Some(chosen) => {
                let picked: Vec<*const ITEMIDLIST> = chosen
                    .iter()
                    .filter_map(|w| kids.iter().find(|(_, p)| p.eq_ignore_ascii_case(w)).map(|(c, _)| *c as *const ITEMIDLIST))
                    .collect();
                if let Work::DeleteForGood = work {
                    let hr = delete_items(bin, &picked);
                    log(&format!("Recycle Bin {word} of {} item(s): 0x{hr:08X}", picked.len()));
                    for (c, _) in kids {
                        CoTaskMemFree(c as *const c_void);
                    }
                    release(bin);
                    return if hr < 0 { Outcome::Failed } else { Outcome::Done(hr) };
                }
                let Work::Verb(verb) = work else { unreachable!() };
                let mut menu: *mut c_void = null_mut();
                let hr = method::<GetUiObjectOf>(bin, GET_UI_OBJECT_OF)(bin, null_mut(), picked.len() as u32, picked.as_ptr(), &IID_CONTEXT_MENU, null_mut(), &mut menu);
                if hr < 0 || menu.is_null() {
                    log(&format!("Recycle Bin {word}: no menu for the items (0x{hr:08X}); nothing done"));
                    Outcome::Failed
                } else {
                    let popup = CreatePopupMenu();
                    method::<QueryContextMenu>(menu, QUERY_CONTEXT_MENU)(menu, popup, 0, 1, 0x7FFF, CMF_NORMAL);
                    let info = CMINVOKECOMMANDINFO {
                        cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                        fMask: CMIC_MASK_NOASYNC,
                        lpVerb: verb.as_ptr(),
                        nShow: 1,
                        ..Default::default()
                    };
                    let hr = method::<InvokeCommand>(menu, INVOKE_COMMAND)(menu, &info);
                    log(&format!("Recycle Bin {word} of {} item(s): 0x{hr:08X}", picked.len()));
                    if !popup.is_null() {
                        DestroyMenu(popup);
                    }
                    release(menu);
                    Outcome::Done(hr)
                }
            }
        };
        for (c, _) in kids {
            CoTaskMemFree(c as *const c_void);
        }
        release(bin);
        outcome
    }
}

/// How many items the Recycle Bin holds (SHQueryRecycleBin, the documented count).
pub fn count() -> i64 {
    crate::file_ops::recycle_bin_count()
}

/// What Empty Recycle Bin would remove: every item the Recycle Bin holds now (the shell's own
/// list). Empty itself takes no list: Windows empties the whole Recycle Bin. The tests use this
/// seam to see that their own test items are among what would go, without emptying anything.
pub fn would_empty() -> Option<Vec<BinItem>> {
    read()
}

/// Empty Recycle Bin through `empty` (the real one is `SHEmptyRecycleBinW` without Windows' own
/// question, `file_ops::empty_recycle_bin`); the tests give their own and never empty this PC's.
pub fn empty_with(empty: impl FnOnce() -> HRESULT) -> HRESULT {
    let hr = empty();
    log(&format!("Empty Recycle Bin: 0x{hr:08X}"));
    hr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_never_a_path() {
        let id = format!("{ID_PREFIX}C:\\$Recycle.Bin\\S-1\\$RABC.txt");
        assert!(is_bin_item(&id));
        assert_eq!(parsing_of(&id), Some("C:\\$Recycle.Bin\\S-1\\$RABC.txt"));
        assert!(!std::path::Path::new(&id).exists());
        assert!(!is_bin_item("C:\\a.txt"));
        assert_eq!(ending_of("C:\\$Recycle.Bin\\S-1\\$RABC.TXT"), "txt");
        assert_eq!(ending_of("C:\\$Recycle.Bin\\S-1\\$RABC"), "");
    }

    /// Identity: a command names its items by the shell's parsing names; one gone refuses all.
    #[test]
    fn an_item_gone_refuses_the_whole_command() {
        let present = ["C:\\$R\\$R1.txt", "C:\\$R\\$R2.txt"];
        assert_eq!(all_present(&["C:\\$R\\$R1.txt"], &present), Some(vec!["C:\\$R\\$R1.txt"]));
        assert_eq!(all_present(&["C:\\$R\\$R1.txt", "C:\\$R\\$R3.txt"], &present), None);
        // Two items of the same display name from two folders are two parsing names: each its own.
        assert_eq!(all_present(&["c:\\$r\\$r2.TXT", "C:\\$R\\$R2.txt"], &present), Some(vec!["c:\\$r\\$r2.TXT"]));
    }

    #[test]
    fn an_ole_date_becomes_a_filetime() {
        // 1899-12-30 00:00 is 109,205 days after 1601-01-01; 2026-12-05 12:00 is 46,361.5.
        assert_eq!(ole_date_to_filetime(0.0), Some(109_205 * 864_000_000_000));
        let ft = ole_date_to_filetime(46_361.5).unwrap();
        assert_eq!(ft, bevel_core::desktop_icons::local_filetime(2026, 12, 5, 12, 0));
        assert_eq!(ole_date_to_filetime(-1.0), None);
    }

    #[test]
    fn empty_goes_only_through_the_seam_given() {
        let mut called = false;
        let hr = empty_with(|| {
            called = true;
            0
        });
        assert!(called);
        assert_eq!(hr, 0);
    }
}
