//! How a settings or state file of Bevel95's is read as text: one place for every program, the
//! small `restore-taskbar.exe` included (it has no other file of Bevel95's to lean on). Moved here
//! from `bevel-winkit`'s `state_file` (2026-12-06), which still offers it under its old names.
//!
//! A file that is not there is `Missing` (the program runs on its defaults and may create it). A
//! file that is there but cannot be read (in use for a moment, not UTF-8, UTF-16, holding NUL
//! bytes) is `Unreadable`: it is kept as it is, never converted. A UTF-8 byte-order mark
//! (Notepad's "UTF-8 with BOM") is read as if it were not there.

use std::io;
use std::path::Path;

/// What reading a state file found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// No such file: the defaults (and the file may be created).
    Missing,
    /// The file's text (without a UTF-8 byte-order mark).
    Text(String),
    /// The file is there but cannot be used as text; the reason, for the log.
    Unreadable(String),
}

impl Read {
    /// The text, or `None` for a missing or unreadable file (the defaults).
    pub fn text(self) -> Option<String> {
        match self {
            Read::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Reads `path` as a state file's text. Logs nothing.
pub fn read(path: &Path) -> Read {
    match std::fs::read(path) {
        Ok(bytes) => decode(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Read::Missing,
        Err(e) => Read::Unreadable(format!("it could not be opened ({e})")),
    }
}

/// A state file's bytes as text: UTF-8, with or without a byte-order mark.
pub fn decode(mut bytes: Vec<u8>) -> Read {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Read::Unreadable("it is saved as UTF-16 (Unicode); Bevel95 reads UTF-8".into());
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
    }
    if bytes.contains(&0) {
        return Read::Unreadable("it holds NUL bytes (UTF-16 without a mark, or not text)".into());
    }
    match String::from_utf8(bytes) {
        Ok(text) => Read::Text(text),
        Err(_) => Read::Unreadable("it is not UTF-8 text (an ANSI file with an accented letter?)".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_file_is_text_or_kept_unread() {
        assert_eq!(decode(b"a\n".to_vec()), Read::Text("a\n".into()));
        assert_eq!(decode(b"\xEF\xBB\xBFa".to_vec()), Read::Text("a".into()), "a UTF-8 mark is left out");
        for bad in [&b"\xFF\xFEa\0"[..], b"\xFE\xFF\0a", b"a\0", b"caf\xE9"] {
            assert!(matches!(decode(bad.to_vec()), Read::Unreadable(_)), "{bad:?}");
        }
        assert_eq!(read(Path::new("C:\\surely\\not\\here\\bevel95-state.txt")), Read::Missing);
        assert_eq!(Read::Text("x".into()).text().as_deref(), Some("x"));
        assert_eq!(Read::Missing.text(), None);
    }
}
