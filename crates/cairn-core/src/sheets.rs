//! Notepad sheets: one plain text file per sheet in a folder, listed, created, renamed and deleted by name.

use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::store::write_atomic;

/// The name given to a new sheet.
pub const NEW_NAME: &str = "Untitled";
const MAX_NAME: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetInfo {
    pub name: String,
    /// Seconds since 1970 of the last change.
    pub modified: u64,
}

/// Why a sheet name was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    /// Holds a slash or a backslash, which part folders in a file's name.
    Holds(char),
    /// Too long, holds a control character or starts with a dot.
    Invalid,
    /// Another sheet has this name.
    Taken,
}

#[derive(Debug)]
pub enum SheetError {
    Name(NameProblem),
    Io(io::Error),
}

impl From<io::Error> for SheetError {
    fn from(e: io::Error) -> Self {
        SheetError::Io(e)
    }
}

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.txt"))
}

/// The name as it will be stored: trimmed, and refused when a file system or a person could not use it.
pub fn clean_name(name: &str) -> Result<String, NameProblem> {
    let n = name.trim();
    if n.is_empty() {
        return Err(NameProblem::Empty);
    }
    if let Some(c) = n.chars().find(|c| matches!(c, '/' | '\\')) {
        return Err(NameProblem::Holds(c));
    }
    if n.chars().count() > MAX_NAME || n.starts_with('.') || n.chars().any(char::is_control) {
        return Err(NameProblem::Invalid);
    }
    Ok(n.to_string())
}

/// Every `.txt` file in the folder, newest change first.
pub fn list(dir: &Path) -> Vec<SheetInfo> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<SheetInfo> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_stem()?.to_str()?.to_string();
            (path.extension()? == "txt" && e.file_type().ok()?.is_file()).then(|| SheetInfo {
                name,
                modified: e
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs()),
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
    out
}

/// The list as the sidebar shows it: pinned sheets first, in the order pinned, then the rest as listed.
pub fn arrange(list: Vec<SheetInfo>, pinned: &[String]) -> (Vec<SheetInfo>, Vec<SheetInfo>) {
    let mut top: Vec<SheetInfo> = pinned
        .iter()
        .filter_map(|p| list.iter().find(|s| &s.name == p).cloned())
        .collect();
    top.dedup_by(|a, b| a.name == b.name);
    let rest = list
        .into_iter()
        .filter(|s| !top.iter().any(|t| t.name == s.name))
        .collect();
    (top, rest)
}

/// Sheets whose name or text holds the query, ignoring case. An empty query keeps all.
pub fn search(dir: &Path, list: Vec<SheetInfo>, query: &str) -> Vec<SheetInfo> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return list;
    }
    list.into_iter()
        .filter(|s| {
            s.name.to_lowercase().contains(&q) || read(dir, &s.name).to_lowercase().contains(&q)
        })
        .collect()
}

/// The sheet's text; a sheet that is missing or cannot be read gives none.
pub fn read(dir: &Path, name: &str) -> String {
    load(dir, name).unwrap_or_default()
}

/// The sheet's text, or None when the file is there and cannot be read as text. Such a sheet must not be edited,
/// as saving would replace what is in it. A missing sheet is empty.
pub fn load(dir: &Path, name: &str) -> Option<String> {
    match std::fs::read(file(dir, name)) {
        Ok(bytes) => decode(&bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// The characters Windows-1252 has at 0x80 to 0x9F; a zero is a byte it leaves unused.
const WINDOWS_1252: [u16; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC,
    0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

/// A text file's characters: UTF-16 when it starts with that mark, else UTF-8, else Windows-1252. None for what is
/// none of these, or holds bytes no text has.
pub fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = match bytes {
        [0xFF, 0xFE, rest @ ..] => Some((rest, u16::from_le_bytes as fn([u8; 2]) -> u16)),
        [0xFE, 0xFF, rest @ ..] => Some((rest, u16::from_be_bytes as fn([u8; 2]) -> u16)),
        _ => None,
    };
    let text = if let Some((rest, unit)) = utf16 {
        let (pairs, odd) = rest.as_chunks::<2>();
        if !odd.is_empty() {
            return None;
        }
        String::from_utf16(&pairs.iter().map(|p| unit(*p)).collect::<Vec<_>>()).ok()?
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => text.strip_prefix('\u{feff}').unwrap_or(text).to_string(),
            Err(_) => bytes
                .iter()
                .map(|&b| match b {
                    0x80..=0x9F => match WINDOWS_1252[usize::from(b - 0x80)] {
                        0 => None,
                        c => char::from_u32(u32::from(c)),
                    },
                    b => Some(char::from(b)),
                })
                .collect::<Option<String>>()?,
        }
    };
    let binary = |c: char| c < ' ' && !matches!(c, '\t' | '\n' | '\r' | '\u{c}');
    (!text.contains(binary)).then_some(text)
}

pub fn write(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    write_atomic(&file(dir, name), text)
}

pub fn exists(dir: &Path, name: &str) -> bool {
    file(dir, name).exists()
}

/// `base`, or `base 2`, `base 3`, ... whichever is free.
pub fn unique_name(dir: &Path, base: &str) -> String {
    if !exists(dir, base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !exists(dir, n))
        .expect("an unused number exists")
}

/// Makes an empty sheet with a free name and returns the name.
pub fn create(dir: &Path, base: &str) -> io::Result<String> {
    let name = unique_name(dir, base);
    write(dir, &name, "")?;
    Ok(name)
}

/// Renames a sheet. The new name is returned as stored.
pub fn rename(dir: &Path, old: &str, new: &str) -> Result<String, SheetError> {
    let new = clean_name(new).map_err(SheetError::Name)?;
    if new == old {
        return Ok(new);
    }
    if exists(dir, &new) {
        return Err(SheetError::Name(NameProblem::Taken));
    }
    std::fs::rename(file(dir, old), file(dir, &new))?;
    Ok(new)
}

pub fn delete(dir: &Path, name: &str) -> io::Result<()> {
    std::fs::remove_file(file(dir, name))
}

/// Moves the single sheet of the first version into the folder, keeping its text byte for byte. The old file goes
/// only after the copy reads back identical. Returns the new sheet's name, or None when there was nothing to move.
pub fn migrate(old: &Path, dir: &Path, name: &str) -> io::Result<Option<String>> {
    let Ok(bytes) = std::fs::read(old) else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let target = if exists(dir, name) && read(dir, name) == text {
        name.to_string()
    } else {
        let n = unique_name(dir, name);
        write(dir, &n, &text)?;
        n
    };
    if read(dir, &target).as_bytes() == bytes.as_slice()
        || String::from_utf8_lossy(&bytes) == read(dir, &target)
    {
        std::fs::remove_file(old)?;
    }
    Ok(Some(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn touch(d: &Path, name: &str, secs_ago: u64) {
        write(d, name, name).unwrap();
        let t = SystemTime::now() - Duration::from_secs(secs_ago);
        std::fs::File::options()
            .write(true)
            .open(file(d, name))
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    fn names(l: &[SheetInfo]) -> Vec<&str> {
        l.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn the_list_has_text_files_only_newest_first() {
        let d = dir();
        touch(d.path(), "old", 5000);
        touch(d.path(), "new", 10);
        std::fs::write(d.path().join("notes.md"), "x").unwrap();
        std::fs::create_dir(d.path().join("folder.txt")).unwrap();
        assert_eq!(names(&list(d.path())), ["new", "old"]);
        assert!(list(&d.path().join("missing")).is_empty());
    }

    #[test]
    fn search_matches_names_and_text_ignoring_case() {
        let d = dir();
        write(d.path(), "Trip", "flights 400").unwrap();
        write(d.path(), "Budget", "rent = 1200").unwrap();
        let all = list(d.path());
        assert_eq!(names(&search(d.path(), all.clone(), "RENT")), ["Budget"]);
        assert_eq!(names(&search(d.path(), all.clone(), "trip")), ["Trip"]);
        assert!(search(d.path(), all.clone(), "zzz").is_empty());
        assert_eq!(search(d.path(), all, "  ").len(), 2);
    }

    #[test]
    fn names_are_trimmed_and_unusable_ones_refused() {
        assert_eq!(clean_name("  Lisbon trip "), Ok("Lisbon trip".into()));
        assert_eq!(clean_name("   "), Err(NameProblem::Empty));
        assert_eq!(clean_name("a/b"), Err(NameProblem::Holds('/')));
        assert_eq!(clean_name("a\\b"), Err(NameProblem::Holds('\\')));
        for bad in [".hidden", "tab\there", &"x".repeat(81)] {
            assert_eq!(clean_name(bad), Err(NameProblem::Invalid), "{bad}");
        }
        assert!(clean_name(&"x".repeat(80)).is_ok());
    }

    #[test]
    fn new_sheets_get_the_first_free_name() {
        let d = dir();
        assert_eq!(create(d.path(), NEW_NAME).unwrap(), "Untitled");
        assert_eq!(create(d.path(), NEW_NAME).unwrap(), "Untitled 2");
        delete(d.path(), "Untitled").unwrap();
        assert_eq!(create(d.path(), NEW_NAME).unwrap(), "Untitled");
        assert_eq!(read(d.path(), "Untitled"), "");
    }

    #[test]
    fn renaming_keeps_the_text_and_refuses_a_taken_name() {
        let d = dir();
        write(d.path(), "one", "a = 1").unwrap();
        write(d.path(), "two", "b").unwrap();
        assert!(matches!(
            rename(d.path(), "one", "two"),
            Err(SheetError::Name(NameProblem::Taken))
        ));
        assert!(matches!(
            rename(d.path(), "one", ""),
            Err(SheetError::Name(NameProblem::Empty))
        ));
        assert_eq!(rename(d.path(), "one", " three ").unwrap(), "three");
        assert_eq!(read(d.path(), "three"), "a = 1");
        assert!(!exists(d.path(), "one"));
        assert_eq!(rename(d.path(), "two", "two").unwrap(), "two");
        assert_eq!(read(d.path(), "two"), "b");
    }

    #[test]
    fn a_file_in_another_encoding_reads_as_its_text() {
        // "Küche 1,200 €" as Windows-1252, and "Küche" as UTF-16 either way round.
        let cp1252 = b"K\xfcche 1,200 \x80\r\n";
        assert_eq!(decode(cp1252).as_deref(), Some("Küche 1,200 €\r\n"));
        let le = b"\xff\xfeK\0\xfc\0c\0h\0e\0";
        assert_eq!(decode(le).as_deref(), Some("Küche"));
        let be = b"\xfe\xff\0K\0\xfc\0c\0h\0e";
        assert_eq!(decode(be).as_deref(), Some("Küche"));
        assert_eq!(decode(b"\xef\xbb\xbfrent 5").as_deref(), Some("rent 5"));
        assert_eq!(decode("Küche".as_bytes()).as_deref(), Some("Küche"));
    }

    #[test]
    fn a_file_that_is_not_text_cannot_be_read_and_a_missing_one_is_empty() {
        for bytes in [
            &b"PK\x03\x04\0\0"[..],
            b"\x89PNG\r\n\x1a\n\0",
            b"\x81 x",
            b"\xff\xfeK",
            b"a\0b",
        ] {
            assert_eq!(decode(bytes), None, "{bytes:?}");
        }
        let d = dir();
        std::fs::write(d.path().join("Raw.txt"), b"a\0b").unwrap();
        assert_eq!(load(d.path(), "Raw"), None);
        assert_eq!(load(d.path(), "Gone"), Some(String::new()));
    }

    #[test]
    fn migration_moves_the_old_sheet_byte_for_byte_once() {
        let d = dir();
        let old = d.path().join("old/Notepad.txt");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        let text = "# Budget\r\nrent = $1,500\n\n  tab\there \u{2212} \u{20ac}5\n";
        std::fs::write(&old, text).unwrap();
        let docs = d.path().join("Documents/Calculator");
        assert_eq!(
            migrate(&old, &docs, "Notepad").unwrap(),
            Some("Notepad".into())
        );
        assert_eq!(
            std::fs::read(file(&docs, "Notepad")).unwrap(),
            text.as_bytes()
        );
        assert!(!old.exists());
        assert_eq!(migrate(&old, &docs, "Notepad").unwrap(), None);
    }

    #[test]
    fn migration_never_overwrites_a_sheet_that_is_already_there() {
        let d = dir();
        let old = d.path().join("Notepad.txt");
        std::fs::write(&old, "from before").unwrap();
        let docs = d.path().join("docs");
        write(&docs, "Notepad", "newer work").unwrap();
        assert_eq!(
            migrate(&old, &docs, "Notepad").unwrap(),
            Some("Notepad 2".into())
        );
        assert_eq!(read(&docs, "Notepad"), "newer work");
        assert_eq!(read(&docs, "Notepad 2"), "from before");
        assert!(!old.exists());
    }
}
