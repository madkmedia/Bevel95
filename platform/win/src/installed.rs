//! Windows' list of installed desktop programs, read only, and starting a program's own uninstaller
//! for Add/Remove Programs (`bevel_core::appwiz`: which entries show, and exactly what is started).
//!
//! **Reading** (`read_all`): the documented Uninstall keys, `HKLM\SOFTWARE\Microsoft\Windows\
//! CurrentVersion\Uninstall` in its 64-bit and 32-bit views and the same under `HKCU`, opened with
//! `KEY_READ` only: nothing here writes, creates or deletes a registry value (Bevel95's rule allows
//! writing only its own two entries, `autostart.rs`; reading these keys is noted in decisions.md).
//! Called off the window's thread.
//!
//! **Starting** (`start`): `appwiz::plan` decides the program and the command line; here they are
//! given to `CreateProcessW` with the program named (so the line is never searched or split again,
//! and no shell sees it). Bevel95 never raises anyone's rights: when Windows answers that the program
//! needs administrator rights (`ERROR_ELEVATION_REQUIRED`), the same program with the same arguments
//! is started once more through the shell's `runas` verb, so Windows shows its own prompt. The start
//! and the wait for the uninstaller's end happen on a thread of their own; when it ends, the window is
//! told to read the list again.

use std::ptr::{null, null_mut};

use bevel_core::appwiz::{Entry, Files, Hive, Launch};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ELEVATION_REQUIRED, GetLastError, HANDLE, HWND};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ,
    REG_SZ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
use windows_sys::Win32::System::SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, INFINITE, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};

use crate::log::log;
use crate::util::wide;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

/// Every entry of the three lists, unfiltered (`appwiz::listed` keeps what Windows shows).
pub fn read_all() -> Vec<Entry> {
    let mut all = Vec::new();
    for (root, view, hive) in [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, Hive::Machine),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, Hive::Machine32),
        (HKEY_CURRENT_USER, 0, Hive::User),
    ] {
        all.extend(read_list(root, view, hive));
    }
    all
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: a key this module opened, closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

fn open(parent: HKEY, path: &str, view: u32) -> Option<Key> {
    let path = wide(path);
    let mut key: HKEY = null_mut();
    // SAFETY: a null-terminated path and an out-pointer; read access only.
    (unsafe { RegOpenKeyExW(parent, path.as_ptr(), 0, KEY_READ | view, &mut key) } == 0).then_some(Key(key))
}

fn read_list(root: HKEY, view: u32, hive: Hive) -> Vec<Entry> {
    let Some(list) = open(root, UNINSTALL, view) else { return Vec::new() };
    let mut entries = Vec::new();
    for index in 0u32.. {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: the buffer and its length in characters; the other out-pointers may be null.
        let status = unsafe {
            RegEnumKeyExW(list.0, index, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut())
        };
        if status != 0 {
            break; // ERROR_NO_MORE_ITEMS, or a name too long for any real entry
        }
        let key = String::from_utf16_lossy(&name[..len as usize]);
        let Some(k) = open(list.0, &key, view) else { continue };
        let text = |value: &str| read_text(&k, value);
        let number = |value: &str| read_number(&k, value);
        entries.push(Entry {
            hive: Some(hive),
            display_name: text("DisplayName"),
            uninstall_string: text("UninstallString"),
            modify_path: text("ModifyPath"),
            display_icon: text("DisplayIcon"),
            estimated_size: number("EstimatedSize"),
            system_component: number("SystemComponent") == Some(1),
            windows_installer: number("WindowsInstaller") == Some(1),
            parent_key_name: text("ParentKeyName"),
            release_type: text("ReleaseType"),
            no_modify: number("NoModify") == Some(1),
            no_remove: number("NoRemove") == Some(1),
            key,
        });
        if index > 20_000 {
            break;
        }
    }
    entries
}

/// A text value (REG_SZ, or REG_EXPAND_SZ with its %names% expanded, as Windows reads it).
fn read_text(key: &Key, value: &str) -> Option<String> {
    let name = wide(value);
    let (mut kind, mut size) = (0u32, 0u32);
    // SAFETY: asking for the size only.
    if unsafe { RegQueryValueExW(key.0, name.as_ptr(), null(), &mut kind, null_mut(), &mut size) } != 0
        || !(kind == REG_SZ || kind == REG_EXPAND_SZ)
        || size > 64 * 1024
    {
        return None;
    }
    let mut buf = vec![0u16; size as usize / 2 + 1];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its size in bytes.
    if unsafe { RegQueryValueExW(key.0, name.as_ptr(), null(), &mut kind, buf.as_mut_ptr().cast(), &mut bytes) } != 0 {
        return None;
    }
    let len = buf[..(bytes as usize / 2).min(buf.len())].iter().position(|&c| c == 0).unwrap_or((bytes as usize / 2).min(buf.len()));
    let text = String::from_utf16_lossy(&buf[..len]);
    Some(if kind == REG_EXPAND_SZ { expand(&text) } else { text })
}

fn read_number(key: &Key, value: &str) -> Option<u32> {
    let name = wide(value);
    let (mut kind, mut data, mut size) = (0u32, 0u32, 4u32);
    // SAFETY: a 4-byte buffer and its size.
    let ok = unsafe { RegQueryValueExW(key.0, name.as_ptr(), null(), &mut kind, (&mut data as *mut u32).cast(), &mut size) } == 0;
    (ok && kind == REG_DWORD && size == 4).then_some(data)
}

fn expand(text: &str) -> String {
    let source = wide(text);
    let mut buf = vec![0u16; 1024];
    // SAFETY: the buffer and its length; asked again with the size Windows names when too small.
    let mut n = unsafe { ExpandEnvironmentStringsW(source.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n > buf.len() && n < 65536 {
        buf = vec![0u16; n];
        // SAFETY: as above.
        n = unsafe { ExpandEnvironmentStringsW(source.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    }
    if n == 0 || n > buf.len() {
        return text.to_string();
    }
    String::from_utf16_lossy(&buf[..n - 1])
}

/// The disk as `appwiz::plan` asks it.
pub struct Disk;

fn folder(get: unsafe extern "system" fn(*mut u16, u32) -> u32) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: the buffer and its length.
    let n = unsafe { get(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

impl Files for Disk {
    fn is_file(&self, path: &str) -> bool {
        let p = wide(path);
        // SAFETY: a null-terminated path; only its attributes are read.
        let a = unsafe { GetFileAttributesW(p.as_ptr()) };
        a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_DIRECTORY == 0
    }
    fn system_folder(&self) -> String {
        folder(GetSystemDirectoryW)
    }
    fn windows_folder(&self) -> String {
        folder(GetWindowsDirectoryW)
    }
}

/// The Windows folder ("C:\Windows").
pub fn windows_folder() -> String {
    folder(GetWindowsDirectoryW)
}

/// Starts `launch` on a thread of its own and waits there for it to end; then posts `message` with
/// `wparam` to `window` (also when it could not be started). Nothing of the command line goes
/// into the log.
pub fn start(launch: Launch, window: HWND, message: u32, wparam: usize) {
    let window = window as usize;
    let spawned = std::thread::Builder::new().name("uninstaller".into()).spawn(move || {
        if let Some(process) = run(&launch) {
            // SAFETY: a process handle this thread owns; waited for, then closed.
            unsafe {
                WaitForSingleObject(process, INFINITE);
                CloseHandle(process);
            }
            log("add/remove programs: an uninstaller ended");
        }
        // SAFETY: posting to a window from any thread; it may be gone (then it fails).
        unsafe { PostMessageW(window as HWND, message, wparam, 0) };
    });
    if spawned.is_err() {
        log("add/remove programs: the thread to start an uninstaller could not be made");
    }
}

/// The process started, or None (logged with Windows' error number).
fn run(launch: &Launch) -> Option<HANDLE> {
    let program = wide(&launch.program);
    let mut line = wide(&launch.command_line);
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..unsafe { std::mem::zeroed() } };
    let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the program's whole path and a writable command line, both null-terminated; no
    // handles inherited; the thread handle is closed at once.
    let ok = unsafe {
        CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_UNICODE_ENVIRONMENT,
            null(),
            null(),
            &startup,
            &mut info,
        )
    };
    if ok != 0 {
        // SAFETY: the thread handle CreateProcessW gave.
        unsafe { CloseHandle(info.hThread) };
        log("add/remove programs: an uninstaller was started");
        return Some(info.hProcess);
    }
    // SAFETY: plain call.
    let error = unsafe { GetLastError() };
    if error != ERROR_ELEVATION_REQUIRED {
        log(&format!("add/remove programs: an uninstaller could not be started (error {error})"));
        return None;
    }
    // Windows asks the person itself: the same program, the same arguments, through `runas`.
    let verb = wide("runas");
    let arguments = wide(&launch.arguments);
    // SAFETY: COM for the shell on this thread, paired; the structure's strings outlive the call;
    // the process handle it gives is the caller's.
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let mut exec: SHELLEXECUTEINFOW = std::mem::zeroed();
        exec.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        exec.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        exec.lpVerb = verb.as_ptr();
        exec.lpFile = program.as_ptr();
        exec.lpParameters = if launch.arguments.is_empty() { null() } else { arguments.as_ptr() };
        exec.nShow = SW_SHOWNORMAL;
        let ok = ShellExecuteExW(&mut exec) != 0;
        let error = GetLastError();
        if com {
            CoUninitialize();
        }
        if ok && !exec.hProcess.is_null() {
            log("add/remove programs: an uninstaller asked for administrator rights and was started through Windows' prompt");
            return Some(exec.hProcess);
        }
        log(&format!("add/remove programs: an uninstaller needing administrator rights was not started (error {error})"));
        None
    }
}

#[cfg(test)]
mod tests {
    use bevel_core::appwiz::{self, Action, Plan};

    /// On the PC it runs on (counts only: no name, path or command is printed, and nothing is
    /// started): Windows' three lists read, what the window lists, and what `plan` would do with
    /// each listed program's Add/Remove...
    #[test]
    #[ignore = "reads the installed programs of the PC it runs on (counts only, starts nothing)"]
    fn reads_the_lists_and_plans_without_starting() {
        let started = std::time::Instant::now();
        let all = super::read_all();
        let read = all.len();
        let listed = appwiz::listed(all);
        let (mut start, mut msi, mut refused) = (0, 0, std::collections::BTreeMap::new());
        for e in &listed {
            match appwiz::plan(e, Action::ChangeRemove, &super::Disk) {
                Plan::Start(l) if l.program.to_ascii_lowercase().ends_with("msiexec.exe") && e.windows_installer => msi += 1,
                Plan::Start(_) => start += 1,
                Plan::Refused(why) => *refused.entry(format!("{why:?}")).or_insert(0) += 1,
            }
        }
        println!(
            "read {read}, listed {}, in {} ms; would start {start} stored commands and {msi} through msiexec; refused {refused:?}",
            listed.len(),
            started.elapsed().as_millis()
        );
        assert!(listed.len() <= read);
    }
}
