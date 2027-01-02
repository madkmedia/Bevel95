//! What a shortcut points at, as it stands in the shortcut (moved here from the bar's Quick Search
//! for the folder program's readers too: the icon pack, `bevel_core::icon_pack`).

use std::ffi::c_void;
use std::ptr::null_mut;

use crate::com::{method, release};
use crate::util::wide;
/// What a shortcut was found to point at.
pub enum Link {
    /// A file or folder, as the shortcut names it, and whether the shortcut recorded it as a
    /// folder (the target's attributes kept in the shortcut when it was made).
    Path { path: String, folder: bool },
    /// Windows Installer's advertised shortcut (SLDF_HAS_DARWINID): a program of an installed
    /// package.
    Advertised,
}

/// IID_IShellLinkW, IID_IPersistFile and IID_IShellLinkDataList (ShObjIdl.h, ObjIdl.h).
const IID_SHELL_LINK: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x000214F9_0000_0000_C000_000000000046);
const IID_PERSIST_FILE: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x0000010B_0000_0000_C000_000000000046);
const IID_SHELL_LINK_DATA_LIST: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x45E2B4AE_B1C3_11D0_B92F_00A0C90312E1);
/// IShellLinkW::GetPath is the first method after IUnknown's three; IPersistFile::Load the
/// third after them (GetClassID, IsDirty, Load); IShellLinkDataList::GetFlags the fourth
/// (AddDataBlock, CopyDataBlock, RemoveDataBlock, GetFlags).
const GET_PATH: usize = 3;
const LOAD: usize = 5;
const GET_FLAGS: usize = 6;
/// SHELL_LINK_DATA_FLAGS' SLDF_HAS_DARWINID (ShlObj_core.h): an advertised shortcut.
const HAS_DARWIN_ID: u32 = 0x1000;
type QueryInterface = unsafe extern "system" fn(*mut c_void, *const windows_sys::core::GUID, *mut *mut c_void) -> windows_sys::core::HRESULT;
type Load = unsafe extern "system" fn(*mut c_void, windows_sys::core::PCWSTR, u32) -> windows_sys::core::HRESULT;
type GetPath = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> windows_sys::core::HRESULT;
type GetFlags = unsafe extern "system" fn(*mut c_void, *mut u32) -> windows_sys::core::HRESULT;

/// The program file the shortcut `link` points at (`None`: it cannot be read, is advertised or
/// points at a folder: it then never matches a window; brief 114). Read only on the Windows 7
/// store's own thread (`seven_store`: a shortcut on a network place that does not answer must
/// never hold the bar's thread). COM must be usable on the calling thread.
pub fn read_shortcut_program(link: &str) -> Option<String> {
    match link_target(link) {
        Some(Link::Path { path, folder: false }) => Some(path),
        _ => None,
    }
}

/// What the shortcut `link` points at, as it stands in the shortcut (nothing is searched for
/// or repaired: the shortcut is only read). `None` when it cannot be read or has no file
/// target. COM must be usable on this thread.
pub fn link_target(link: &str) -> Option<Link> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, WIN32_FIND_DATAW};
    use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, STGM_READ};
    use windows_sys::Win32::UI::Shell::ShellLink;
    let mut shell_link: *mut c_void = null_mut();
    // SAFETY: CoCreateInstance with valid GUIDs and out-pointer; every method is called through
    // IShellLinkW's or IPersistFile's documented table with valid buffers, and every reference
    // obtained is released.
    unsafe {
        let hr = CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut shell_link);
        if hr < 0 || shell_link.is_null() {
            return None;
        }
        let mut persist: *mut c_void = null_mut();
        let hr = method::<QueryInterface>(shell_link, 0)(shell_link, &IID_PERSIST_FILE, &mut persist);
        let mut found = None;
        if hr >= 0 && !persist.is_null() {
            let name = wide(link);
            if method::<Load>(persist, LOAD)(persist, name.as_ptr(), STGM_READ) >= 0 {
                let mut data_list: *mut c_void = null_mut();
                let mut flags = 0u32;
                if method::<QueryInterface>(shell_link, 0)(shell_link, &IID_SHELL_LINK_DATA_LIST, &mut data_list) >= 0
                    && !data_list.is_null()
                {
                    if method::<GetFlags>(data_list, GET_FLAGS)(data_list, &mut flags) < 0 {
                        flags = 0;
                    }
                    release(data_list);
                }
                let mut buf = [0u16; 1024];
                // 0: the long path, environment names expanded. The find data is the target's
                // as the shortcut recorded it (MS-SHLLINK's header keeps its attributes); the
                // target itself is not asked (only Resolve would look for it).
                let mut data: WIN32_FIND_DATAW = std::mem::zeroed();
                let hr = method::<GetPath>(shell_link, GET_PATH)(
                    shell_link,
                    buf.as_mut_ptr(),
                    buf.len() as i32,
                    (&mut data as *mut WIN32_FIND_DATAW).cast(),
                    0,
                );
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                if flags & HAS_DARWIN_ID != 0 {
                    found = Some(Link::Advertised);
                } else if hr == 0 && len > 0 {
                    let folder = data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0;
                    found = Some(Link::Path { path: String::from_utf16_lossy(&buf[..len]), folder });
                }
            }
            release(persist);
        }
        release(shell_link);
        found
    }
}

/// IShellLinkW::GetIDList: the second method after IUnknown's three (GetPath, GetIDList).
const GET_ID_LIST: usize = 4;
type GetIdList = unsafe extern "system" fn(*mut c_void, *mut *mut windows_sys::Win32::UI::Shell::Common::ITEMIDLIST) -> windows_sys::core::HRESULT;

/// The Store-style app the shortcut `link` points at, as `programs::APP_PREFIX` and the app's ID
/// (the form of the Programs menu's rows): a shortcut whose target is an item directly inside
/// Windows' list of apps (FOLDERID_AppsFolder), its ID that item's parsing name in the list, and of
/// a packaged app's form (`programs::is_store_app`). `None` for any other shortcut. Only the
/// shortcut's own item list is read (nothing is started or resolved). COM must be usable here.
pub fn link_app(link: &str) -> Option<String> {
    use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, STGM_READ};
    use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_AppsFolder, ILFree, ILIsParent, SHGetKnownFolderIDList, SHGetNameFromIDList, SIGDN_PARENTRELATIVEPARSING,
        ShellLink,
    };
    let mut shell_link: *mut c_void = null_mut();
    // SAFETY: CoCreateInstance with valid GUIDs and out-pointer; IShellLinkW's and IPersistFile's
    // methods through their documented places with valid buffers; every item list the shell hands
    // out is freed (ILFree, CoTaskMemFree for the name) and every reference released.
    unsafe {
        let hr = CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut shell_link);
        if hr < 0 || shell_link.is_null() {
            return None;
        }
        let mut found = None;
        let mut persist: *mut c_void = null_mut();
        if method::<QueryInterface>(shell_link, 0)(shell_link, &IID_PERSIST_FILE, &mut persist) >= 0 && !persist.is_null() {
            let name = wide(link);
            let mut target: *mut ITEMIDLIST = null_mut();
            if method::<Load>(persist, LOAD)(persist, name.as_ptr(), STGM_READ) >= 0
                && method::<GetIdList>(shell_link, GET_ID_LIST)(shell_link, &mut target) == 0
                && !target.is_null()
            {
                let mut apps: *mut ITEMIDLIST = null_mut();
                if SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, null_mut(), &mut apps) == 0 && !apps.is_null() {
                    // TRUE: the target must be the list's own item, not deeper.
                    if ILIsParent(apps, target, 1) != 0 {
                        let mut text: windows_sys::core::PWSTR = null_mut();
                        if SHGetNameFromIDList(target, SIGDN_PARENTRELATIVEPARSING, &mut text) == 0 && !text.is_null() {
                            let len = (0..).take_while(|&i| *text.add(i) != 0).count();
                            let id = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
                            CoTaskMemFree(text as *const c_void);
                            if bevel_core::programs::is_store_app(&id) {
                                found = Some(format!("{}{id}", bevel_core::programs::APP_PREFIX));
                            }
                        }
                    }
                    ILFree(apps);
                }
                ILFree(target);
            }
            release(persist);
        }
        release(shell_link);
        found
    }
}

/// The look's picture for the shortcut `path` when it is one to a network connection
/// (`bevel_core::connection_link`, GitHub issue 128); `None` for every other file. Only the shortcut
/// file is read, and for such a one the registry's list of this PC's network adapters (their
/// numbers, no name). Nothing of either goes into the log. Never on a window's thread.
pub fn connection_kind(path: &str) -> Option<bevel_core::file_kinds::Kind> {
    connection_kind_with(path, network_adapters)
}

fn connection_kind_with(path: &str, adapters: impl FnOnce() -> Vec<bevel_core::connection_link::Guid>) -> Option<bevel_core::file_kinds::Kind> {
    use bevel_core::connection_link as link;
    use std::io::Read;
    if bevel_core::file_kinds::ending_of_id(path).as_deref() != Some("lnk") {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(link::MOST_BYTES).read_to_end(&mut bytes).ok()?;
    link::connection(&bytes).map(|item| link::kind(item, &adapters()))
}

/// The GUIDs of this PC's network adapters, each the number of its local area connection too: the
/// keys under Windows' class of network adapters that have a Connection key. Empty when it cannot
/// be read.
fn network_adapters() -> Vec<bevel_core::connection_link::Guid> {
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
    const NETWORK: &str = "SYSTEM\\CurrentControlSet\\Control\\Network\\{4D36E972-E325-11CE-BFC1-08002BE10318}";
    let mut out = Vec::new();
    let mut open: HKEY = null_mut();
    // SAFETY: null-terminated names and out-handles, each closed once; each name into a buffer of
    // its length in characters. Read only.
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(NETWORK).as_ptr(), 0, KEY_READ, &mut open) != 0 {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(open, i, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            let name = String::from_utf16_lossy(&name[..len as usize]);
            let Some(guid) = bevel_core::connection_link::guid(&name) else { continue };
            let mut connection: HKEY = null_mut();
            if RegOpenKeyExW(open, wide(&format!("{name}\\Connection")).as_ptr(), 0, KEY_READ, &mut connection) == 0 {
                RegCloseKey(connection);
                out.push(guid);
            }
        }
        RegCloseKey(open);
    }
    out
}

/// The program file a picture read for `path` belongs to, for the icon pack
/// (`bevel_core::icon_pack`): a program file itself (".exe"); a shortcut's target program as the
/// shortcut names it (a shortcut that cannot be read, is advertised or points at a folder: none);
/// nothing for any other file (a document is never its program). A Store-style app
/// (`programs::APP_PREFIX` and its ID: the Programs menu's and Quick Search's rows) is itself, and
/// so is a shortcut to one (`link_app`): the pack matches those by the app's package name. Nothing
/// is read while the pack is empty. COM must be usable on the calling thread for a shortcut (else:
/// none).
pub fn pack_program(path: &str) -> Option<String> {
    if bevel_core::icon_pack::pack().is_empty() {
        return None;
    }
    let lower = path.to_lowercase();
    if lower.ends_with(".exe") || lower.starts_with(&bevel_core::programs::APP_PREFIX.to_lowercase()) {
        return Some(path.to_string());
    }
    if lower.ends_with(".lnk") {
        return read_shortcut_program(path).filter(|p| p.to_lowercase().ends_with(".exe")).or_else(|| link_app(path));
    }
    None
}

/// IShellLinkW::GetArguments: the tenth method (GetPath 3, GetIDList, SetIDList, GetDescription,
/// SetDescription, GetWorkingDirectory, SetWorkingDirectory, then GetArguments).
const GET_ARGUMENTS: usize = 10;
type GetArguments = unsafe extern "system" fn(*mut c_void, *mut u16, i32) -> windows_sys::core::HRESULT;

/// Whether the shortcut `link` carries arguments (false when it cannot be read: the caller has
/// already read its target). COM must be usable on this thread.
fn has_arguments(link: &str) -> bool {
    arguments(link).is_some_and(|a| !a.trim().is_empty())
}

/// The arguments the shortcut `link` carries, as they stand in it (`None` when it cannot be read).
/// COM must be usable on this thread.
pub fn arguments(link: &str) -> Option<String> {
    use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, STGM_READ};
    use windows_sys::Win32::UI::Shell::ShellLink;
    let mut shell_link: *mut c_void = null_mut();
    // SAFETY: as `link_target`: documented tables, valid buffers, every reference released.
    unsafe {
        if CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut shell_link) < 0 || shell_link.is_null() {
            return None;
        }
        let mut found = None;
        let mut persist: *mut c_void = null_mut();
        if method::<QueryInterface>(shell_link, 0)(shell_link, &IID_PERSIST_FILE, &mut persist) >= 0 && !persist.is_null() {
            let name = wide(link);
            if method::<Load>(persist, LOAD)(persist, name.as_ptr(), STGM_READ) >= 0 {
                let mut buf = [0u16; 1024];
                if method::<GetArguments>(shell_link, GET_ARGUMENTS)(shell_link, buf.as_mut_ptr(), buf.len() as i32) >= 0 {
                    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    found = Some(String::from_utf16_lossy(&buf[..len]));
                }
            }
            release(persist);
        }
        release(shell_link);
        found
    }
}

/// What the shortcut `link` is, for `bevel_core::folder::shortcut::opens_as_folder` (GitHub issue
/// 18), and its target's path when it has one: read from the shortcut (nothing is searched for
/// or repaired), then the drive asked whether the target is a folder NOW (a junction or symbolic
/// link to a folder is one; a target gone is not). Asks the drive: never on a window's thread
/// (`folder_of` is the way in). COM must be usable on this thread.
pub fn seen(link: &str) -> (bevel_core::folder::shortcut::Seen, Option<String>) {
    use bevel_core::folder::shortcut::{Answer, Seen};
    match link_target(link) {
        None if link_app(link).is_some() => (Seen::NoFileTarget, None),
        None => match std::fs::metadata(link) {
            // Read as a shortcut file, but no path in it: a special place's item list.
            Ok(m) if m.is_file() && m.len() > 0 => (Seen::NoFileTarget, None),
            _ => (Seen::Unreadable, None),
        },
        Some(Link::Advertised) => (Seen::Advertised, None),
        Some(Link::Path { path, .. }) => {
            let arguments = has_arguments(link);
            let answer = if std::path::Path::new(&path).is_dir() { Answer::Folder } else { Answer::NotFolder };
            (Seen::Target { arguments, answer }, Some(path))
        }
    }
}

/// The folder (or drive) Bevel95's folder window opens for the shortcut `link`, or `None`: the
/// shortcut opens as Windows opens it (a program, arguments, a special place, a target gone or
/// unreadable; `bevel_core::folder::shortcut`'s table). Read on a thread of its own, waited for at
/// most `patience`: a shortcut on, or to, a network place that does not answer is given up on
/// (None) and never holds the caller longer; its reading thread ends by itself later. Call it off
/// every window's thread (it waits).
pub fn folder_of(link: &str, patience: std::time::Duration) -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let link = link.to_string();
    let spawned = crate::worker::spawn("shortcut reading", move || {
        // An empty drive fails the reading instead of bringing up Windows' "no disk" box, in every
        // program that reads shortcuts (the review of 2026-12-02, finding 8).
        // SAFETY: a plain setting of this thread; the old mode is not needed.
        unsafe {
            windows_sys::Win32::System::Diagnostics::Debug::SetThreadErrorMode(
                windows_sys::Win32::System::Diagnostics::Debug::SEM_FAILCRITICALERRORS,
                std::ptr::null_mut(),
            )
        };
        crate::com::init();
        let _ = tx.send(seen(&link));
    });
    if let Err(e) = spawned {
        crate::log::log(&format!("shortcut: could not start reading a shortcut: {e}"));
        return None;
    }
    match rx.recv_timeout(patience) {
        Ok((seen, path)) => path.filter(|_| bevel_core::folder::shortcut::opens_as_folder(&seen)),
        Err(_) => {
            crate::log::log("shortcut: a shortcut's target did not answer in time; it opens as Windows opens it");
            None
        }
    }
}

/// How long `folder_of` waits for a shortcut's reading before the shortcut opens as Windows opens
/// it (a local shortcut answers in a few milliseconds).
pub const PATIENCE: std::time::Duration = std::time::Duration::from_secs(2);

/// `icon` read for `path`, marked for the icon pack when it belongs to a program of the pack.
pub fn pack_marked(icon: bevel_core::fb::Icon, path: &str) -> bevel_core::fb::Icon {
    match pack_program(path) {
        Some(program) => bevel_core::icon_pack::mark(icon, &program),
        None => icon,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use bevel_core::folder::shortcut::{Answer, Seen};
    use std::path::{Path, PathBuf};

    /// IShellLinkW::SetArguments (11) and SetPath (20), SetIDList (5); IPersistFile::Save (6).
    const SET_ARGUMENTS: usize = 11;
    const SET_PATH: usize = 20;
    const SET_ID_LIST: usize = 5;
    const SAVE: usize = 6;
    type SetText = unsafe extern "system" fn(*mut c_void, windows_sys::core::PCWSTR) -> windows_sys::core::HRESULT;
    type SetIdList = unsafe extern "system" fn(*mut c_void, *const windows_sys::Win32::UI::Shell::Common::ITEMIDLIST) -> windows_sys::core::HRESULT;
    type Save = unsafe extern "system" fn(*mut c_void, windows_sys::core::PCWSTR, windows_sys::core::BOOL) -> windows_sys::core::HRESULT;

    /// A scratch folder of the test's own (never the person's desktop).
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bevel95-shortcut-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The temporary folder may be named by a short name (RUNNER~1 on GitHub's machines), and
        // Windows gives a shortcut's target by its long name: the tests compare long names.
        match std::fs::canonicalize(&dir) {
            Ok(long) => PathBuf::from(long.to_string_lossy().trim_start_matches(r"\\?\")),
            Err(_) => dir,
        }
    }

    /// Writes a scratch shortcut `link` to the path `to` (or, with `shell`, to the shell item of
    /// that parsing name), with `arguments`.
    fn write_link(link: &Path, to: &str, shell: bool, arguments: &str) {
        use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        use windows_sys::Win32::UI::Shell::{ILFree, SHParseDisplayName, ShellLink};
        crate::com::init();
        // SAFETY: the documented tables of IShellLinkW and IPersistFile; everything released.
        unsafe {
            let mut sl: *mut c_void = null_mut();
            assert!(CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut sl) >= 0);
            if shell {
                let n = wide(to);
                let mut pidl = null_mut();
                assert!(SHParseDisplayName(n.as_ptr(), null_mut(), &mut pidl, 0, null_mut()) >= 0, "the shell item");
                assert!(method::<SetIdList>(sl, SET_ID_LIST)(sl, pidl) >= 0);
                ILFree(pidl);
            } else {
                let p = wide(to);
                assert!(method::<SetText>(sl, SET_PATH)(sl, p.as_ptr()) >= 0);
            }
            if !arguments.is_empty() {
                let a = wide(arguments);
                assert!(method::<SetText>(sl, SET_ARGUMENTS)(sl, a.as_ptr()) >= 0);
            }
            let mut pf: *mut c_void = null_mut();
            assert!(method::<QueryInterface>(sl, 0)(sl, &IID_PERSIST_FILE, &mut pf) >= 0);
            let name = wide(&link.to_string_lossy());
            assert!(method::<Save>(pf, SAVE)(pf, name.as_ptr(), 1) >= 0, "saved");
            release(pf);
            release(sl);
        }
    }

    /// GitHub issue 128: a shortcut Windows itself writes to a made-up item in its Network
    /// Connections folder is one to a connection, of the kind the (made-up) adapters say; one to the
    /// folder itself, to a file and a text file named .lnk are not. No connection of this PC is asked.
    #[test]
    fn a_made_up_connections_shortcut_is_known() {
        use bevel_core::file_kinds::Kind;
        use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        use windows_sys::Win32::UI::Shell::Common::SHITEMID;
        use windows_sys::Win32::UI::Shell::{ILAppendID, ILFree, SHParseDisplayName, ShellLink};
        crate::com::init();
        let dir = scratch("connection");
        let made_up = bevel_core::connection_link::guid("{11223344-5566-7788-99AA-BBCCDDEEFF00}").unwrap();
        let link = dir.join("Made up connection.lnk");
        // SAFETY: the documented calls and tables; the made-up item is a whole SHITEMID (its length
        // with the two bytes, then its bytes); ILAppendID frees the list it is given.
        unsafe {
            let mut pidl = null_mut();
            let folder = wide("shell:ConnectionsFolder");
            assert!(SHParseDisplayName(folder.as_ptr(), null_mut(), &mut pidl, 0, null_mut()) >= 0, "the folder");
            let mut item = vec![0u8; 2];
            item.extend([0xFF, 0x4E, 1, 0]);
            item.extend(made_up);
            let n = item.len() as u16;
            item[..2].copy_from_slice(&n.to_le_bytes());
            let whole = ILAppendID(pidl, item.as_ptr().cast::<SHITEMID>(), 1);
            assert!(!whole.is_null());
            let mut sl: *mut c_void = null_mut();
            assert!(CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut sl) >= 0);
            assert!(method::<SetIdList>(sl, SET_ID_LIST)(sl, whole) >= 0);
            ILFree(whole);
            let mut pf: *mut c_void = null_mut();
            assert!(method::<QueryInterface>(sl, 0)(sl, &IID_PERSIST_FILE, &mut pf) >= 0);
            let name = wide(&link.to_string_lossy());
            assert!(method::<Save>(pf, SAVE)(pf, name.as_ptr(), 1) >= 0, "saved");
            release(pf);
            release(sl);
        }
        let kind = |p: &Path, adapters: &[bevel_core::connection_link::Guid]| connection_kind_with(&p.to_string_lossy(), || adapters.to_vec());
        assert_eq!(kind(&link, &[made_up]), Some(Kind::LocalArea));
        assert_eq!(kind(&link, &[[7; 16]]), Some(Kind::DialUp));
        write_link(&dir.join("Folder itself.lnk"), "shell:ConnectionsFolder", true, "");
        assert_eq!(kind(&dir.join("Folder itself.lnk"), &[made_up]), None);
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        write_link(&dir.join("File.lnk"), &dir.join("notes.txt").to_string_lossy(), false, "");
        assert_eq!(kind(&dir.join("File.lnk"), &[made_up]), None);
        std::fs::write(dir.join("Words.lnk"), "only some words").unwrap();
        assert_eq!(kind(&dir.join("Words.lnk"), &[made_up]), None);
        std::fs::copy(&link, dir.join("Made up.txt")).unwrap();
        assert_eq!(kind(&dir.join("Made up.txt"), &[made_up]), None, "not a shortcut by its name");
        // The desktop's way: the whole item, its picture the look's.
        let (seen, _) = crate::shell::list_folder(&dir).unwrap();
        let seen = seen.iter().find(|s| s.path == link).unwrap();
        for era in bevel_core::theme::Era::ALL {
            let item = crate::shell::read_item(seen, era);
            assert!(matches!(&item.picture, bevel_core::desktop_icons::Picture::Kind(k) if k.is_connection()), "{era:?}: {:?}", item.picture);
            assert!(item.shortcut);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GitHub issue 18: the reader sees a scratch folder's, a drive's and a file's shortcut, one
    /// with arguments, one whose target is gone, a damaged one and one to a special place, as the
    /// table says; only the first two open Bevel95's folder window, and `folder_of` gives back the
    /// target's own path.
    #[test]
    fn scratch_shortcuts_are_read_as_the_table_says() {
        crate::com::init();
        let dir = scratch("read");
        let folder = dir.join("Target folder");
        std::fs::create_dir_all(&folder).unwrap();
        let file = dir.join("notes.txt");
        std::fs::write(&file, "x").unwrap();
        let gone = dir.join("Gone folder");
        std::fs::create_dir_all(&gone).unwrap();
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let drive = format!("{}\\", &windows[..2]);

        let cases: [(&str, String, bool, &str); 6] = [
            ("folder.lnk", s(&folder), false, ""),
            ("drive.lnk", drive.clone(), false, ""),
            ("file.lnk", s(&file), false, ""),
            ("arguments.lnk", s(&folder), false, "/e"),
            ("gone.lnk", s(&gone), false, ""),
            ("recycle bin.lnk", "::{645FF040-5081-101B-9F08-00AA002F954E}".into(), true, ""),
        ];
        for (name, to, shell, args) in &cases {
            write_link(&dir.join(name), to, *shell, args);
        }
        std::fs::remove_dir(&gone).unwrap();
        std::fs::write(dir.join("damaged.lnk"), b"not a shortcut").unwrap();

        let read = |name: &str| seen(&s(&dir.join(name))).0;
        assert_eq!(read("folder.lnk"), Seen::Target { arguments: false, answer: Answer::Folder });
        assert_eq!(read("drive.lnk"), Seen::Target { arguments: false, answer: Answer::Folder });
        assert_eq!(read("file.lnk"), Seen::Target { arguments: false, answer: Answer::NotFolder });
        assert_eq!(read("arguments.lnk"), Seen::Target { arguments: true, answer: Answer::Folder });
        assert_eq!(read("gone.lnk"), Seen::Target { arguments: false, answer: Answer::NotFolder });
        assert_eq!(read("recycle bin.lnk"), Seen::NoFileTarget);
        assert!(!bevel_core::folder::shortcut::opens_as_folder(&read("damaged.lnk")));
        assert_eq!(read("missing.lnk"), Seen::Unreadable);

        // A junction to a folder is a folder (no rights needed to make one; started hidden).
        let junction = dir.join("Junction");
        let made = crate::quiet::command("cmd").args(["/c", "mklink", "/J"]).arg(&junction).arg(&folder).output().is_ok_and(|o| o.status.success());
        assert!(made, "the scratch junction");
        write_link(&dir.join("junction.lnk"), &s(&junction), false, "");
        assert_eq!(read("junction.lnk"), Seen::Target { arguments: false, answer: Answer::Folder });
        // The junction itself is listed as a folder (it opens as one, under its own path).
        let (listed, _) = crate::shell::list_folder_with(&dir, bevel_core::hidden::Switches::NONE).unwrap();
        assert!(listed.iter().any(|x| x.path == junction && x.folder), "a junction to a folder is a folder");
        assert!(listed.iter().any(|x| x.path == dir.join("folder.lnk") && !x.folder), "a shortcut stays a file");

        let open = |name: &str| folder_of(&s(&dir.join(name)), PATIENCE);
        assert_eq!(open("folder.lnk").map(PathBuf::from), Some(folder.clone()));
        assert!(open("drive.lnk").is_some_and(|d| d.eq_ignore_ascii_case(&drive)), "a drive's root");
        assert_eq!(open("junction.lnk").map(PathBuf::from), Some(junction.clone()), "the link's own path, not its target's");
        let _ = std::fs::remove_dir(&junction);
        for name in ["file.lnk", "arguments.lnk", "gone.lnk", "recycle bin.lnk", "damaged.lnk", "missing.lnk"] {
            assert_eq!(open(name), None, "{name}: as Windows opens it");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Prints what `link_app` reads from the shortcut named in `BEVEL95_TEST_LINK` (a live check on
    /// a real Store-style app's shortcut; nothing is changed).
    #[test]
    #[ignore = "reads a shortcut named by BEVEL95_TEST_LINK"]
    fn reads_an_app_shortcut() {
        use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let Some(link) = std::env::var_os("BEVEL95_TEST_LINK") else { return };
        // SAFETY: COM for this test thread.
        unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
        println!("link_app: {:?}", super::link_app(&link.to_string_lossy()));
        println!("pack: {:?}", super::pack_program(&link.to_string_lossy()).and_then(|p| bevel_core::icon_pack::for_program(&p)).map(|p| p.id));
    }
}