//! Add/Remove Programs (2026-12-05, the owner: "add/remove programs, not full control panel yet"):
//! Bevel95's own window in the look (`sheet`: 95's and 98's "Add/Remove Programs Properties";
//! `win2000`: 2000's "Add/Remove Programs", with its question before Remove in `question`), over the
//! list Windows itself shows of installed desktop programs, and the rule by which a program's own
//! uninstaller is started.
//!
//! - **The list** (`Entry`, `shown`): the documented Uninstall keys
//!   (`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall`, its 32-bit view, and the same under
//!   `HKCU`), read only, off the window's thread, by the platform. An entry shows as Windows' list
//!   shows it: it has a display name; it is not a system component (`SystemComponent` = 1); it is not
//!   an update of another program (`ParentKeyName`, or a `ReleaseType` of an update); and it can be
//!   removed (an `UninstallString`, or Windows Installer's own entry, `WindowsInstaller` = 1).
//! - **Starting an uninstaller** (`plan`): exactly what Windows stored, and nothing else. A Windows
//!   Installer entry goes to `msiexec.exe` by its whole path in the system folder, with the entry's
//!   product code (its key's name, a GUID); any other entry's stored command line is given to the
//!   program it names as it is (the platform starts it with `CreateProcessW`, the program named),
//!   so its quoting stays the program's own. Bevel95 itself never wraps a command in a shell or a
//!   command interpreter; a stored command that names `cmd.exe` or `powershell.exe` as its program
//!   runs as stored, like any other program (as Windows' own list runs it). The program is found as
//!   Windows finds it, but never guessed: a quoted path must be a file; a bare name (`MsiExec.exe`,
//!   `RunDll32`) is looked for in the system folder and the Windows folder only; an unquoted path
//!   with spaces must reach exactly one existing program file at one of its spaces, or nothing is
//!   started. Only `.exe` and `.com` files are started: a `.bat` or `.cmd` named directly is refused
//!   (CreateProcess would hand it to the command interpreter, which parses the line again).
//!   `QuietUninstallString` is never used.

pub mod question;
pub mod sheet;
pub mod win2000;

/// Where an entry was read: the 64-bit machine-wide list, its 32-bit view, or the person's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hive {
    Machine,
    Machine32,
    User,
}

/// One Uninstall key as read, its values unchanged (REG_EXPAND_SZ values expanded, as Windows does).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The key's own name (a Windows Installer entry's is its product code).
    pub key: String,
    pub hive: Option<Hive>,
    pub display_name: Option<String>,
    pub uninstall_string: Option<String>,
    pub modify_path: Option<String>,
    pub display_icon: Option<String>,
    /// `EstimatedSize`: kilobytes.
    pub estimated_size: Option<u32>,
    pub system_component: bool,
    pub windows_installer: bool,
    pub parent_key_name: Option<String>,
    pub release_type: Option<String>,
    pub no_modify: bool,
    pub no_remove: bool,
}

impl Entry {
    /// The name the list shows (trimmed), if any.
    pub fn name(&self) -> Option<&str> {
        self.display_name.as_deref().map(str::trim).filter(|n| !n.is_empty())
    }

    /// The entry's identity: where it was read (the list and its view) and its key's name. Two
    /// entries of one name are two identities; the window selects and starts by this alone.
    pub fn identity(&self) -> String {
        let hive = match self.hive {
            Some(Hive::Machine) => "Machine",
            Some(Hive::Machine32) => "Machine32",
            Some(Hive::User) => "User",
            None => "",
        };
        format!("{hive}\\{}", self.key)
    }
}

/// `ReleaseType` values of updates, which Windows lists among installed updates, not programs.
const UPDATE_RELEASES: [&str; 5] = ["Security Update", "Update Rollup", "Hotfix", "Update", "Service Pack"];

/// Whether Windows' own list of programs shows `entry` (the rules in the module's notes).
pub fn shown(entry: &Entry) -> bool {
    let has = |v: &Option<String>| v.as_deref().is_some_and(|s| !s.trim().is_empty());
    entry.name().is_some()
        && !entry.system_component
        && !has(&entry.parent_key_name)
        && !entry.release_type.as_deref().is_some_and(|r| UPDATE_RELEASES.iter().any(|u| u.eq_ignore_ascii_case(r.trim())))
        && (has(&entry.uninstall_string) || (entry.windows_installer && product_code(&entry.key).is_some()))
}

/// The entries the list shows, sorted by name as Windows' sorted list box sorts them (case aside).
pub fn listed(entries: Vec<Entry>) -> Vec<Entry> {
    let mut shown: Vec<Entry> = entries.into_iter().filter(shown).collect();
    shown.sort_by_cached_key(|e| crate::text::fold(e.name().unwrap_or("")));
    shown
}

/// An uninstaller that ended within this many milliseconds of its start most likely handed over to
/// a copy of itself (NSIS, Inno Setup and InstallShield copy themselves to the temporary folder,
/// start the copy and end at once): its entry stays "being removed".
pub const HANDED_OVER_MS: u64 = 10_000;
/// How long an entry whose uninstaller handed over stays "being removed" at most, unless the list
/// no longer has it: five minutes (Bevel95's choice; the list is read again meanwhile).
pub const BUSY_MOST_MS: u64 = 5 * 60_000;

/// An uninstaller started from the window: its entry's identity, when (milliseconds from any fixed
/// start) it was started, and when the process started ended, if it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub id: String,
    pub at: u64,
    pub ended: Option<u64>,
}

impl Started {
    /// Whether its entry is still "being removed" at `now` (Add/Remove... grayed for it, a second
    /// press does nothing; the review of 2026-12-06, finding 2): never once the list no longer has
    /// it (`listed`); while its process runs; after a process that ran a while (the real
    /// uninstaller, ended or cancelled) no more; after one that ended at once (a hand-over) until
    /// `BUSY_MOST_MS` from the start.
    pub fn busy(&self, now: u64, listed: bool) -> bool {
        if !listed {
            return false;
        }
        match self.ended {
            None => true,
            Some(end) if end.saturating_sub(self.at) >= HANDED_OVER_MS => false,
            Some(_) => now.saturating_sub(self.at) < BUSY_MOST_MS,
        }
    }

    /// Whether the list should be read again now and then for it (finding 9): its process handed
    /// over and the real uninstaller may still be running.
    pub fn watched(&self, now: u64, listed: bool) -> bool {
        self.ended.is_some() && self.busy(now, listed)
    }
}

/// The key's name as a Windows Installer product code (`{8-4-4-4-12}` hexadecimal digits), if it is
/// one: only then is it given to msiexec.
pub fn product_code(key: &str) -> Option<&str> {
    let b = key.as_bytes();
    let ok = b.len() == 38
        && b[0] == b'{'
        && b[37] == b'}'
        && b[1..37].iter().enumerate().all(|(i, &c)| if [8, 13, 18, 23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() });
    ok.then_some(key)
}

/// What a button asks of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// 95's and 98's Add/Remove... and 2000's single Change/Remove: the stored uninstall command (a
    /// Windows Installer entry: msiexec's maintenance, `/I`, where the person chooses).
    ChangeRemove,
    /// 2000's Change: `ModifyPath` (Windows Installer: `/I`).
    Change,
    /// 2000's Remove: the stored uninstall command (Windows Installer: `/X`).
    Remove,
    /// 2000's Remove of a Windows Installer entry after the window's own question ("Are you sure you
    /// want to remove ... from your computer?") was answered Yes: `/X` with Windows Installer's basic
    /// interface (`/qb`), its progress and Cancel only, as 2000 removed it (the Reference PC: after Yes
    /// only "Please wait while Windows configures ...", no second question; the capture
    /// `-remove-progress`). Any other entry: as `Remove`.
    RemoveAsked,
}

/// What would be started: the program file (a whole path) and the command line given to it, and the
/// command line's arguments after the program's own name (for a start through the shell's `runas`
/// when the program asks for administrator rights).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub command_line: String,
    pub arguments: String,
}

/// Why nothing is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The entry has no command for this.
    NoCommand,
    /// The command names no program file that exists.
    NotFound,
    /// An unquoted path with spaces reaches more than one existing file: which is meant would be a guess.
    Ambiguous,
    /// The file named is not a program (only `.exe` and `.com` are started: a `.bat` or `.cmd` named
    /// directly would be handed by CreateProcess to the command interpreter, which parses the line
    /// again; a line naming `cmd.exe` itself runs as stored).
    NotProgram,
    /// A Windows Installer entry whose key is no product code.
    NoProductCode,
}

/// The answer of `plan`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Start(Launch),
    Refused(Refusal),
}

/// What `plan` may ask of the PC: whether a path is a file, and the system and Windows folders. The
/// platform answers from the disk; the tests from a made-up list.
pub trait Files {
    fn is_file(&self, path: &str) -> bool;
    fn system_folder(&self) -> String;
    fn windows_folder(&self) -> String;
}

/// What `action` on `entry` starts (the rules in the module's notes). Nothing is started here.
pub fn plan(entry: &Entry, action: Action, files: &dyn Files) -> Plan {
    if entry.windows_installer {
        let Some(code) = product_code(&entry.key) else { return Plan::Refused(Refusal::NoProductCode) };
        let (switch, after) = match action {
            Action::Remove => ("/X", ""),
            Action::RemoveAsked => ("/X", " /qb"),
            Action::Change | Action::ChangeRemove => ("/I", ""),
        };
        let program = join(&files.system_folder(), "msiexec.exe");
        let arguments = format!("{switch}{code}{after}");
        return Plan::Start(Launch { command_line: format!("\"{program}\" {arguments}"), program, arguments });
    }
    let stored = match action {
        Action::Change => entry.modify_path.as_deref(),
        Action::Remove | Action::RemoveAsked | Action::ChangeRemove => entry.uninstall_string.as_deref(),
    };
    let Some(stored) = stored.map(str::trim).filter(|s| !s.is_empty()) else { return Plan::Refused(Refusal::NoCommand) };
    match program_of(stored, files) {
        Ok((program, arguments)) => {
            let lower = program.to_ascii_lowercase();
            if !(lower.ends_with(".exe") || lower.ends_with(".com")) {
                return Plan::Refused(Refusal::NotProgram);
            }
            Plan::Start(Launch { program, command_line: stored.to_string(), arguments: arguments.trim_start().to_string() })
        }
        Err(refusal) => Plan::Refused(refusal),
    }
}

fn join(folder: &str, name: &str) -> String {
    format!("{}\\{name}", folder.trim_end_matches('\\'))
}

/// A whole path: `X:\...` or `\\server\...`.
fn absolute(path: &str) -> bool {
    let b = path.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || path.starts_with("\\\\")
}

/// Whether the file part of `path` has an extension (CreateProcess adds ".exe" otherwise).
fn has_extension(path: &str) -> bool {
    path.rsplit(['\\', '/']).next().is_some_and(|name| name.contains('.'))
}

/// The existing file `path` names, as CreateProcess would take it (".exe" added to a name without an
/// extension).
fn existing(path: &str, files: &dyn Files) -> Option<String> {
    if files.is_file(path) {
        return Some(path.to_string());
    }
    let with_exe = format!("{path}.exe");
    (!has_extension(path) && files.is_file(&with_exe)).then_some(with_exe)
}

/// A bare program name, looked for in the system folder, then the Windows folder (never the current
/// folder or the search path).
fn system_program(name: &str, files: &dyn Files) -> Option<String> {
    [files.system_folder(), files.windows_folder()].iter().find_map(|folder| existing(&join(folder, name), files))
}

/// The program a stored command line names, and the rest of the line after its name.
fn program_of<'a>(stored: &'a str, files: &dyn Files) -> Result<(String, &'a str), Refusal> {
    if let Some(inner) = stored.strip_prefix('"') {
        let end = inner.find('"').ok_or(Refusal::NotFound)?;
        let (name, rest) = (&inner[..end], &inner[end + 1..]);
        let found = if absolute(name) { existing(name, files) } else if name.contains(['\\', '/']) { None } else { system_program(name, files) };
        return found.map(|p| (p, rest)).ok_or(Refusal::NotFound);
    }
    let first_end = stored.find(' ').unwrap_or(stored.len());
    let first = &stored[..first_end];
    if !first.contains(['\\', '/']) {
        return system_program(first, files).map(|p| (p, &stored[first_end..])).ok_or(Refusal::NotFound);
    }
    if !absolute(first) {
        return Err(Refusal::NotFound);
    }
    // An unquoted path: every place it could end (each space, and the end), as CreateProcess tries
    // them; exactly one may reach an existing file.
    let ends = stored.match_indices(' ').map(|(i, _)| i).chain(std::iter::once(stored.len()));
    let found: Vec<(String, usize)> = ends.filter_map(|end| existing(&stored[..end], files).map(|p| (p, end))).collect();
    match found.as_slice() {
        [(program, end)] => Ok((program.clone(), &stored[*end..])),
        [] => Err(Refusal::NotFound),
        _ => Err(Refusal::Ambiguous),
    }
}

#[cfg(test)]
mod tests;
