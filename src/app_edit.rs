//! Changes to the open sheet's text: the editor's edits, and Undo and Redo.

use cairn_core::textlog::{Kind, State, TextLog};
use cosmic::app::Task;
use cosmic::iced::widget::text_editor::{Action, Content, Cursor, Edit};

use crate::app::{App, Message};
use crate::app_toast::Notice;
use cairn_core::Mode;

/// What an edit was, for grouping into undo steps. `selected`: it replaced or removed a selection.
fn kind_of(action: &Action, selected: bool) -> Kind {
    let Action::Edit(edit) = action else {
        return Kind::Whole;
    };
    let typed = |c: char| {
        if c == ' ' { Kind::Space } else { Kind::Type }
    };
    match edit {
        _ if selected => Kind::Whole,
        Edit::Insert(c) => typed(*c),
        // An input method, a dead key's included, hands over what it composed as a paste.
        Edit::Paste(text) => match (text.chars().next(), text.chars().nth(1)) {
            (Some(c), None) => typed(c),
            _ => Kind::Whole,
        },
        Edit::Backspace | Edit::Delete => Kind::Erase,
        _ => Kind::Whole,
    }
}

impl App {
    pub(crate) fn log(&mut self) -> &mut TextLog<Cursor> {
        let name = self.calc.settings().sheet.clone();
        self.logs.entry(name).or_default()
    }

    fn state_now(&self) -> State<Cursor> {
        State {
            text: self.sheet.text(),
            cursor: self.content.cursor(),
        }
    }

    pub(crate) fn edit_sheet(&mut self, action: Action) {
        let before = self.state_now();
        let kind = kind_of(&action, before.cursor.selection.is_some());
        self.content.perform(action);
        self.text_changed();
        let after = self.state_now();
        if after.text != before.text {
            let at = self.started.elapsed();
            self.log().edited(kind, before, after, at);
            self.edited_since_toast = true;
        }
    }

    fn text_changed(&mut self) {
        self.pad_flash = false;
        self.sheet.set_text(&self.content.text());
        self.refresh_spans();
        self.pad_dirty = true;
    }

    fn show_state(&mut self, state: State<Cursor>) -> Task<Message> {
        self.content = Content::with_text(&state.text);
        self.content.move_to(state.cursor);
        self.text_changed();
        self.follow_cursor()
    }

    /// Whether Ctrl+Z takes back the deletion the toast offers, and not typing done since.
    fn undo_is_the_toasts(&self) -> bool {
        matches!(self.notice, Some(Notice::Undo { .. }))
            && (self.mode() != Mode::Notepad || !self.edited_since_toast)
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.undo_is_the_toasts()
            || self.mode() == Mode::Notepad
                && self
                    .logs
                    .get(&self.calc.settings().sheet)
                    .is_some_and(TextLog::can_undo)
    }

    pub(crate) fn can_redo(&self) -> bool {
        self.mode() == Mode::Notepad
            && self
                .logs
                .get(&self.calc.settings().sheet)
                .is_some_and(TextLog::can_redo)
    }

    pub(crate) fn undo(&mut self) -> Task<Message> {
        if self.undo_is_the_toasts() {
            return self.toast_action();
        }
        if self.mode() != Mode::Notepad {
            return Task::none();
        }
        let now = self.state_now();
        match self.log().undo(now) {
            Some(state) => self.show_state(state),
            None => Task::none(),
        }
    }

    pub(crate) fn redo(&mut self) -> Task<Message> {
        if self.mode() != Mode::Notepad {
            return Task::none();
        }
        let now = self.state_now();
        match self.log().redo(now) {
            Some(state) => self.show_state(state),
            None => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn edit(app: &mut App, edit: Edit) {
        app.edit_sheet(Action::Edit(edit));
    }

    #[test]
    fn a_paste_over_the_whole_sheet_comes_back_with_undo() {
        let mut app = crate::test_app();
        app.change_settings(|s| {
            s.mode = Mode::Notepad;
            s.sheet = "undo-test".into();
        });
        app.open_sheet("undo-test");
        let budget = "rent 1200\nfood 450";
        edit(&mut app, Edit::Paste(Arc::new(budget.into())));
        app.content.perform(Action::SelectAll);
        edit(&mut app, Edit::Insert('x'));
        assert_eq!(app.sheet.text(), "x");
        let _ = app.undo();
        assert_eq!(app.sheet.text(), budget);
        let _ = app.undo();
        assert_eq!(app.sheet.text(), "");
        let _ = app.redo();
        assert_eq!(app.sheet.text(), budget);
        // Leaving the sheet writes it, before the next timed save.
        let _ = app.go(crate::unsaved::Then::OpenSheet("undo-test-2".into()));
        let saved = cairn_core::sheets::read(&app.paths.sheets, "undo-test");
        assert_eq!(saved, budget);
    }

    #[test]
    fn a_pasted_column_is_added_up_in_the_entry() {
        use cosmic::Application;
        let mut app = crate::test_app();
        // The field drops the line break and reports 1234.
        let _ = app.update(Message::PasteRead("1234".into(), Some("12\n34".into())));
        assert_eq!(app.calc.entry(), "12+34");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        use cosmic::Application;
        let mut app = crate::test_app();
        std::fs::create_dir_all(&app.paths.sheets).unwrap();
        let path = app.paths.sheets.join("unreadable-test.txt");
        std::fs::write(&path, b"a\0b").unwrap();
        app.open_sheet("unreadable-test");
        let _ = app.update(Message::Pad(Action::Edit(Edit::Insert('x'))));
        let _ = app.update(Message::SaveTick);
        assert_eq!(std::fs::read(&path).unwrap(), b"a\0b");
    }

    #[test]
    fn a_held_delete_key_and_a_double_click_delete_one_sheet() {
        use cosmic::Application;
        use cosmic::iced::keyboard::{Key, Modifiers, key};
        let mut app = crate::test_app();
        app.change_settings(|s| s.mode = Mode::Notepad);
        for name in ["del-a", "del-b", "del-c"] {
            cairn_core::sheets::write(&app.paths.sheets, name, name).unwrap();
        }
        app.open_sheet("del-a");
        let delete = |repeat, captured| Message::Pressed {
            key: Key::Named(key::Named::Delete),
            physical: key::Physical::Unidentified(key::NativeCode::Unidentified),
            modifiers: Modifiers::empty(),
            text: None,
            captured,
            repeat,
        };
        let there = |app: &App, name| cairn_core::sheets::exists(&app.paths.sheets, name);
        // In a text field the key is the field's.
        let _ = app.update(delete(false, true));
        assert!(there(&app, "del-a"));
        let _ = app.update(delete(false, false));
        assert!(!there(&app, "del-a"));
        let next = app.calc.settings().sheet.clone();
        let _ = app.update(delete(true, false));
        let _ = app.update(Message::DeleteSheet);
        assert!(cairn_core::sheets::exists(&app.paths.sheets, &next));
    }
}
