//! Which programs that show a notification icon run now and have none here (`bevel_core::tray_ask`: the
//! catch-up asking). Compared are the programs running with Windows' own list of programs that ever
//! showed such an icon, the one behind Settings > Taskbar > Other system tray icons
//! (`HKCU\Control Panel\NotifyIconSettings`, one key per icon, Windows 11 22H2 and later): Explorer
//! writes an icon there also when it was sent to Explorer alone. Only read, never written; a Windows
//! without the list has no catch-up.
//!
//! The list does not say which icons show NOW: a program on it may run and show none by its own choice.
//! Then it is asked for once in vain (`tray_ask::Ask` takes each program as a reason once).
//!
//! On a thread of its own, at most once a minute and only while a catch-up could come at all. Nothing of
//! it is kept or logged but numbers.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevel_core::tray_ask::{Missing, missing};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HWND, INVALID_HANDLE_VALUE};

use crate::log::log;

/// Windows' own list, under the current user.
const LIST: &str = r"Control Panel\NotifyIconSettings";
const EVERY: Duration = Duration::from_secs(60);

/// When the last comparison was begun, and what it found (taken once).
static BEGUN: Mutex<Option<Instant>> = Mutex::new(None);
static FOUND: Mutex<Option<Vec<Missing>>> = Mutex::new(None);
/// One at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

/// What the last comparison found, once.
pub fn take() -> Option<Vec<Missing>> {
    FOUND.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Begins a comparison if the last one was a minute ago or more. `here`: the windows of the icons here.
pub fn begin(here: Vec<isize>) {
    {
        let mut begun = BEGUN.lock().unwrap_or_else(|e| e.into_inner());
        if begun.is_some_and(|at| at.elapsed() < EVERY) || BUSY.swap(true, Ordering::SeqCst) {
            return;
        }
        *begun = Some(Instant::now());
    }
    let spawned = bevel_winkit::worker::spawn("missing icons", move || {
        let found = compare(&here);
        *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(found);
        BUSY.store(false, Ordering::SeqCst);
    });
    if let Err(e) = spawned {
        BUSY.store(false, Ordering::SeqCst);
        log(&format!("notification area: no thread to look for missing icons ({e})"));
    }
}

fn compare(here: &[isize]) -> Vec<Missing> {
    let list = crate::installed::texts_under(LIST, "ExecutablePath");
    if list.is_empty() {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::SeqCst) {
            log("notification area: this Windows keeps no list of programs' icons: a missing one is not asked for again");
        }
        return Vec::new();
    }
    let here: Vec<String> = here.iter().map(|&w| crate::window_list::program_path(w as HWND)).filter(|p| !p.is_empty()).collect();
    let own = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned())).unwrap_or_default();
    missing(&list, &running(&list), &here, &[crate::installed::windows_folder(), own])
}

/// The processes of this session whose file name is in `list`: their program files and how long each has
/// been running (milliseconds).
fn running(list: &[String]) -> Vec<(String, u64)> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let names: HashSet<String> = list.iter().filter_map(|l| l.rsplit('\\').next()).map(str::to_lowercase).collect();
    let mut found = Vec::new();
    // SAFETY: a process snapshot walked with a correctly sized entry and closed after use; the other
    // calls get valid out-pointers.
    unsafe {
        let session_of = |pid: u32| {
            let mut session = 0;
            (ProcessIdToSessionId(pid, &mut session) != 0).then_some(session)
        };
        let ours = session_of(std::process::id());
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            crate::log::log_win32("notification area: CreateToolhelp32Snapshot (missing icons)");
            return found;
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let pid = entry.th32ProcessID;
            if names.contains(&String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase())
                && session_of(pid) == ours
                && let Some(ms) = running_ms(pid)
                && let Some(path) = crate::window_list::process_path(pid)
            {
                found.push((path, ms));
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    found
}

/// How long the process has been running (None: Windows will not say).
fn running_ms(pid: u32) -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // SAFETY: the handle is closed after use; valid out-pointers.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let (mut created, mut other, mut kernel, mut user, mut now) = Default::default();
        let ok = GetProcessTimes(process, &mut created, &mut other, &mut kernel, &mut user) != 0;
        CloseHandle(process);
        GetSystemTimeAsFileTime(&mut now);
        ok.then(|| ticks(now).saturating_sub(ticks(created)) / 10_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test's own process, found by its file's name with its path and a sensible age; a name nobody
    /// has: none.
    #[test]
    fn a_running_program_is_found_with_its_age() {
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let found = running(std::slice::from_ref(&me));
        let (_, ms) = found.iter().find(|(p, _)| p.eq_ignore_ascii_case(&me)).expect("this very process");
        assert!(*ms < 24 * 3_600_000);
        assert!(running(&[r"C:\x\no-such-program-anywhere.exe".to_string()]).is_empty());
    }

    /// What this PC has, in numbers only (run by hand).
    #[test]
    #[ignore = "a look at this PC: counts only"]
    fn this_pc_in_numbers() {
        let started = Instant::now();
        let list = crate::installed::texts_under(LIST, "ExecutablePath");
        let run = running(&list);
        let found = missing(&list, &run, &[], &[crate::installed::windows_folder()]);
        println!("list {}, processes {}, programs {}, {} ms", list.len(), run.len(), found.len(), started.elapsed().as_millis());
    }
}
