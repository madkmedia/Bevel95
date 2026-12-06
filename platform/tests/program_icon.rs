//! What every program carries from `tools/build/program_icon.rs`: its icon (extracted the way a
//! Windows shortcut does), its version information and its application manifest (read out of the
//! built file's resources).
#![cfg(all(windows, target_env = "msvc"))]

use std::ptr::null_mut;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, PrivateExtractIconsW};

const EXE: &str = env!(concat!("CARGO_BIN_EXE_", env!("CARGO_PKG_NAME")));

#[test]
fn shell_can_extract_each_embedded_size() {
    let path: Vec<u16> = EXE.encode_utf16().chain([0]).collect();
    for (i, size) in [16, 32, 48, 64, 256].into_iter().enumerate() {
        let mut icon = null_mut();
        let mut id = 0;
        // SAFETY: terminated path and writable output slots for one icon.
        let count = unsafe { PrivateExtractIconsW(path.as_ptr(), 0, size, size, &mut icon, &mut id, 1, 0) };
        assert_eq!(count, 1, "{size}px icon in {EXE}");
        assert!(!icon.is_null());
        // SAFETY: the extraction call handed ownership of this handle to us.
        unsafe { DestroyIcon(icon) };
        assert_eq!(id, (i + 1) as u32, "Windows should find a native {size}px frame");
    }
}

#[test]
fn says_who_it_is() {
    let file = std::fs::read(EXE).unwrap();
    let block = resource(&file, 16, 1).expect("version information (RT_VERSION 1)");
    let root = node(block);
    assert_eq!(root.key, "VS_VERSION_INFO");
    let version = format!(
        "{}.{}.{}.0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let numbers: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
    let word = |i: usize| u32::from_le_bytes(root.value[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!(word(0), 0xfeef_04bd, "VS_FIXEDFILEINFO's signature");
    for at in [2, 4] {
        // The file version, then the product version.
        assert_eq!(word(at), (numbers[0] << 16) | numbers[1]);
        assert_eq!(word(at + 1), (numbers[2] << 16) | numbers[3]);
    }

    let strings = root.children.iter().find(|c| c.key == "StringFileInfo").expect("StringFileInfo");
    let table = strings.children.iter().find(|c| c.key == "040904B0").expect("the US English, Unicode table");
    let text = |key: &str| -> String {
        let found = table.children.iter().find(|c| c.key == key).unwrap_or_else(|| panic!("{key} in {EXE}"));
        let words: Vec<u16> = found.value.as_chunks::<2>().0.iter().map(|&w| u16::from_le_bytes(w)).collect();
        String::from_utf16(&words).unwrap().trim_end_matches('\0').to_string()
    };
    let name = format!("{}.exe", env!("CARGO_PKG_NAME"));
    assert_eq!(text("FileVersion"), version);
    assert_eq!(text("ProductVersion"), version);
    assert_eq!(text("ProductName"), "Bevel95");
    assert_eq!(text("CompanyName"), "madkmedia");
    assert_eq!(text("InternalName"), name);
    assert_eq!(text("OriginalFilename"), name);
    let description = text("FileDescription");
    assert!(description.starts_with("Bevel95 ") && description.len() > 10, "FileDescription {description:?}");

    let vars = root.children.iter().find(|c| c.key == "VarFileInfo").expect("VarFileInfo");
    let translation = vars.children.iter().find(|c| c.key == "Translation").expect("Translation");
    assert_eq!(translation.value, 0x04b0_0409u32.to_le_bytes());
}

#[test]
fn carries_its_manifest() {
    let file = std::fs::read(EXE).unwrap();
    let manifest = std::str::from_utf8(resource(&file, 24, 1).expect("a manifest (RT_MANIFEST 1)")).unwrap();
    assert!(manifest.contains(r#"level="asInvoker" uiAccess="false""#), "{manifest}");
    assert!(manifest.contains("{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"), "Windows 10 and 11: {manifest}");
    // Each program sets its DPI awareness by call; a manifest saying it too would change that.
    assert!(!manifest.to_ascii_lowercase().contains("dpiaware"), "{manifest}");
    assert!(!manifest.contains("longPathAware"), "{manifest}");
}

fn u16_at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}

fn u32_at(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}

/// The data of the resource with a numeric type and name (the first language), from a PE32+ file.
fn resource(file: &[u8], kind: usize, id: usize) -> Option<&[u8]> {
    let pe = u32_at(file, 0x3c);
    assert_eq!(&file[pe..pe + 4], b"PE\0\0");
    let sections = u16_at(file, pe + 6);
    let optional = pe + 24;
    assert_eq!(u16_at(file, optional), 0x20b, "a 64-bit program");
    // The data directories start 112 bytes in; the resources are the third.
    let rsrc_rva = u32_at(file, optional + 112 + 2 * 8);
    let table = optional + u16_at(file, pe + 20);
    let offset_of = |rva: usize| -> usize {
        (0..sections)
            .map(|i| table + i * 40)
            .find_map(|s| {
                let size = u32_at(file, s + 8).max(u32_at(file, s + 16));
                let (start, raw) = (u32_at(file, s + 12), u32_at(file, s + 20));
                (start..start + size).contains(&rva).then(|| rva - start + raw)
            })
            .expect("an address inside a section")
    };
    let root = offset_of(rsrc_rva);
    // One level of the resource tree: the entry with this number, or the first one.
    let step = |dir: usize, want: Option<usize>| -> Option<usize> {
        let count = u16_at(file, dir + 12) + u16_at(file, dir + 14);
        (0..count)
            .map(|i| dir + 16 + i * 8)
            .find(|&e| want.is_none_or(|w| u32_at(file, e) == w))
            .map(|e| u32_at(file, e + 4))
    };
    let kinds = step(root, Some(kind))?;
    let names = step(root + (kinds & 0x7fff_ffff), Some(id))?;
    let entry = step(root + (names & 0x7fff_ffff), None)?;
    let data = root + entry;
    let start = offset_of(u32_at(file, data));
    Some(&file[start..start + u32_at(file, data + 4)])
}

/// One block of the version information, with its value and children.
struct Node<'a> {
    key: String,
    value: &'a [u8],
    children: Vec<Node<'a>>,
}

fn node(b: &[u8]) -> Node<'_> {
    let len = u16_at(b, 0);
    let value_len = u16_at(b, 2);
    let text = u16_at(b, 4) == 1;
    let mut at = 6;
    let mut key = Vec::new();
    while u16_at(b, at) != 0 {
        key.push(u16_at(b, at) as u16);
        at += 2;
    }
    at = (at + 2).next_multiple_of(4);
    let value_bytes = if text { value_len * 2 } else { value_len };
    let value = &b[at..at + value_bytes];
    at = (at + value_bytes).next_multiple_of(4);
    let mut children = Vec::new();
    while at < len {
        let child = node(&b[at..len]);
        at = (at + u16_at(b, at)).next_multiple_of(4);
        children.push(child);
    }
    Node { key: String::from_utf16(&key).unwrap(), value, children }
}
