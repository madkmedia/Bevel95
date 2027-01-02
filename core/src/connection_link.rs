//! A shortcut to a network connection (GitHub issue 128): made from Windows' Network Connections
//! folder (ncpa.cpl), it names no file but a list of shell items, the last one the connection, one
//! before it that folder. The looks show their own picture of a connection for it
//! (`file_kinds::Kind::LocalArea`, `DialUp`); everything else about the shortcut stays Windows'.
//!
//! Only the shortcut file's own bytes are read here ([MS-SHLLINK]: a header of 76 bytes, then the
//! item list, then, as the flags say, where the target is, its texts and its icon). Nothing is
//! asked of Windows and no name is taken out of it.

use crate::file_kinds::Kind;

/// A GUID as Windows stores it in bytes.
pub type Guid = [u8; 16];

/// The Network Connections folder, {7007ACC7-3202-11D1-AAD2-00805FC1270E}: the same since Windows
/// 2000.
const CONNECTIONS_FOLDER: Guid = [0xC7, 0xAC, 0x07, 0x70, 0x02, 0x32, 0xD1, 0x11, 0xAA, 0xD2, 0x00, 0x80, 0x5F, 0xC1, 0x27, 0x0E];

/// The most of a shortcut file that is looked at: its header, the longest item list, its texts.
pub const MOST_BYTES: u64 = 256 * 1024;

const HEADER: usize = 0x4C;
const HAS_ITEM_LIST: u32 = 0x1;
const HAS_LINK_INFO: u32 = 0x2;
/// The five texts after them, in this order: description, relative path, working folder, arguments, icon.
const TEXTS: [u32; 5] = [0x4, 0x8, 0x10, 0x20, HAS_ICON];
const HAS_ICON: u32 = 0x40;
const UNICODE: u32 = 0x80;

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn holds(item: &[u8], guid: &Guid) -> bool {
    item.windows(guid.len()).any(|w| w == guid)
}

/// The connection's own item in the shortcut file `link`, `None` when the shortcut is to anything
/// else (a file, the Network Connections folder itself), is cut short, or carries an icon the
/// person chose (a file's own picture wins, as everywhere: `file_kinds::Choice`).
pub fn connection(link: &[u8]) -> Option<&[u8]> {
    if u32_at(link, 0)? as usize != HEADER {
        return None;
    }
    let flags = u32_at(link, 0x14)?;
    if flags & HAS_ITEM_LIST == 0 {
        return None;
    }
    let end = HEADER + 2 + u16_at(link, HEADER)?;
    let list = link.get(HEADER + 2..end)?;
    // Each item: its length with these two bytes, then what it is; a length of 0 ends the list.
    let (mut at, mut last, mut inside) = (0, None, false);
    loop {
        let n = u16_at(list, at)?;
        if n == 0 {
            break;
        }
        let item = list.get(at..at + n).filter(|i| i.len() > 2)?;
        // (the item before this one was an ancestor)
        inside |= last.is_some_and(|l| holds(l, &CONNECTIONS_FOLDER));
        last = Some(item);
        at += n;
    }
    let item = last.filter(|i| inside && !holds(i, &CONNECTIONS_FOLDER))?;
    (flags & HAS_ICON == 0 || windows_icon(link, end, flags)?).then_some(item)
}

/// Whether the shortcut's icon is from the files Windows itself takes a connection's from.
fn windows_icon(link: &[u8], mut at: usize, flags: u32) -> Option<bool> {
    if flags & HAS_LINK_INFO != 0 {
        at = at.checked_add(u32_at(link, at)? as usize)?;
    }
    let width = if flags & UNICODE != 0 { 2 } else { 1 };
    for text in TEXTS {
        if flags & text == 0 {
            continue;
        }
        let bytes = link.get(at + 2..at + 2 + u16_at(link, at)? * width)?;
        if text == HAS_ICON {
            let name: String = bytes.chunks(width).map(|c| if c[1..].iter().all(|&b| b == 0) { char::from(c[0]) } else { '?' }).collect();
            let file = name.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
            return Some(file.is_empty() || ["netshell.dll", "ncpa.cpl", "netcenter.dll"].contains(&file.as_str()));
        }
        at += 2 + bytes.len();
    }
    None
}

/// What kind of connection `item` is: a local area one (a cable, Wi-Fi) when it holds the GUID of
/// one of this PC's network adapters (`adapters`, as the registry names them); any other is one
/// that is dialled (a modem, a broadband or a VPN connection). No adapter known: a local area one.
pub fn kind(item: &[u8], adapters: &[Guid]) -> Kind {
    if adapters.is_empty() || adapters.iter().any(|g| holds(item, g)) { Kind::LocalArea } else { Kind::DialUp }
}

/// "{4D36E972-E325-11CE-BFC1-08002BE10318}" as its bytes.
pub fn guid(text: &str) -> Option<Guid> {
    let inner = text.strip_prefix('{')?.strip_suffix('}')?;
    let parts: Vec<&str> = inner.split('-').collect();
    if parts.iter().map(|p| p.len()).ne([8, 4, 4, 4, 12]) || !inner.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()) {
        return None;
    }
    let n = |s: &str| u64::from_str_radix(s, 16).ok();
    let mut out = [0; 16];
    out[..4].copy_from_slice(&(n(parts[0])? as u32).to_le_bytes());
    out[4..6].copy_from_slice(&(n(parts[1])? as u16).to_le_bytes());
    out[6..8].copy_from_slice(&(n(parts[2])? as u16).to_le_bytes());
    out[8..10].copy_from_slice(&(n(parts[3])? as u16).to_be_bytes());
    out[10..].copy_from_slice(&n(parts[4])?.to_be_bytes()[2..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MADE_UP: &str = "{11223344-5566-7788-99AA-BBCCDDEEFF00}";

    /// A shortcut file with `items` in its list and, if any, an icon.
    fn link(items: &[&[u8]], icon: Option<&str>) -> Vec<u8> {
        let mut b = vec![0; HEADER];
        b[0] = HEADER as u8;
        b[0x14] = (HAS_ITEM_LIST | UNICODE | 0x4 | if icon.is_some() { HAS_ICON } else { 0 }) as u8;
        let size: usize = items.iter().map(|i| i.len() + 2).sum::<usize>() + 2;
        b.extend((size as u16).to_le_bytes());
        for i in items {
            b.extend((i.len() as u16 + 2).to_le_bytes());
            b.extend(*i);
        }
        b.extend([0, 0]);
        for text in ["made up"].into_iter().chain(icon) {
            b.extend((text.len() as u16).to_le_bytes());
            b.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        }
        b
    }

    fn folder_item() -> Vec<u8> {
        // (as the Control Panel's items hold theirs: a few bytes, then the GUID)
        [&[0x71, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], &CONNECTIONS_FOLDER].concat()
    }

    #[test]
    fn a_connections_item_is_found_and_nothing_else() {
        let id = guid(MADE_UP).unwrap();
        assert_eq!(id, [0x44, 0x33, 0x22, 0x11, 0x66, 0x55, 0x88, 0x77, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0]);
        assert_eq!(guid("{7007ACC7-3202-11D1-AAD2-00805FC1270E}"), Some(CONNECTIONS_FOLDER));
        let (panel, folder) = (vec![0x1F; 18], folder_item());
        let connection_item = [&[0xFF, 0x4E, 1, 0][..], &id, &[3, 0, 0, 0]].concat();
        let whole = link(&[&panel, &folder, &connection_item], None);
        let found = connection(&whole).unwrap();
        assert_eq!(found[2..], connection_item);
        // By the adapters of the PC: one of them, none of them, none known.
        let other = guid("{00000000-1111-2222-3333-444444444444}").unwrap();
        assert_eq!(kind(found, &[other, id]), Kind::LocalArea);
        assert_eq!(kind(found, &[other]), Kind::DialUp);
        assert_eq!(kind(found, &[]), Kind::LocalArea);
        // The folder itself, another place, a file's list, nothing.
        assert_eq!(connection(&link(&[&panel, &folder], None)), None);
        assert_eq!(connection(&link(&[&panel, &connection_item], None)), None);
        assert_eq!(connection(&link(&[], None)), None);
        // An icon of the person's own stays; Windows' own is no choice of theirs.
        let with = |icon| link(&[&panel, &folder, &connection_item], Some(icon));
        assert_eq!(connection(&with("C:\\Pictures\\mine.ico")), None);
        assert!(connection(&with("%SystemRoot%\\system32\\NetShell.dll")).is_some());
        // Cut short anywhere, or not a shortcut: never a panic, never a connection made up.
        for n in 0..whole.len() {
            let _ = connection(&whole[..n]);
        }
        for n in 0..HEADER + 2 + panel.len() + folder.len() + 4 {
            assert_eq!(connection(&whole[..n]), None, "{n}");
        }
        assert_eq!(connection(b"not a shortcut, only some words that go on for a while and then a little more of them"), None);
    }

    #[test]
    fn only_a_whole_guid_is_one() {
        for bad in ["", "{}", "11223344-5566-7788-99AA-BBCCDDEEFF00", "{11223344-5566-7788-99AA-BBCCDDEEFF0}", "{1122334G-5566-7788-99AA-BBCCDDEEFF00}", "Descriptions"] {
            assert_eq!(guid(bad), None, "{bad}");
        }
    }
}
