use rustype_desktop::{profile::*, require, root, wide};
use std::{
    ffi::{CString, c_char},
    fs, io,
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    Globalization::GetUserDefaultUILanguage,
    System::{Com::*, LibraryLoader::*},
    UI::{Controls::Dialogs::*, WindowsAndMessaging::*},
};
#[path = "../languages.rs"]
mod languages;
#[path = "../../src/preference_fields.rs"]
mod preference_fields;
use preference_fields::FIELDS;

pub fn translate(key: &str) -> &str {
    // Administrative prompts must not use text supplied by language packs.
    let language = match get("Language", 0) {
        n @ 1..=3 => n,
        _ => {
            let id = unsafe { GetUserDefaultUILanguage() };
            if id & 1023 != 4 {
                1
            } else if matches!(id >> 10, 1 | 3 | 5) {
                3
            } else {
                2
            }
        }
    };
    if language == 1 {
        return key;
    }
    include_str!("../../locales/ui.tsv")
        .lines()
        .find_map(|row| {
            let mut fields = row.split('\t');
            if fields.next()? == key {
                fields.nth(language as usize - 2)
            } else {
                None
            }
        })
        .unwrap_or(key)
}
fn choose(words: bool, import: bool) -> io::Result<Option<String>> {
    let (ext, label, name) = if words {
        ("rtwords", "Personal dictionary", "Rustype-words")
    } else {
        ("rtprefs", "Preferences", "Rustype-settings")
    };
    let filter = wide(&format!("{} (*.{ext})\0*.{ext}\0", translate(label)));
    let suffix = wide(ext);
    let mut file = [0u16; 32768];
    if !import {
        let initial = wide(name);
        file[..initial.len()].copy_from_slice(&initial);
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: suffix.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as _,
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | if import {
                OFN_FILEMUSTEXIST
            } else {
                OFN_OVERWRITEPROMPT
            },
        ..Default::default()
    };
    let accepted = unsafe {
        if import {
            GetOpenFileNameW(&mut dialog)
        } else {
            GetSaveFileNameW(&mut dialog)
        }
    };
    if accepted == 0 {
        require(unsafe { CommDlgExtendedError() } == 0, "File dialog failed")?;
        return Ok(None);
    }
    let n = file
        .iter()
        .position(|c| *c == 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(Some(
        String::from_utf16(&file[..n]).map_err(io::Error::other)?,
    ))
}
fn engine(dir: &Path, marker: &str) -> io::Result<std::path::PathBuf> {
    let build = marker.lines().next().unwrap_or("");
    require(
        build.len() == 17
            && build.starts_with('v')
            && build[1..]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_lowercase()),
        "Invalid engine marker",
    )?;
    Ok(dir.join(build).join("RustypeEngine-x64.dll"))
}
fn transfer(library: &Path, path: &str, op: u32, values: &mut [i32]) -> io::Result<()> {
    let name = CString::new(path).map_err(io::Error::other)?;
    let dll = wide(library.to_str().ok_or(io::ErrorKind::InvalidData)?);
    unsafe {
        let module = LoadLibraryExW(
            dll.as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        let ok = GetProcAddress(module, c"rt_transfer".as_ptr().cast()).is_some_and(|address| {
            type Transfer = unsafe extern "C" fn(*const c_char, u32, *mut i32, usize) -> i32;
            let exchange: Transfer = std::mem::transmute(address);
            exchange(name.as_ptr(), op, values.as_mut_ptr(), values.len()) == 1
        });
        FreeLibrary(module);
        require(ok, "Backup failed")
    }
}
fn message(text: &str, title: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(translate(text)).as_ptr(),
            wide(translate(title)).as_ptr(),
            flags,
        )
    }
}
pub fn run(op: u32) -> io::Result<()> {
    let words = op < 2;
    let import = op % 2 == 1;
    let path = unsafe {
        require(
            CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _) >= 0,
            "Could not open file dialog",
        )?;
        let result = choose(words, import);
        CoUninitialize();
        result?
    };
    let Some(path) = path else { return Ok(()) };
    if import
        && message(
            if words {
                "Merge this dictionary? Existing words are kept."
            } else {
                "Replace appearance and typing preferences with this backup?"
            },
            "Import",
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) != IDYES
    {
        return Ok(());
    }
    let dir = root()?;
    let library = engine(
        &dir,
        &fs::read_to_string(dir.join("channel-v1/current.txt"))?,
    )?;
    let packs = languages::installed();
    let mut values: Vec<_> = FIELDS
        .iter()
        .map(|&(k, min, max)| {
            let default = DEFAULTS
                .iter()
                .find(|(name, _)| *name == k)
                .map_or(0, |&(_, v)| v);
            get(k, default).clamp(min, max)
        })
        .collect();
    values.extend(packs.iter().map(|p| i32::from(get(&p.key(), 0) == 1)));
    transfer(&library, &path, op, &mut values)?;
    if op == 3 {
        // Excludes system shortcuts, update preferences and machine-local keys.
        for ((key, _, _), value) in FIELDS.iter().zip(&values) {
            require(put(key, *value), "Settings couldn’t be saved")?;
        }
        for (pack, value) in packs.iter().zip(&values[FIELDS.len()..]) {
            require(put(&pack.key(), *value), "Settings couldn’t be saved")?;
        }
    }
    message(
        if import {
            "Import complete."
        } else {
            "Export complete."
        },
        "Backup",
        MB_OK,
    );
    Ok(())
}
#[test]
fn strict_marker() {
    let dir = Path::new("root");
    assert!(engine(dir, "v0123456789ABCDEF\r\nprevious").is_ok());
    for bad in ["", "v..", "v0123456789abcdef", "v0123456789ABCDEF/other"] {
        assert!(engine(dir, bad).is_err())
    }
}
#[test]
#[ignore = "requires a staged Windows engine"]
fn staged_preferences() {
    let dll = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("dist/RustypeEngine-x64.dll");
    let path = std::env::temp_dir().join(format!("rustype-测试-{}.rtprefs", std::process::id()));
    let mut values = vec![0; FIELDS.len() + languages::installed().len()];
    values[..14].copy_from_slice(&[2, -1, 115, 1, 0, 1, 1, 0, 1, 3, 0, 700, 1, 2]);
    let expected = values.clone();
    transfer(&dll, path.to_str().unwrap(), 2, &mut values).unwrap();
    values.fill(0);
    transfer(&dll, path.to_str().unwrap(), 3, &mut values).unwrap();
    fs::remove_file(path).unwrap();
    assert_eq!(values, expected)
}
