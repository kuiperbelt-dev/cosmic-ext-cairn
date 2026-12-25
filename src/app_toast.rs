//! What the toast is about, how long it stays and what its button does. One is up at a time.

use std::path::PathBuf;
use std::time::Duration;

use cairn_core::graph::Curve;
use cairn_core::sheets;
use cairn_core::undo::{self, Removed, Ticket};
use cosmic::app::Task;

use crate::app::{App, Message};
use crate::fl;
use crate::toastview::{self, Spot};
use crate::unsaved::Then;

/// How long an ordinary toast stays up.
const BRIEF: Duration = Duration::from_secs(10);
/// How long the news of an unreadable file stays up.
const READ_THIS: Duration = Duration::from_secs(30);
/// A save that keeps failing stays up until it works or the toast is closed.
const UNTIL_FIXED: Duration = Duration::from_secs(24 * 3600);

/// What the toast that is up is about.
#[derive(Debug)]
pub(crate) enum Notice {
    /// Something was deleted. `made` is the empty sheet created because none was left.
    Undo {
        ticket: Ticket,
        made: Option<String>,
    },
    SaveFailed,
    /// State files that could not be read, as they are now called.
    Unreadable(Vec<PathBuf>),
    Info,
}

/// What an unreadable-file toast says, from the names the files were given.
fn unreadable_text(paths: &[PathBuf]) -> String {
    let [one] = paths else {
        return fl!("toast-data-unreadable");
    };
    let name = one.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    match name.split('.').next() {
        Some("settings") => fl!("toast-settings-unreadable"),
        Some("history") => fl!("toast-history-unreadable"),
        Some("graph") => fl!("toast-graph-unreadable"),
        _ => fl!("toast-data-unreadable"),
    }
}

impl App {
    /// Takes the toast down. A deletion it offered to take back is final.
    pub(crate) fn close_toast(&mut self) {
        if let Some(Notice::Undo { ticket, .. }) = self.notice.take() {
            undo::forget(&ticket);
        }
        self.toast_words = None;
    }

    /// Takes down the toast there is and puts up this one. A warning that takes the place of an Undo leaves the
    /// kept copy, so what was deleted comes back at the next start and nothing is lost to a failing disk.
    fn say(&mut self, notice: Notice) -> Task<Message> {
        if matches!(notice, Notice::SaveFailed) {
            self.notice = None;
        }
        self.close_toast();
        let (text, action, time) = match &notice {
            Notice::Undo { ticket, .. } => {
                let text = match undo::read(ticket) {
                    Ok(Removed::Sheet { name, .. }) => fl!("toast-sheet-deleted", name = name),
                    Ok(Removed::History(_)) => fl!("toast-history-cleared"),
                    Ok(Removed::Function { .. }) => fl!("toast-function-removed"),
                    Err(_) => fl!("toast-delete-failed"),
                };
                (text, Some(fl!("undo")), BRIEF)
            }
            Notice::SaveFailed => (
                fl!("save-failed-title"),
                Some(fl!("save-retry")),
                UNTIL_FIXED,
            ),
            Notice::Unreadable(paths) => (
                unreadable_text(paths),
                Some(fl!("toast-show-file")),
                READ_THIS,
            ),
            Notice::Info => (fl!("toast-delete-failed"), None, BRIEF),
        };
        self.notice = Some(notice);
        self.toast_words = Some((text, action));
        self.said += 1;
        let said = self.said;
        Task::future(async move {
            tokio::time::sleep(time).await;
            cosmic::Action::App(Message::ToastExpired(said))
        })
    }

    pub(crate) fn toast_spot(&self) -> Spot {
        toastview::spot(
            self.drawer.is_some(),
            self.is_calculator() && !self.history_in_drawer() && self.calc.settings().history_open,
        )
    }

    /// The time of toast number `said` is up.
    pub(crate) fn toast_expired(&mut self, said: u64) {
        if said == self.said {
            self.close_toast();
        }
    }

    pub(crate) fn toast_action(&mut self) -> Task<Message> {
        match &self.notice {
            Some(Notice::Undo { .. }) => self.undo_delete(),
            Some(Notice::SaveFailed) => self.retry_saves(),
            Some(Notice::Unreadable(paths)) => {
                if let Some(folder) = paths.first().and_then(|p| p.parent()) {
                    crate::app::open_url(&folder.display().to_string());
                }
                self.close_toast();
                Task::none()
            }
            Some(Notice::Info) | None => Task::none(),
        }
    }

    pub(crate) fn save_failing(&self) -> bool {
        self.pad_save_failed || self.graph_save_failed
    }

    /// Puts up or takes down the warning as saving starts or stops failing.
    pub(crate) fn follow_saves(&mut self, was_failing: bool) -> Task<Message> {
        match (was_failing, self.save_failing()) {
            (false, true) => self.say(Notice::SaveFailed),
            (true, false) if matches!(self.notice, Some(Notice::SaveFailed)) => {
                self.close_toast();
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn retry_saves(&mut self) -> Task<Message> {
        self.close_toast();
        if self.pad_dirty {
            self.save_pad();
        }
        if self.graph_dirty {
            self.save_graph();
        }
        if self.save_failing() {
            return self.say(Notice::SaveFailed);
        }
        Task::none()
    }

    pub(crate) fn tell_unreadable(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        if paths.is_empty() {
            return Task::none();
        }
        self.say(Notice::Unreadable(paths))
    }

    /// Deletes the open sheet, which has been saved, and opens another.
    pub(crate) fn delete_sheet(&mut self) -> Task<Message> {
        // An earlier offer ends first: it may be about to take the only free name.
        self.close_toast();
        let name = self.calc.settings().sheet.clone();
        let pinned = &self.calc.settings().pinned;
        let ticket = match undo::delete_sheet(&self.paths, &name, pinned) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{} could not delete: {:?}", crate::clock(), e.kind());
                return self.say(Notice::Info);
            }
        };
        self.pad_dirty = false;
        self.change_settings(|s| s.pinned.retain(|p| *p != name));
        let mut made = None;
        let next = match sheets::list(&self.paths.sheets).first() {
            Some(s) => s.name.clone(),
            None => {
                made = sheets::create(&self.paths.sheets, sheets::NEW_NAME).ok();
                made.clone().unwrap_or_default()
            }
        };
        self.sheet_list = sheets::list(&self.paths.sheets);
        self.open_sheet(&next);
        self.say(Notice::Undo { ticket, made })
    }

    pub(crate) fn clear_history(&mut self) -> Task<Message> {
        if self.calc.history.entries().is_empty() {
            return Task::none();
        }
        self.close_toast();
        let entries = self.calc.history.entries().to_vec();
        match undo::keep(&self.paths, &Removed::History(entries)) {
            Ok(ticket) => {
                self.calc.clear_history();
                self.save_history();
                self.say(Notice::Undo { ticket, made: None })
            }
            Err(e) => {
                eprintln!(
                    "{} could not clear the history: {:?}",
                    crate::clock(),
                    e.kind()
                );
                self.say(Notice::Info)
            }
        }
    }

    /// Removes function `i` of the graph. An empty row holds nothing to take back.
    pub(crate) fn remove_function(&mut self, i: usize) -> Task<Message> {
        let Some(curve) = self.graph.curves.get(i).cloned() else {
            return Task::none();
        };
        if curve.expr.trim().is_empty() {
            self.drop_function(i);
            return Task::none();
        }
        self.close_toast();
        match undo::keep(&self.paths, &Removed::Function { at: i, curve }) {
            Ok(ticket) => {
                self.drop_function(i);
                self.save_graph();
                self.say(Notice::Undo { ticket, made: None })
            }
            Err(e) => {
                eprintln!("{} could not remove: {:?}", crate::clock(), e.kind());
                self.say(Notice::Info)
            }
        }
    }

    fn drop_function(&mut self, i: usize) {
        self.graph.remove(i);
        self.graph_edit.forget_params();
        self.graph_selected = self
            .graph_selected
            .min(self.graph.curves.len().saturating_sub(1));
        self.graph_changed();
    }

    /// Puts back what the toast is about. On failure the toast stays, to be tried again.
    fn undo_delete(&mut self) -> Task<Message> {
        let Some(Notice::Undo { ticket, made }) = &self.notice else {
            return Task::none();
        };
        let (ticket, made) = (ticket.clone(), made.clone());
        match undo::read(&ticket) {
            Ok(Removed::Sheet {
                name,
                text,
                modified,
                pinned_at,
            }) => return self.undo_sheet(made, &name, &text, modified, pinned_at),
            Ok(Removed::History(entries)) => {
                self.calc.history.restore(entries);
                if !self.save_history() {
                    return Task::none();
                }
            }
            Ok(Removed::Function { at, curve }) => {
                if !self.undo_function(at, curve) {
                    return Task::none();
                }
            }
            Err(e) => {
                eprintln!("{} could not undo: {:?}", crate::clock(), e.kind());
                return Task::none();
            }
        }
        self.close_toast();
        Task::none()
    }

    fn undo_sheet(
        &mut self,
        made: Option<String>,
        name: &str,
        text: &str,
        modified: u64,
        pinned_at: Option<usize>,
    ) -> Task<Message> {
        // The empty sheet that stood in goes again, unless it has been written in.
        if let Some(made) = made {
            let open = made == self.calc.settings().sheet;
            let empty = if open {
                self.sheet.text().is_empty()
            } else {
                sheets::read(&self.paths.sheets, &made).is_empty()
            };
            if empty && sheets::delete(&self.paths.sheets, &made).is_ok() && open {
                self.pad_dirty = false;
            }
        }
        match undo::restore_sheet(&self.paths, name, text, modified) {
            Ok(name) => {
                self.change_settings(|s| undo::repin(&mut s.pinned, &name, pinned_at));
                self.close_toast();
                self.sheet_list = sheets::list(&self.paths.sheets);
                self.go(Then::OpenSheet(name))
            }
            Err(e) => {
                eprintln!("{} could not undo: {:?}", crate::clock(), e.kind());
                Task::none()
            }
        }
    }

    fn undo_function(&mut self, at: usize, curve: Curve) -> bool {
        if !undo::restore_function(&mut self.graph, at, curve) {
            return false;
        }
        self.graph_edit.forget_params();
        self.graph_selected = at.min(self.graph.curves.len().saturating_sub(1));
        self.graph_changed();
        self.save_graph();
        !self.graph_dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unreadable_toast_names_the_file_when_there_is_one() {
        crate::fl::init();
        let one = |name: &str| unreadable_text(&[PathBuf::from("/d").join(name)]);
        assert_eq!(one("settings.json.corrupt"), "Settings could not be read");
        assert_eq!(one("history.json.corrupt.2"), "History could not be read");
        assert_eq!(one("graph.json.corrupt"), "Graph could not be read");
        let two = [
            PathBuf::from("history.json.corrupt"),
            PathBuf::from("graph.json.corrupt"),
        ];
        assert_eq!(unreadable_text(&two), "Saved data could not be read");
    }
}
