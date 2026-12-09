//! Whether a folder lies in a temporary folder: the one deciding code for the bar's start check (a
//! copy started from inside a zip, `copy_check` in the bar's program) and for Undo (an item is never
//! moved or restored back into a temporary folder: the review of 2026-12-09, findings 2 and 7).
//! Moved here from the bar's `copy_check.rs` unchanged, so both use the same rule: the user's and
//! Windows' temporary folders, short (8.3) and long forms alike, never a folder too broad to mean
//! anything.

use std::path::{Path, PathBuf};

/// The temporary folders a zip or archive program unpacks into: the user's (Windows' `GetTempPath`,
/// TEMP, TMP, `%LOCALAPPDATA%\Temp`) and Windows' own.
pub fn temp_folders() -> Vec<PathBuf> {
    narrow_only(candidate_temp_folders(), &Broad::of_this_pc())
}

/// The temporary folders, each in its comparable form, read once (the review of 82544f6, finding 4:
/// Undo asked Windows again for every item of a step).
pub struct Temps(Vec<String>);

impl Temps {
    /// The temporary folders as they are now.
    pub fn now() -> Temps {
        Temps(temp_folders().iter().map(|t| comparable(t)).collect())
    }

    /// Whether the item at the whole path `path` lies in one of them (its folder is one of them or
    /// lies inside one).
    pub fn holds(&self, path: &str) -> bool {
        let Some(dir) = Path::new(path).parent() else { return false };
        let dir = comparable(dir);
        self.0.iter().any(|t| within(&dir, t))
    }
}

/// Whether the item at the whole path `path` lies in one of the temporary folders (`Temps`, read
/// now: for one question; a step of several items reads `Temps::now` once).
pub fn holds(path: &str) -> bool {
    Temps::now().holds(path)
}

/// The folders no temporary folder may be or hold, whatever TEMP and TMP say (the review of
/// 2026-12-06, S7, and of 82544f6, finding 4): the profile (and every folder above it), Windows' own
/// folder (and above it; its `Temp` stays), Program Files (and above it, and anything inside it).
/// A drive's root is never one either (`is_root`).
#[derive(Clone, Debug, Default)]
pub struct Broad {
    pub profiles: Vec<PathBuf>,
    pub windows: Vec<PathBuf>,
    pub program_files: Vec<PathBuf>,
}

impl Broad {
    /// This PC's, from the environment, with Windows' usual places on the system drive when the
    /// environment does not say.
    pub fn of_this_pc() -> Broad {
        let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
        let drive = var("SystemDrive").unwrap_or_else(|| PathBuf::from("C:"));
        let at = |rest: &str| PathBuf::from(format!("{}\\{rest}", drive.display()));
        let mut profiles: Vec<PathBuf> = var("USERPROFILE").into_iter().collect();
        if let (Some(d), Some(p)) = (var("HOMEDRIVE"), var("HOMEPATH")) {
            profiles.push(PathBuf::from(format!("{}{}", d.display(), p.display())));
        }
        let mut windows: Vec<PathBuf> = ["SystemRoot", "windir"].iter().filter_map(|n| var(n)).collect();
        windows.push(at("Windows"));
        let mut program_files: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().filter_map(|n| var(n)).collect();
        program_files.push(at("Program Files"));
        program_files.push(at("Program Files (x86)"));
        Broad { profiles, windows, program_files }
    }
}

/// The temporary folders that are not too broad to mean anything: never empty, a drive's root, the
/// profile or a folder above it, Windows' folder or one above it, Program Files, one above it or one
/// inside it (`Broad`). Such a TEMP or TMP would make every copy below it "temporary".
pub fn narrow_only(list: Vec<PathBuf>, broad: &Broad) -> Vec<PathBuf> {
    list.into_iter()
        .filter(|t| {
            !t.as_os_str().is_empty()
                && !is_root(&comparable(t))
                && !broad.profiles.iter().any(|p| inside(p, t))
                && !broad.windows.iter().any(|w| inside(w, t))
                && !broad.program_files.iter().any(|f| inside(f, t) || inside(t, f))
        })
        .collect()
}

/// Whether a folder in `comparable` form is a drive's root (`c:\`) or a share's top
/// (`\\server\share\`, or `unc\server\share\` as a canonical name reads once its prefix is gone).
pub fn is_root(text: &str) -> bool {
    let t = text.trim_end_matches('\\');
    if let Some(rest) = t.strip_prefix("unc\\").or_else(|| t.strip_prefix("\\\\")) {
        return rest.matches('\\').count() <= 1;
    }
    t.len() <= 2
}

/// Every folder that may be a temporary one, before the broad ones are left out.
fn candidate_temp_folders() -> Vec<PathBuf> {
    let mut list = vec![std::env::temp_dir()];
    for name in ["TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(name) {
            list.push(PathBuf::from(v));
        }
    }
    if let Some(v) = std::env::var_os("LOCALAPPDATA") {
        list.push(PathBuf::from(v).join("Temp"));
    }
    if let Some(v) = std::env::var_os("SystemRoot") {
        let windows = PathBuf::from(v);
        list.push(windows.join("Temp"));
        list.push(windows.join("SystemTemp"));
    }
    list
}

/// A folder's full, long form for comparing (short 8.3 names and links resolved where Windows can),
/// lower case, with one ending backslash. The nearest part of `p` that exists is asked for its final
/// name and the parts below it that do not exist are added as they are, so a folder compares alike
/// whether it exists or not and whether it was named in its short form (a temporary folder under a
/// profile folder in its short form such as `LONGNA~1`, as Windows sets TEMP for many accounts) or
/// its long one.
fn comparable(p: &Path) -> String {
    let (found, rest) = nearest_existing(p);
    comparable_text(&found, &rest)
}

/// The nearest folder of `p` (itself or one above it) that Windows can name in its final form, in
/// that form, and the names below it, top first. When none can be named: `p` as it is, no names.
fn nearest_existing(p: &Path) -> (String, Vec<String>) {
    let mut below = Vec::new();
    let mut at = p;
    loop {
        if let Ok(full) = std::fs::canonicalize(at) {
            below.reverse();
            return (full.to_string_lossy().into_owned(), below);
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                below.push(name.to_string_lossy().into_owned());
                at = parent;
            }
            _ => return (p.to_string_lossy().into_owned(), Vec::new()),
        }
    }
}

/// The comparable text of a folder named `found` (as Windows gave it, or as written) with the names
/// `below` under it: lower case, without the `\\?\` prefix, a share's `\\server\share` written as its
/// final name reads (`unc\server\share`), one ending backslash.
pub fn comparable_text(found: &str, below: &[String]) -> String {
    let lower = found.to_lowercase();
    let mut text = match lower.strip_prefix(r"\\?\") {
        Some(rest) => rest.to_string(),
        None => match lower.strip_prefix(r"\\") {
            Some(share) => format!("unc\\{share}"),
            None => lower,
        },
    };
    for name in below {
        text = format!("{}\\{}", text.trim_end_matches('\\'), name.to_lowercase());
    }
    format!("{}\\", text.trim_end_matches('\\'))
}

/// Whether the folder of comparable text `dir` is the one of `parent` or lies inside it: whole names
/// only (both end in a backslash, so `c:\temp2\` is not inside `c:\temp\`).
pub fn within(dir: &str, parent: &str) -> bool {
    dir.starts_with(parent)
}

/// Whether folder `dir` is `parent` or lies inside it.
pub fn inside(dir: &Path, parent: &Path) -> bool {
    if parent.as_os_str().is_empty() {
        return false;
    }
    within(&comparable(dir), &comparable(parent))
}

/// Whether `a` and `b` name the same folder.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    comparable(a) == comparable(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_compare_by_their_whole_names() {
        let t = std::env::temp_dir();
        assert!(inside(&t.join("x"), &t));
        assert!(inside(&t, &t));
        assert!(!inside(Path::new("C:\\Tempest\\x"), Path::new("C:\\Temp")));
        assert!(inside(Path::new("C:\\TEMP\\x\\"), Path::new("c:\\temp")));
        assert!(!inside(Path::new("C:\\x"), Path::new("")));
    }

    /// S7: a TEMP or TMP set to a drive's root, the profile folder or a folder above it is left out,
    /// so it does not make every copy below it "temporary"; an ordinary temporary folder stays.
    #[test]
    fn a_broad_temporary_folder_is_left_out() {
        let broad = Broad {
            profiles: vec![PathBuf::from("Q:\\People\\Some One")],
            windows: vec![PathBuf::from("Q:\\Win")],
            program_files: vec![PathBuf::from("Q:\\Program Files")],
        };
        let list = vec![
            PathBuf::from("C:\\"),
            PathBuf::from("Q:\\"),
            PathBuf::from("Q:\\People\\Some One"),
            PathBuf::from("Q:\\People"),
            PathBuf::from(""),
            PathBuf::from("Q:\\People\\Some One\\AppData\\Local\\Temp"),
            PathBuf::from("Q:\\Win"),
            PathBuf::from("Q:\\Win\\Temp"),
            PathBuf::from("Q:\\Program Files"),
            PathBuf::from("Q:\\Program Files\\Some App\\Temp"),
            PathBuf::from("Q:\\Scratch\\Temp"),
        ];
        assert_eq!(
            narrow_only(list, &broad),
            [PathBuf::from("Q:\\People\\Some One\\AppData\\Local\\Temp"), PathBuf::from("Q:\\Win\\Temp"), PathBuf::from("Q:\\Scratch\\Temp")]
        );
        // With nothing from the environment: Windows' usual places on the system drive still count.
        let usual = Broad::of_this_pc();
        assert!(usual.windows.iter().any(|w| w.to_string_lossy().ends_with("\\Windows")));
        assert!(usual.program_files.iter().any(|w| w.to_string_lossy().ends_with("\\Program Files")));
        // `Temps` read once answers as `holds`.
        let temps = Temps::now();
        let item = std::env::temp_dir().join("Bevel95 test once.txt").to_string_lossy().into_owned();
        assert!(temps.holds(&item) && holds(&item));
        assert!(is_root("c:\\") && is_root("unc\\server\\share\\") && is_root("\\\\server\\share\\"));
        assert!(!is_root("c:\\temp\\") && !is_root("unc\\server\\share\\temp\\"));
        // This PC's own temporary folders are all narrow ones.
        assert!(temp_folders().iter().any(|t| inside(&std::env::temp_dir().join("x"), t)));
    }

    /// The text arithmetic alone, without Windows: a folder found by Windows and the names below it
    /// that do not exist, the prefixes, a share in both spellings, and whole names only.
    #[test]
    fn comparable_text_joins_whole_names() {
        let below = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(comparable_text(r"\\?\C:\People\Some One", &below(&["Temp", "x"])), r"c:\people\some one\temp\x\");
        assert_eq!(comparable_text(r"C:\People\Some One\", &[]), r"c:\people\some one\");
        assert_eq!(comparable_text(r"\\?\C:\", &below(&["Temp"])), r"c:\temp\");
        assert_eq!(comparable_text(r"\\?\UNC\Server\Share", &below(&["Temp"])), comparable_text(r"\\server\share\temp", &[]));
        assert!(is_root(&comparable_text(r"\\server\share", &[])) && is_root(&comparable_text(r"\\?\UNC\server\share\", &[])));
        assert_eq!(comparable_text("", &[]), "\\");
        let temp = comparable_text(r"C:\Temp", &[]);
        assert!(within(&comparable_text(r"\\?\C:\Temp", &below(&["x"])), &temp));
        assert!(within(&temp, &temp));
        assert!(!within(&comparable_text(r"C:\Temp2", &below(&["x"])), &temp), "a prefix is not a parent");
        assert!(!within(&comparable_text(r"C:\", &below(&["Tempest", "x"])), &temp));
    }

    /// A folder named in its short (8.3) form compares equal to its long form, whether the last part
    /// exists or not (GitHub's runner sets TEMP in the short form). A scratch folder with a long name is
    /// made in the temporary folder and Windows asked for its short name; on a volume without short
    /// names Windows gives the long one back, and the test says so and passes without proving it.
    #[test]
    fn short_and_long_forms_compare_alike() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let long = std::env::temp_dir().join(format!("bevel95 short name check {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&long);
        std::fs::create_dir_all(long.join("there")).unwrap();
        let wide: Vec<u16> = long.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut buffer = vec![0u16; 1024];
        // SAFETY: a null-terminated name and a buffer of the length given.
        let n = unsafe { GetShortPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        assert!(n > 0 && n < buffer.len(), "Windows named the scratch folder");
        let short = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..n]));
        let last = long.file_name().unwrap().to_string_lossy().to_lowercase();
        if short.file_name().unwrap().to_string_lossy().to_lowercase() == last {
            eprintln!("short_and_long_forms_compare_alike: this volume gives no short names; nothing proved");
        } else {
            assert_ne!(short, long);
        }
        for (a, b) in [(&short, &long), (&long, &short)] {
            assert!(inside(&a.join("there"), b), "an existing last part");
            assert!(inside(&a.join("not there"), b), "a missing last part");
            assert!(inside(&a.join("not there").join("deeper"), b), "two missing parts");
            assert!(inside(a, b) && same_folder(a, b));
            assert!(!inside(Path::new(&format!("{}2", a.display())).join("x").as_path(), b), "a prefix is not a parent");
        }
        // `holds` (Undo's question) in both forms: an item in the temporary folder, in a folder
        // below it, gone or not; an item elsewhere is not.
        let item = "Bevel95 test item.txt";
        for base in [&short, &long] {
            assert!(holds(&base.join("there").join(item).to_string_lossy()));
            assert!(holds(&base.join("gone").join(item).to_string_lossy()), "its folder gone");
        }
        assert!(holds(&std::env::temp_dir().join(item).to_string_lossy()), "directly in it");
        assert!(!holds(&Path::new(env!("CARGO_MANIFEST_DIR")).join(item).to_string_lossy()));
        std::fs::remove_dir_all(&long).unwrap();
    }
}
