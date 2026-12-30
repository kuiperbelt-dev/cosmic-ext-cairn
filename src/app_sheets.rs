//! The notepad's sheets as the window handles them: saving, opening, renaming, deleting.

use cairn_core::Settings;
use cairn_core::sheets::{self, SheetError, SheetInfo};
use cairn_core::store::Paths;
use cosmic::app::Task;
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::widget::text_editor;

use crate::app::{App, Dialog, Message};
use crate::fl;
use crate::padview;
use crate::unsaved::Then;

impl App {
    pub(crate) fn pad_status(&self) -> Option<String> {
        if self.pad_save_failed {
            return Some(fl!("pad-save-failed"));
        }
        self.pad_flash.then(|| fl!("pad-copied"))
    }

    pub(crate) fn pad_saved(&self) -> bool {
        !self.pad_dirty && !self.pad_save_failed
    }

    pub(crate) fn save_pad(&mut self) {
        let name = self.calc.settings().sheet.clone();
        match sheets::write(&self.paths.sheets, &name, &self.sheet.text()) {
            Ok(()) => {
                self.pad_dirty = false;
                if std::mem::replace(&mut self.pad_save_failed, false) {
                    cosmic_ext_log::info!("notepad-saved-again", "The notepad is saved again");
                }
                self.sheet_list = sheets::list(&self.paths.sheets);
            }
            Err(e) => {
                if !std::mem::replace(&mut self.pad_save_failed, true) {
                    cosmic_ext_log::error!(
                        "notepad-save-failed",
                        "The notepad could not be saved: {:?}",
                        e.kind()
                    );
                }
            }
        }
    }

    /// Opens `name`. Anything unsaved has been written or dropped by the caller.
    pub(crate) fn open_sheet(&mut self, name: &str) {
        let loaded = sheets::load(&self.paths.sheets, name);
        self.pad_unreadable = loaded.is_none();
        let text = loaded.unwrap_or_default();
        self.content = text_editor::Content::with_text(&text);
        self.sheet.set_text(&text);
        self.logs
            .entry(name.to_string())
            .or_default()
            .opened(&self.sheet.text());
        self.pad_view = (0.0, self.pad_view.1);
        self.pad_dirty = false;
        self.pad_save_failed = false;
        let name = name.to_string();
        self.change_settings(|s| s.sheet = name);
    }

    /// Scrolls the notepad so the cursor's line is visible.
    pub(crate) fn follow_cursor(&self) -> Task<Message> {
        let line = padview::cursor_row(self) as f32;
        let (offset, height) = self.pad_view;
        let top = line * padview::LINE_H;
        let bottom = top + padview::LINE_H;
        let to = if top < offset {
            top
        } else if height > 0.0 && bottom > offset + height {
            bottom - height
        } else {
            return Task::none();
        };
        cosmic::iced::widget::scrollable::scroll_to(
            self.scroll_id.clone(),
            AbsoluteOffset {
                x: Some(0.0),
                y: Some(to),
            },
        )
    }

    pub(crate) fn apply_rename(&mut self) -> Task<Message> {
        let Some(Dialog::RenameSheet(new)) = self.dialog.clone() else {
            return Task::none();
        };
        self.go(Then::RenameSheet(new))
    }

    /// Renames the open sheet, which has been saved.
    pub(crate) fn rename_open_sheet(&mut self, new: String) {
        let old = self.calc.settings().sheet.clone();
        match sheets::rename(&self.paths.sheets, &old, &new) {
            Ok(name) => {
                self.dialog = None;
                self.sheet_list = sheets::list(&self.paths.sheets);
                if let Some(log) = self.logs.remove(&old) {
                    self.logs.insert(name.clone(), log);
                }
                self.change_settings(|s| {
                    s.sheet = name.clone();
                    for p in s.pinned.iter_mut().filter(|p| **p == old) {
                        *p = name.clone();
                    }
                });
            }
            Err(SheetError::Name(p)) => {
                self.dialog = Some(Dialog::RenameSheet(new));
                self.rename_problem = Some(p);
            }
            Err(SheetError::Io(e)) => {
                self.dialog = None;
                cosmic_ext_log::error!(
                    "rename-failed",
                    "The sheet could not be renamed: {:?}",
                    e.kind()
                );
            }
        }
    }
}

/// The sheets folder ready to use: the first version's single sheet moved in, a sheet to open chosen or made.
pub(crate) fn open_sheets(paths: &Paths, settings: &Settings) -> (String, Vec<SheetInfo>) {
    match sheets::migrate(&paths.legacy_notepad_file(), &paths.sheets, "Notepad") {
        Ok(Some(_)) => cosmic_ext_log::info!(
            "sheet-moved",
            "Moved the first sheet into the sheets folder"
        ),
        Ok(None) => {}
        Err(e) => cosmic_ext_log::warning!(
            "sheet-move-failed",
            "The first sheet could not be moved: {:?}",
            e.kind()
        ),
    }
    let list = sheets::list(&paths.sheets);
    let name = if !settings.sheet.is_empty() && sheets::exists(&paths.sheets, &settings.sheet) {
        settings.sheet.clone()
    } else if let Some(first) = list.first() {
        first.name.clone()
    } else {
        sheets::create(&paths.sheets, sheets::NEW_NAME).unwrap_or_else(|_| sheets::NEW_NAME.into())
    };
    (name, sheets::list(&paths.sheets))
}
