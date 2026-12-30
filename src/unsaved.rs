//! Leaving the open sheet or the window while something is unsaved: write it out first, and when that fails stay
//! where the user is and ask what to do.

use std::sync::LazyLock;
use std::time::Duration;

use cairn_core::sheets;
use cosmic::app::Task;
use cosmic::widget;

use crate::app::{App, Dialog, Message};

/// What the user asked for that has to wait until nothing is unsaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then {
    OpenSheet(String),
    NewSheet,
    RenameSheet(String),
    DeleteSheet,
    Quit,
}

/// The main button of the dialog that is up.
pub(crate) static DIALOG_PRIMARY: LazyLock<widget::Id> =
    LazyLock::new(|| widget::Id::new("cairn-dialog-primary"));

/// Puts the keyboard on the main button once the dialog is drawn.
fn focus_primary() -> Task<Message> {
    Task::future(async {
        tokio::time::sleep(Duration::from_millis(60)).await;
        cosmic::Action::App(Message::FocusDialog)
    })
}

impl App {
    /// Writes what is unsaved. False when a write failed. The graph only counts when `graph` is set: switching
    /// sheets does not depend on it.
    fn flush(&mut self, graph: bool) -> bool {
        if self.pad_dirty {
            self.save_pad();
        }
        if graph && self.graph_dirty {
            self.save_graph();
        }
        !(self.pad_dirty || graph && self.graph_dirty)
    }

    /// Does `then` once everything is saved; when a save fails, asks instead and does nothing yet.
    pub(crate) fn go(&mut self, then: Then) -> Task<Message> {
        if self.flush(then == Then::Quit) {
            self.proceed(then)
        } else {
            self.dialog = Some(Dialog::SaveFailed(then));
            focus_primary()
        }
    }

    /// The answer "try again" to the save-failed question.
    pub(crate) fn save_retry(&mut self) -> Task<Message> {
        match self.dialog.take() {
            Some(Dialog::SaveFailed(then)) => self.go(then),
            other => {
                self.dialog = other;
                Task::none()
            }
        }
    }

    /// The answer "discard changes": the unsaved edits are dropped and the request goes ahead.
    pub(crate) fn save_discard(&mut self) -> Task<Message> {
        match self.dialog.take() {
            Some(Dialog::SaveFailed(then)) => {
                self.pad_dirty = false;
                self.pad_save_failed = false;
                self.graph_dirty = false;
                self.graph_save_failed = false;
                self.proceed(then)
            }
            other => {
                self.dialog = other;
                Task::none()
            }
        }
    }

    fn proceed(&mut self, then: Then) -> Task<Message> {
        match then {
            Then::OpenSheet(name) => {
                self.open_sheet(&name);
                Task::none()
            }
            Then::NewSheet => match sheets::create(&self.paths.sheets, sheets::NEW_NAME) {
                Ok(name) => {
                    self.sheet_list = sheets::list(&self.paths.sheets);
                    self.open_sheet(&name);
                    widget::text_input::focus(self.pad_id.clone())
                }
                Err(e) => {
                    cosmic_ext_log::error!(
                        "sheet-failed",
                        "A sheet could not be made: {:?}",
                        e.kind()
                    );
                    Task::none()
                }
            },
            Then::RenameSheet(new) => {
                self.rename_open_sheet(new);
                Task::none()
            }
            Then::DeleteSheet => self.delete_sheet(),
            Then::Quit => {
                // Closing the window finishes a delete still on offer.
                self.close_toast();
                crate::leave()
            }
        }
    }
}
