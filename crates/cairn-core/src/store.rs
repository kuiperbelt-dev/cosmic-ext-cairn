//! Where Cairn keeps its files, and reading and writing them without losing the old copy on a failure.

use std::io;
use std::path::{Path, PathBuf};

use crate::history::History;
use crate::settings::Settings;

#[derive(Clone, Debug)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    /// The folder of notepad sheets.
    pub sheets: PathBuf,
}

impl Paths {
    /// The XDG folders of the current environment.
    pub fn from_env() -> Paths {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let pick = |var: &str, fallback: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(fallback))
        };
        Paths {
            config: pick("XDG_CONFIG_HOME", ".config").join("cairn"),
            data: pick("XDG_DATA_HOME", ".local/share").join("cairn"),
            sheets: pick("XDG_DOCUMENTS_DIR", "Documents").join("Calculator"),
        }
    }

    pub fn under(root: &Path) -> Paths {
        Paths {
            config: root.join("config"),
            data: root.join("data"),
            sheets: root.join("Documents").join("Calculator"),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn history_file(&self) -> PathBuf {
        self.data.join("history.json")
    }

    /// Where the first version kept its one sheet.
    pub fn legacy_notepad_file(&self) -> PathBuf {
        self.data.join("sheets").join("Notepad.txt")
    }

    pub fn graph_file(&self) -> PathBuf {
        self.config.join("graph.json")
    }

    pub fn rates_file(&self) -> PathBuf {
        self.data.join("rates.xml")
    }

    pub fn rates_meta_file(&self) -> PathBuf {
        self.data.join("rates.json")
    }
}

/// Writes through a temporary file in the same folder, flushed to disk, then renames it over the target. The
/// temporary name extends the whole file name, so `rates.xml` and `rates.json` never share one.
pub fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The file's text; a missing file reads as nothing.
pub fn read_or_empty(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// What a state file gave back.
#[derive(Debug, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    /// Where the unreadable file went, when it was not a file this version can read.
    pub set_aside: Option<PathBuf>,
}

/// Renames a file that could not be read to `<name>.corrupt` (`.corrupt.1`, `.corrupt.2`, ... when that exists),
/// so the next save does not replace it.
fn keep_aside(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    (0..100).find_map(|n| {
        let suffix = if n == 0 {
            ".corrupt".to_string()
        } else {
            format!(".corrupt.{n}")
        };
        let target = path.with_file_name(format!("{name}{suffix}"));
        if target.exists() {
            return None;
        }
        std::fs::rename(path, &target).ok().map(|_| target)
    })
}

/// Reads and parses a state file. A missing or empty file gives the default; a file that is there but cannot be
/// read or parsed is kept aside and the default is returned.
fn load_state<T: Default>(path: &Path, parse: impl Fn(&str) -> Option<T>) -> Loaded<T> {
    let fresh = |set_aside| Loaded {
        value: T::default(),
        set_aside,
    };
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => fresh(None),
        Err(_) => fresh(keep_aside(path)),
        Ok(text) if text.trim().is_empty() => fresh(None),
        Ok(text) => match parse(&text) {
            Some(value) => Loaded {
                value,
                set_aside: None,
            },
            None => fresh(keep_aside(path)),
        },
    }
}

pub fn load_settings(p: &Paths) -> Loaded<Settings> {
    load_state(&p.settings_file(), Settings::try_parse)
}

pub fn save_settings(p: &Paths, s: &Settings) -> io::Result<()> {
    write_atomic(&p.settings_file(), &s.to_text())
}

pub fn load_history(p: &Paths) -> Loaded<History> {
    load_state(&p.history_file(), History::try_parse)
}

pub fn save_history(p: &Paths, h: &History) -> io::Result<()> {
    write_atomic(&p.history_file(), &h.to_text())
}

pub fn load_graph(p: &Paths) -> Loaded<crate::graph::Graph> {
    load_state(&p.graph_file(), crate::graph::Graph::try_parse)
}

pub fn save_graph(p: &Paths, g: &crate::graph::Graph) -> io::Result<()> {
    write_atomic(&p.graph_file(), &g.to_text())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::HistoryEntry;
    use crate::settings::Mode;

    #[test]
    fn everything_saved_loads_back_from_the_same_folders() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::under(dir.path());
        let s = Settings {
            mode: Mode::Notepad,
            digits: 6,
            ..Settings::default()
        };
        save_settings(&p, &s).unwrap();
        assert_eq!(load_settings(&p).value, s);

        let mut h = History::default();
        h.push(HistoryEntry {
            expr: "1+1".into(),
            result: "2".into(),
            copy: "2".into(),
            at: 3,
        });
        save_history(&p, &h).unwrap();
        assert_eq!(load_history(&p).value, h);

        let mut g = crate::graph::Graph::default();
        g.curves[0].expr = "x^2".into();
        save_graph(&p, &g).unwrap();
        assert_eq!(load_graph(&p).value, g);
    }

    #[test]
    fn missing_files_load_as_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::under(dir.path());
        assert_eq!(load_settings(&p).value, Settings::default());
        assert!(load_history(&p).value.entries().is_empty());
        assert_eq!(load_graph(&p).value, crate::graph::Graph::default());
        assert!(load_history(&p).set_aside.is_none());
    }

    #[test]
    fn a_write_leaves_no_temporary_file_and_replaces_the_old_text() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a").join("one.txt");
        write_atomic(&f, "one").unwrap();
        write_atomic(&f, "two").unwrap();
        assert_eq!(read_or_empty(&f), "two");
        let names: Vec<_> = std::fs::read_dir(f.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("one.txt")]);
    }

    fn history_text(n: u64) -> String {
        let mut h = History::default();
        for i in 0..n {
            h.push(HistoryEntry {
                expr: format!("{i}+1"),
                result: format!("{}", i + 1),
                copy: format!("{}", i + 1),
                at: i,
            });
        }
        h.to_text()
    }

    #[test]
    fn a_truncated_history_is_kept_aside_and_the_next_save_leaves_it_alone() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::under(dir.path());
        let mut text = history_text(3);
        text.pop();
        std::fs::create_dir_all(&p.data).unwrap();
        std::fs::write(p.history_file(), &text).unwrap();

        let loaded = load_history(&p);
        assert!(loaded.value.entries().is_empty());
        let kept = loaded.set_aside.expect("the bad file is kept");
        assert_eq!(kept, p.data.join("history.json.corrupt"));
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), text);
        assert!(!p.history_file().exists());

        let mut h = loaded.value;
        h.push(HistoryEntry {
            expr: "1+1".into(),
            result: "2".into(),
            copy: "2".into(),
            at: 1,
        });
        save_history(&p, &h).unwrap();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), text);
        assert_eq!(load_history(&p).value.entries().len(), 1);
    }

    #[test]
    fn a_second_bad_file_does_not_replace_the_first_one_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::under(dir.path());
        std::fs::create_dir_all(&p.config).unwrap();
        std::fs::write(p.settings_file(), "{first").unwrap();
        let first = load_settings(&p).set_aside.unwrap();
        std::fs::write(p.settings_file(), "{second").unwrap();
        let second = load_settings(&p).set_aside.unwrap();
        assert_eq!(first, p.config.join("settings.json.corrupt"));
        assert_eq!(second, p.config.join("settings.json.corrupt.1"));
        assert_eq!(std::fs::read_to_string(first).unwrap(), "{first");
        assert_eq!(std::fs::read_to_string(second).unwrap(), "{second");
    }

    #[test]
    fn every_state_file_is_kept_aside_when_unreadable_and_not_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::under(dir.path());
        std::fs::create_dir_all(&p.config).unwrap();
        std::fs::write(p.graph_file(), "{\"curves\": [").unwrap();
        assert!(load_graph(&p).set_aside.is_some());
        assert!(!p.graph_file().exists());
        // Bytes that are not text.
        std::fs::write(p.settings_file(), [0xff, 0xfe, 0x00]).unwrap();
        assert!(load_settings(&p).set_aside.is_some());
        // A file with nothing in it holds nothing to keep.
        std::fs::write(p.settings_file(), "").unwrap();
        let empty = load_settings(&p);
        assert!(empty.set_aside.is_none());
        assert_eq!(empty.value, Settings::default());
        assert!(p.settings_file().exists());
    }

    #[test]
    fn a_good_file_is_not_touched() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::under(dir.path());
        std::fs::create_dir_all(&p.data).unwrap();
        std::fs::write(p.history_file(), history_text(2)).unwrap();
        let loaded = load_history(&p);
        assert_eq!(loaded.value.entries().len(), 2);
        assert!(loaded.set_aside.is_none());
        assert!(p.history_file().exists());
    }

    // Both failures come from a directory in the way, which stops root as well as anyone else.
    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("keep.txt");
        write_atomic(&f, "old").unwrap();
        std::fs::create_dir(dir.path().join("keep.txt.tmp")).unwrap();
        assert!(write_atomic(&f, "new").is_err());
        assert_eq!(read_or_empty(&f), "old");
    }

    #[test]
    fn a_failed_rename_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("taken");
        std::fs::create_dir_all(target.join("inside")).unwrap();
        assert!(write_atomic(&target, "new").is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn two_files_that_differ_only_in_extension_do_not_share_a_temporary_name() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("rates.tmp");
        std::fs::write(&shared, "other writer").unwrap();
        write_atomic(&dir.path().join("rates.xml"), "xml").unwrap();
        write_atomic(&dir.path().join("rates.json"), "json").unwrap();
        assert_eq!(read_or_empty(&shared), "other writer");
    }

    #[test]
    fn the_environment_decides_the_folders() {
        // Only reads the process environment; the variables are not changed here.
        let p = Paths::from_env();
        assert!(p.config.ends_with("cairn") && p.data.ends_with("cairn"));
        assert_ne!(p.config, p.data);
    }
}
