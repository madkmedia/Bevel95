//! What was typed into a folder window's address bar, in every look (GitHub issue 101: "Downloads"
//! typed into the 7 look's Explorer opened Windows' own Explorer). A folder, however it is written, is
//! shown in the window itself; only what is no folder is handed to Windows as Run would hand it (a web
//! address, a program, a file).
//!
//! In this order: the places by name ("Desktop", "My Computer" and the drives, `address::typed_place`,
//! in English and in the language in use), a whole path or a name in the folder shown, a known
//! folder's name ("Downloads", "Documents\Letters"), a name in the person's own folder. Before that,
//! quotation marks are taken off, `%NAME%` is replaced by what it stands for, and a folder's
//! `file:` address becomes its path.

use super::address::typed_place;
use super::history::Place;
use crate::language::tr;
use crate::text::same_name;

/// A folder Windows knows by name, wherever it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
    Favorites,
}

impl Known {
    pub const ALL: [Known; 6] = [Known::Downloads, Known::Documents, Known::Pictures, Known::Music, Known::Videos, Known::Favorites];

    /// The names it is typed by: as Vista and 7 wrote it, then as the older Windows did.
    fn names(self) -> &'static [&'static str] {
        match self {
            Known::Downloads => &["Downloads"],
            Known::Documents => &["Documents", "My Documents"],
            Known::Pictures => &["Pictures", "My Pictures"],
            Known::Music => &["Music", "My Music"],
            Known::Videos => &["Videos", "My Videos"],
            Known::Favorites => &["Favorites"],
        }
    }
}

/// What the resolving asks of the PC (the tests give a made-up one).
pub trait World {
    /// A folder is there (never asked of anything but a whole path).
    fn is_folder(&self, path: &str) -> bool;
    /// A file or folder is there (as `is_folder`).
    fn exists(&self, path: &str) -> bool;
    /// Where a known folder is kept.
    fn known(&self, folder: Known) -> Option<String>;
    /// Windows' own name for it, in Windows' language ("Dokumente").
    fn shown_name(&self, folder: Known) -> Option<String>;
    /// An environment variable.
    fn variable(&self, name: &str) -> Option<String>;
    /// The person's own folder.
    fn profile(&self) -> Option<String>;
}

/// Where the typed text leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Nothing was typed.
    Nothing,
    /// Shown in the window.
    Place(Place),
    /// No folder: handed to Windows to open.
    Open(String),
}

/// `text` as typed; `drives`: My Computer's drives (root, name); `shown`: the folder the window shows.
pub fn resolve(text: &str, drives: &[(String, String)], shown: Option<&str>, world: &dyn World) -> Typed {
    let as_typed = text.trim();
    if as_typed.is_empty() {
        return Typed::Nothing;
    }
    let plain = expanded(unquoted(as_typed), world);
    let plain = from_file_address(&plain).unwrap_or(plain);
    if let Some(place) = named_place(&plain) {
        return Typed::Place(place);
    }
    let folder = |path: String| (is_whole(&path) && world.is_folder(&path)).then_some(Place::Folder(path));
    let found = match typed_place(&plain, drives, shown) {
        Some(Place::Folder(path)) => match folder(path.clone()) {
            Some(place) => return Typed::Place(place),
            // A file by its whole path; else what was typed (a program Windows finds, an address).
            None => (is_whole(&path) && world.exists(&path)).then_some(path),
        },
        Some(place) => return Typed::Place(place),
        None => return Typed::Nothing,
    };
    let known = known_path(&plain, world).and_then(folder);
    // Windows, handed a bare name, would look in the person's own folder too, and open what it finds
    // there in its own Explorer.
    let own = || {
        let home = is_relative(&plain).then(|| world.profile()).flatten()?;
        match typed_place(&plain, &[], Some(&home)) {
            Some(Place::Folder(path)) => folder(path),
            _ => None,
        }
    };
    if let Some(file) = found {
        return Typed::Open(file);
    }
    // (Vista's and 7's word for it, after a folder of that name.)
    let computer = || (same_name("Computer", &plain) || same_name(tr("Computer"), &plain)).then_some(Place::MyComputer);
    known.or_else(computer).or_else(own).map_or_else(|| Typed::Open(as_typed.to_string()), Typed::Place)
}

/// The places with no path, by the names the looks give them.
fn named_place(text: &str) -> Option<Place> {
    let is = |names: &[&'static str]| names.iter().any(|n| same_name(n, text) || same_name(tr(n), text));
    if is(&["My Computer"]) {
        Some(Place::MyComputer)
    } else if is(&["Desktop"]) {
        Some(Place::Desktop)
    } else if is(&["Recycle Bin"]) {
        Some(Place::RecycleBin)
    } else {
        None
    }
}

/// A known folder's name, or a path beginning with one ("Documents\Letters", "shell:Downloads").
fn known_path(text: &str, world: &dyn World) -> Option<String> {
    let text = match text.get(..6) {
        Some(s) if s.eq_ignore_ascii_case("shell:") => &text[6..],
        _ => text,
    };
    if !is_relative(text) {
        return None;
    }
    let (first, rest) = text.split_once(['\\', '/']).unwrap_or((text, ""));
    let named = |k: &Known| k.names().iter().any(|n| same_name(n, first) || same_name(tr(n), first));
    let folder = Known::ALL
        .into_iter()
        .find(named)
        .or_else(|| Known::ALL.into_iter().find(|&k| world.shown_name(k).is_some_and(|n| same_name(&n, first))))?;
    let base = world.known(folder)?;
    let rest = rest.trim_matches(['\\', '/']).replace('/', "\\");
    // (Never out of the folder named: ".." is read from the person's own folder.)
    if rest.split('\\').any(|part| part == "..") {
        return None;
    }
    Some(if rest.is_empty() { base } else { format!("{}\\{rest}", base.trim_end_matches('\\')) })
}

/// A name or a path that says neither its drive, its server nor its drive's root.
fn is_relative(text: &str) -> bool {
    !text.is_empty() && !text.contains(':') && !text.starts_with(['\\', '/'])
}

/// A path that means the same wherever one stands: "C:\..." or "\\server\...".
fn is_whole(path: &str) -> bool {
    let b = path.as_bytes();
    path.starts_with("\\\\") || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
}

fn unquoted(text: &str) -> &str {
    match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(inner) if !inner.contains('"') && !inner.trim().is_empty() => inner.trim(),
        _ => text,
    }
}

/// `%NAME%` replaced by its value, once; a name that stands for nothing stays as typed.
fn expanded(text: &str, world: &dyn World) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%').and_then(|(name, tail)| Some((world.variable(name).filter(|_| !name.is_empty())?, tail))) {
            Some((value, tail)) => {
                out.push_str(&value);
                rest = tail;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// The path of a "file:///C:/..." or "file://server/..." address.
fn from_file_address(text: &str) -> Option<String> {
    let rest = text.get(..5).filter(|s| s.eq_ignore_ascii_case("file:")).map(|_| &text[5..])?;
    let path = match rest.strip_prefix("///") {
        Some(local) => local.to_string(),
        None => format!("\\\\{}", rest.strip_prefix("//")?),
    };
    let mut bytes = Vec::with_capacity(path.len());
    let raw = path.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        let code = (raw[i] == b'%').then(|| path.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        bytes.push(code.unwrap_or(raw[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    let path = String::from_utf8(bytes).ok()?.replace('/', "\\");
    is_whole(&path).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, with_language};

    /// A made-up PC: the folders and files listed, Downloads kept on another drive.
    struct Made {
        folders: &'static [&'static str],
        files: &'static [&'static str],
    }

    const PC: Made = Made {
        folders: &[
            "C:\\", "C:\\Users", "C:\\Users\\someone", "C:\\Users\\someone\\Documents", "C:\\Users\\someone\\Documents\\Letters",
            "C:\\Users\\someone\\Old things", "D:\\Got", "D:\\Got\\Set ups", "D:\\Work", "D:\\Work\\Music", "D:\\Work\\Plans",
            "\\\\server\\share\\team", "C:\\Users\\someone\\Pictures", "C:\\100% done",
        ],
        files: &["D:\\Work\\notes.txt", "C:\\Tools\\tool.exe"],
    };

    fn has(list: &[&str], path: &str) -> bool {
        list.iter().any(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(path.trim_end_matches('\\')))
    }

    impl World for Made {
        fn is_folder(&self, path: &str) -> bool {
            assert!(is_whole(path), "only a whole path is asked: {path}");
            has(self.folders, path)
        }
        fn exists(&self, path: &str) -> bool {
            assert!(is_whole(path), "only a whole path is asked: {path}");
            has(self.files, path) || has(self.folders, path)
        }
        fn known(&self, folder: Known) -> Option<String> {
            Some(match folder {
                Known::Downloads => "D:\\Got".into(),
                Known::Documents => "C:\\Users\\someone\\Documents".into(),
                Known::Pictures => "C:\\Users\\someone\\Pictures".into(),
                // Not there on the disk.
                Known::Music => "C:\\Users\\someone\\Music".into(),
                Known::Videos | Known::Favorites => return None,
            })
        }
        fn shown_name(&self, folder: Known) -> Option<String> {
            (folder == Known::Documents).then(|| "Dokumente".into())
        }
        fn variable(&self, name: &str) -> Option<String> {
            match name.to_ascii_uppercase().as_str() {
                "USERPROFILE" => Some("C:\\Users\\someone".into()),
                "PLACE" => Some("%USERPROFILE%".into()),
                _ => None,
            }
        }
        fn profile(&self) -> Option<String> {
            Some("C:\\Users\\someone".into())
        }
    }

    fn go(text: &str, shown: Option<&str>) -> Typed {
        resolve(text, &[("C:\\".into(), "Local Disk (C:)".into())], shown, &PC)
    }

    fn folder(path: &str) -> Typed {
        Typed::Place(Place::Folder(path.into()))
    }

    fn open(text: &str) -> Typed {
        Typed::Open(text.into())
    }

    /// Wherever the window stands (Computer, as Windows key + E opens it, or a folder).
    const EVERYWHERE: [Option<&str>; 3] = [None, Some("C:\\Users"), Some("D:\\Work")];

    /// GitHub issue 101.
    #[test]
    fn a_known_folders_name_goes_there_from_everywhere() {
        for shown in EVERYWHERE {
            for text in ["Downloads", "downloads", "  Downloads ", "\"Downloads\"", "shell:Downloads", "Downloads\\"] {
                assert_eq!(go(text, shown), folder("D:\\Got"), "{text} from {shown:?}");
            }
            assert_eq!(go("Documents", shown), folder("C:\\Users\\someone\\Documents"));
            assert_eq!(go("My Documents", shown), folder("C:\\Users\\someone\\Documents"));
            assert_eq!(go("Dokumente", shown), folder("C:\\Users\\someone\\Documents"), "Windows' own name for it");
            assert_eq!(go("Documents\\Letters", shown), folder("C:\\Users\\someone\\Documents\\Letters"));
            assert_eq!(go("downloads/Set ups/", shown), folder("D:\\Got\\Set ups"));
            assert_eq!(go("Desktop", shown), Typed::Place(Place::Desktop));
            assert_eq!(go("Computer", shown), Typed::Place(Place::MyComputer));
            assert_eq!(go("my computer", shown), Typed::Place(Place::MyComputer));
        }
    }

    #[test]
    fn the_looks_own_words_are_known_beside_the_english_ones() {
        with_language(Language::Fr, || {
            for (text, place) in [
                ("Ordinateur", Typed::Place(Place::MyComputer)),
                ("Computer", Typed::Place(Place::MyComputer)),
                ("Mes documents", folder("C:\\Users\\someone\\Documents")),
                ("images", folder("C:\\Users\\someone\\Pictures")),
                ("Pictures", folder("C:\\Users\\someone\\Pictures")),
                ("Downloads", folder("D:\\Got")),
            ] {
                assert_eq!(go(text, None), place, "{text}");
            }
        });
        assert_eq!(go("Ordinateur", None), open("Ordinateur"), "not a word of English");
    }

    #[test]
    fn a_whole_path_goes_there_however_it_is_written() {
        for shown in EVERYWHERE {
            for text in [
                "C:\\Users\\someone",
                "C:\\Users\\someone\\",
                "\"C:\\Users\\someone\"",
                "%USERPROFILE%",
                "%userprofile%\\",
                "file:///C:/Users/someone",
            ] {
                assert_eq!(go(text, shown), folder("C:\\Users\\someone"), "{text}");
            }
            assert_eq!(go("%USERPROFILE%\\Documents", shown), folder("C:\\Users\\someone\\Documents"));
            assert_eq!(go("file:///C:/Users/someone/Old%20things", shown), folder("C:\\Users\\someone\\Old things"));
            assert_eq!(go("\\\\server\\share\\team", shown), folder("\\\\server\\share\\team"));
            assert_eq!(go("file://server/share/team", shown), folder("\\\\server\\share\\team"));
            assert_eq!(go("c:", shown), folder("c:\\"));
            assert_eq!(go("Local Disk (C:)", shown), folder("C:\\"));
            assert_eq!(go("C:\\100% done", shown), folder("C:\\100% done"), "a percent sign in a name");
        }
    }

    #[test]
    fn a_name_in_the_folder_shown_comes_before_a_known_folder() {
        assert_eq!(go("Plans", Some("D:\\Work")), folder("D:\\Work\\Plans"));
        assert_eq!(go("..", Some("D:\\Work\\Plans")), folder("D:\\Work"));
        assert_eq!(go("Music", Some("D:\\Work")), folder("D:\\Work\\Music"));
        assert_eq!(go("Old things", None), folder("C:\\Users\\someone\\Old things"), "Windows would find it there too");
        // A known folder that is not on the disk is no folder.
        assert_eq!(go("Music", None), open("Music"));
    }

    #[test]
    fn only_what_is_no_folder_goes_to_windows() {
        for shown in EVERYWHERE {
            for text in ["https://example.com/a", "example.com", "notepad", "calc.exe", "shell:Fonts", "mailto:someone", "%NOTHING%", "C:\\Not\\there", "100%"] {
                assert_eq!(go(text, shown), open(text), "{text}, as typed");
            }
            assert_eq!(go("C:\\Tools\\tool.exe", shown), open("C:\\Tools\\tool.exe"));
            assert_eq!(go("", shown), Typed::Nothing);
            assert_eq!(go("  ", shown), Typed::Nothing);
        }
        assert_eq!(go("notes.txt", Some("D:\\Work")), open("D:\\Work\\notes.txt"), "a file in the folder shown, by its whole path");
        // A value is put in once and not looked through again.
        assert_eq!(go("%PLACE%", None), open("%PLACE%"));
        assert_eq!(go("Documents\\..\\..", None), folder("C:\\Users"), "from the person's own folder");
    }
}
