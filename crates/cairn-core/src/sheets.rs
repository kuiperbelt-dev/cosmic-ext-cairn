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
    /// Too long, or holds a slash, a control character or starts with a dot.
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
    if n.chars().count() > MAX_NAME
        || n.starts_with('.')
        || n.chars().any(|c| c.is_control() || c == '/' || c == '\\')
    {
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

/// The sheet's text; a missing sheet reads as empty.
pub fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(file(dir, name)).unwrap_or_default()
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
    fn pinned_sheets_come_first_in_pinned_order() {
        let d = dir();
        touch(d.path(), "a", 30);
        touch(d.path(), "b", 20);
        touch(d.path(), "c", 10);
        let (top, rest) = arrange(list(d.path()), &["a".into(), "gone".into(), "c".into()]);
        assert_eq!(names(&top), ["a", "c"]);
        assert_eq!(names(&rest), ["b"]);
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
        for bad in ["a/b", "a\\b", ".hidden", "tab\there", &"x".repeat(81)] {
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
    fn deleting_removes_only_that_sheet() {
        let d = dir();
        write(d.path(), "a", "1").unwrap();
        write(d.path(), "b", "2").unwrap();
        delete(d.path(), "a").unwrap();
        assert_eq!(names(&list(d.path())), ["b"]);
        assert!(delete(d.path(), "a").is_err());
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
