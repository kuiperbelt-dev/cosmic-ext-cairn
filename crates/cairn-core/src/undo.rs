//! What was just deleted, kept in one file each until the offer to take it back is over. A file still there at the
//! next start belongs to a run that ended without finishing the delete, so what it holds is put back.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::graph::{Curve, Graph, MAX_CURVES};
use crate::history::{History, HistoryEntry};
use crate::sheets;
use crate::store::{self, Paths};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Removed {
    Sheet {
        name: String,
        text: String,
        /// Seconds since 1970 of its last change, which orders the list of sheets.
        modified: u64,
        /// Its place among the pinned sheets.
        pinned_at: Option<usize>,
        /// The file as it was, when it is not plain UTF-8 text.
        #[serde(default)]
        raw: Option<Vec<u8>>,
    },
    History(Vec<HistoryEntry>),
    Function {
        at: usize,
        curve: Curve,
    },
}

/// The file that holds one deletion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket(PathBuf);

fn dir(p: &Paths) -> PathBuf {
    p.data.join("undo")
}

fn number(path: &Path) -> Option<u64> {
    (path.extension()? == "json")
        .then(|| path.file_stem()?.to_str()?.parse().ok())
        .flatten()
}

/// The numbered files, oldest first.
fn files(p: &Paths) -> Vec<(u64, PathBuf)> {
    let mut out: Vec<(u64, PathBuf)> = std::fs::read_dir(dir(p))
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let path = e.ok()?.path();
            Some((number(&path)?, path))
        })
        .collect();
    out.sort();
    out
}

/// Writes `what` down, flushed to disk. Delete nothing when this fails.
pub fn keep(p: &Paths, what: &Removed) -> io::Result<Ticket> {
    let next = files(p).last().map_or(1, |(n, _)| n + 1);
    let path = dir(p).join(format!("{next}.json"));
    let text = serde_json::to_string(what).map_err(io::Error::other)?;
    store::write_atomic(&path, &text)?;
    Ok(Ticket(path))
}

pub fn read(ticket: &Ticket) -> io::Result<Removed> {
    let text = std::fs::read_to_string(&ticket.0)?;
    serde_json::from_str(&text).map_err(io::Error::other)
}

/// The delete is final, or what it held is back.
pub fn forget(ticket: &Ticket) {
    let _ = std::fs::remove_file(&ticket.0);
}

/// Deletes a sheet, keeping what is in it.
pub fn delete_sheet(p: &Paths, name: &str, pinned: &[String]) -> io::Result<Ticket> {
    let path = p.sheets.join(format!("{name}.txt"));
    let bytes = std::fs::read(&path)?;
    let text = sheets::decode(&bytes).unwrap_or_default();
    let raw = (text.as_bytes() != bytes.as_slice()).then_some(bytes);
    let modified = std::fs::metadata(&path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let ticket = keep(
        p,
        &Removed::Sheet {
            name: name.to_string(),
            text,
            modified,
            pinned_at: pinned.iter().position(|x| x == name),
            raw,
        },
    )?;
    sheets::delete(&p.sheets, name).inspect_err(|_| forget(&ticket))?;
    Ok(ticket)
}

/// Writes a deleted sheet back and returns its name, which is another one when the old name is in use. A sheet that
/// is already there with the same text is left as it is.
pub fn restore_sheet(
    p: &Paths,
    name: &str,
    text: &str,
    raw: Option<&[u8]>,
    modified: u64,
) -> io::Result<String> {
    let bytes = raw.unwrap_or(text.as_bytes());
    let file = |name: &str| p.sheets.join(format!("{name}.txt"));
    if std::fs::read(file(name)).is_ok_and(|there| there == bytes) {
        return Ok(name.to_string());
    }
    let name = sheets::unique_name(&p.sheets, name);
    store::write_atomic_bytes(&file(&name), bytes)?;
    // The list is ordered by change time; a failure here only moves the sheet up.
    let _ = std::fs::File::options()
        .write(true)
        .open(p.sheets.join(format!("{name}.txt")))
        .and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_secs(modified)));
    Ok(name)
}

/// Puts a sheet back at its place among the pinned ones.
pub fn repin(pinned: &mut Vec<String>, name: &str, at: Option<usize>) {
    if let Some(at) = at
        && !pinned.iter().any(|x| x == name)
    {
        pinned.insert(at.min(pinned.len()), name.to_string());
    }
}

/// Puts a removed function back where it was. False when the graph has no room for it.
pub fn restore_function(graph: &mut Graph, at: usize, curve: Curve) -> bool {
    if graph.curves.contains(&curve) {
        return true;
    }
    if graph.curves.len() >= MAX_CURVES {
        match graph.curves.iter().rposition(|c| c.expr.trim().is_empty()) {
            Some(empty) => {
                graph.curves.remove(empty);
            }
            None => return false,
        }
    }
    graph.curves.insert(at.min(graph.curves.len()), curve);
    true
}

/// What `recover` could not do cleanly.
#[derive(Debug, Default)]
pub struct Recovered {
    /// State files that could not be read and were set aside on the way.
    pub set_aside: Vec<PathBuf>,
    /// Why items could not be put back; their files stay for the next start.
    pub failed: Vec<io::ErrorKind>,
}

/// Puts back everything a run that ended early left behind.
pub fn recover(p: &Paths) -> Recovered {
    let mut out = Recovered::default();
    // Newest first, so that each goes back into the list as it was just before its own removal.
    for (_, path) in files(p).into_iter().rev() {
        let ticket = Ticket(path);
        let done = match read(&ticket) {
            Ok(Removed::Sheet {
                name,
                text,
                modified,
                pinned_at,
                raw,
            }) => restore_sheet(p, &name, &text, raw.as_deref(), modified).and_then(|name| {
                let loaded = store::load_settings(p);
                out.set_aside.extend(loaded.set_aside);
                let mut settings = loaded.value;
                repin(&mut settings.pinned, &name, pinned_at);
                store::save_settings(p, &settings)
            }),
            Ok(Removed::History(entries)) => {
                let loaded = store::load_history(p);
                out.set_aside.extend(loaded.set_aside);
                let mut history: History = loaded.value;
                history.restore(entries);
                store::save_history(p, &history)
            }
            Ok(Removed::Function { at, curve }) => {
                let loaded = store::load_graph(p);
                out.set_aside.extend(loaded.set_aside);
                let mut graph = loaded.value;
                if restore_function(&mut graph, at, curve) {
                    store::save_graph(p, &graph)
                } else {
                    Err(io::Error::other("the graph is full"))
                }
            }
            Err(e) => Err(e),
        };
        match done {
            Ok(()) => forget(&ticket),
            Err(e) => out.failed.push(e.kind()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> (tempfile::TempDir, Paths) {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::under(d.path());
        (d, p)
    }

    fn entry(expr: &str, at: u64) -> HistoryEntry {
        HistoryEntry {
            expr: expr.into(),
            result: "1".into(),
            copy: "1".into(),
            at,
        }
    }

    fn exprs(h: &History) -> Vec<&str> {
        h.entries().iter().map(|e| e.expr.as_str()).collect()
    }

    fn curve(expr: &str) -> Curve {
        Curve {
            expr: expr.into(),
            ..Curve::default()
        }
    }

    #[test]
    fn a_deleted_sheet_is_gone_from_the_folder_and_kept_whole() {
        let (_d, p) = paths();
        sheets::write(&p.sheets, "Trip", "flights 400\n").unwrap();
        let t = delete_sheet(&p, "Trip", &["a".into(), "Trip".into()]).unwrap();
        assert!(!sheets::exists(&p.sheets, "Trip"));
        match read(&t).unwrap() {
            Removed::Sheet {
                name,
                text,
                pinned_at,
                ..
            } => {
                assert_eq!((name.as_str(), text.as_str()), ("Trip", "flights 400\n"));
                assert_eq!(pinned_at, Some(1));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nothing_is_deleted_when_the_copy_cannot_be_written() {
        let (_d, p) = paths();
        sheets::write(&p.sheets, "Trip", "x").unwrap();
        // A file where the folder of kept copies belongs.
        std::fs::create_dir_all(&p.data).unwrap();
        std::fs::write(p.data.join("undo"), "").unwrap();
        assert!(delete_sheet(&p, "Trip", &[]).is_err());
        assert_eq!(sheets::read(&p.sheets, "Trip"), "x");
    }

    #[test]
    fn a_deleted_sheet_in_another_encoding_comes_back_byte_for_byte() {
        let (_d, p) = paths();
        std::fs::create_dir_all(&p.sheets).unwrap();
        for (name, bytes) in [("Old", &b"K\xfcche 5\r\n"[..]), ("Raw", b"a\0b\xff")] {
            std::fs::write(p.sheets.join(format!("{name}.txt")), bytes).unwrap();
            delete_sheet(&p, name, &[]).unwrap();
            assert!(!sheets::exists(&p.sheets, name));
            recover(&p);
            assert_eq!(
                std::fs::read(p.sheets.join(format!("{name}.txt"))).unwrap(),
                bytes
            );
        }
    }

    #[test]
    fn a_restored_sheet_has_its_text_and_time_and_replaces_no_other() {
        let (_d, p) = paths();
        sheets::write(&p.sheets, "Trip", "newer").unwrap();
        let name = restore_sheet(&p, "Trip", "old", None, 1000).unwrap();
        assert_eq!(name, "Trip 2");
        assert_eq!(sheets::read(&p.sheets, "Trip"), "newer");
        assert_eq!(sheets::read(&p.sheets, "Trip 2"), "old");
        let list = sheets::list(&p.sheets);
        assert_eq!(
            list.iter().find(|s| s.name == "Trip 2").unwrap().modified,
            1000
        );
        // Already there with the same text: no second copy.
        assert_eq!(restore_sheet(&p, "Trip", "newer", None, 5).unwrap(), "Trip");
        assert_eq!(sheets::list(&p.sheets).len(), 2);
    }

    #[test]
    fn a_sheet_goes_back_to_its_place_among_the_pinned() {
        let mut pinned = vec!["a".to_string(), "c".to_string()];
        repin(&mut pinned, "b", Some(1));
        assert_eq!(pinned, ["a", "b", "c"]);
        repin(&mut pinned, "b", Some(0));
        repin(&mut pinned, "d", None);
        repin(&mut pinned, "e", Some(9));
        assert_eq!(pinned, ["a", "b", "c", "e"]);
    }

    #[test]
    fn a_sheet_left_by_a_run_that_ended_early_comes_back_pinned() {
        let (_d, p) = paths();
        sheets::write(&p.sheets, "Trip", "flights").unwrap();
        delete_sheet(&p, "Trip", &["Trip".into()]).unwrap();
        recover(&p);
        assert_eq!(sheets::read(&p.sheets, "Trip"), "flights");
        assert_eq!(store::load_settings(&p).value.pinned, ["Trip"]);
        assert!(files(&p).is_empty());
    }

    #[test]
    fn a_cleared_history_left_behind_comes_back_before_what_came_after() {
        let (_d, p) = paths();
        keep(&p, &Removed::History(vec![entry("a", 1), entry("b", 2)])).unwrap();
        let mut h = History::default();
        h.push(entry("c", 3));
        store::save_history(&p, &h).unwrap();
        recover(&p);
        assert_eq!(exprs(&store::load_history(&p).value), ["a", "b", "c"]);
        assert!(files(&p).is_empty());
    }

    #[test]
    fn a_history_that_was_never_emptied_is_not_doubled() {
        let (_d, p) = paths();
        let mut h = History::default();
        h.push(entry("a", 1));
        store::save_history(&p, &h).unwrap();
        keep(&p, &Removed::History(h.entries().to_vec())).unwrap();
        recover(&p);
        assert_eq!(exprs(&store::load_history(&p).value), ["a"]);
    }

    #[test]
    fn functions_left_behind_go_back_where_they_were() {
        let (_d, p) = paths();
        // From a, b, c: a was removed first, then c.
        keep(
            &p,
            &Removed::Function {
                at: 0,
                curve: curve("a"),
            },
        )
        .unwrap();
        keep(
            &p,
            &Removed::Function {
                at: 1,
                curve: curve("c"),
            },
        )
        .unwrap();
        let g = Graph {
            curves: vec![curve("b")],
            ..Graph::default()
        };
        store::save_graph(&p, &g).unwrap();
        recover(&p);
        let got: Vec<String> = store::load_graph(&p)
            .value
            .curves
            .into_iter()
            .map(|c| c.expr)
            .collect();
        assert_eq!(got, ["a", "b", "c"]);
    }

    #[test]
    fn a_full_graph_gives_up_an_empty_row_and_never_a_typed_one() {
        let mut g = Graph {
            curves: (0..MAX_CURVES).map(|i| curve(&format!("x+{i}"))).collect(),
            ..Graph::default()
        };
        assert!(!restore_function(&mut g, 0, curve("x^2")));
        assert_eq!(g.curves.len(), MAX_CURVES);
        g.curves[3].expr.clear();
        assert!(restore_function(&mut g, 0, curve("x^2")));
        assert_eq!(g.curves.len(), MAX_CURVES);
        assert_eq!(g.curves[0].expr, "x^2");
        assert!(g.curves.iter().all(|c| !c.expr.is_empty()));
    }

    #[test]
    fn what_cannot_be_put_back_stays_for_the_next_start() {
        let (_d, p) = paths();
        keep(&p, &Removed::History(vec![entry("a", 1)])).unwrap();
        // A folder where the history's temporary file belongs.
        std::fs::create_dir_all(p.data.join("history.json.tmp")).unwrap();
        recover(&p);
        assert_eq!(files(&p).len(), 1);
    }

    #[test]
    fn each_deletion_gets_a_file_of_its_own_until_forgotten() {
        let (_d, p) = paths();
        let a = keep(&p, &Removed::History(vec![entry("a", 1)])).unwrap();
        let b = keep(&p, &Removed::History(vec![entry("b", 2)])).unwrap();
        assert_ne!(a, b);
        forget(&a);
        assert!(read(&a).is_err());
        assert_eq!(read(&b).unwrap(), Removed::History(vec![entry("b", 2)]));
    }
}
