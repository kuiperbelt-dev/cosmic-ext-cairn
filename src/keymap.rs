//! Every global key, in one table: the app matches key presses against it, the menus print it and the shortcuts
//! view lists it.

use std::collections::HashMap;

use cairn_core::Mode;
use cosmic::iced::core::keyboard::{Key, key::Named};
use cosmic::widget::menu::{self, KeyBind, key_bind::Modifier};

use crate::app::Message;
use crate::fl;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Undo,
    Redo,
    CopyResult,
    CopyExpression,
    Clear,
    ClearHistory,
    Swap,
    Search,
    Rename,
    Pin,
    Delete,
    ToggleHistory,
    ToggleExact,
    New,
    Mode(Mode),
    Shortcuts,
    About,
    CloseWindow,
    Quit,
}

impl menu::Action for MenuAction {
    type Message = Message;

    fn message(&self) -> Message {
        Message::Menu(*self)
    }
}

/// The headings of the shortcuts view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Modes,
    Editing,
    View,
    Window,
}

pub const GROUPS: [Group; 4] = [Group::Modes, Group::Editing, Group::View, Group::Window];

impl Group {
    pub fn title(self) -> String {
        match self {
            Group::Modes => fl!("keys-modes"),
            Group::Editing => fl!("keys-editing"),
            Group::View => fl!("keys-view"),
            Group::Window => fl!("keys-window"),
        }
    }
}

impl MenuAction {
    pub fn group(self) -> Group {
        match self {
            MenuAction::Mode(_) => Group::Modes,
            MenuAction::CopyResult
            | MenuAction::CopyExpression
            | MenuAction::Clear
            | MenuAction::ClearHistory
            | MenuAction::Swap
            | MenuAction::Undo
            | MenuAction::Redo
            | MenuAction::Search
            | MenuAction::Rename
            | MenuAction::Pin
            | MenuAction::Delete
            | MenuAction::New => Group::Editing,
            MenuAction::ToggleHistory | MenuAction::ToggleExact => Group::View,
            MenuAction::Shortcuts
            | MenuAction::About
            | MenuAction::CloseWindow
            | MenuAction::Quit => Group::Window,
        }
    }

    pub fn label(self) -> String {
        match self {
            MenuAction::Undo => fl!("undo"),
            MenuAction::Redo => fl!("menu-redo"),
            MenuAction::CopyResult => fl!("menu-copy-result"),
            MenuAction::CopyExpression => fl!("menu-copy-expression"),
            MenuAction::Clear => fl!("menu-clear"),
            MenuAction::ClearHistory => fl!("menu-clear-history"),
            MenuAction::Swap => fl!("menu-swap"),
            MenuAction::Search => fl!("menu-search"),
            MenuAction::Rename => fl!("menu-rename"),
            MenuAction::Pin => fl!("sheet-pin"),
            MenuAction::Delete => fl!("sheet-delete"),
            MenuAction::ToggleHistory => fl!("menu-history"),
            MenuAction::ToggleExact => fl!("menu-exact"),
            MenuAction::New => fl!("menu-new"),
            MenuAction::Mode(m) => crate::app::mode_label(m),
            MenuAction::Shortcuts => fl!("menu-shortcuts"),
            MenuAction::About => fl!("menu-about", app = crate::APP_NAME),
            MenuAction::CloseWindow => fl!("menu-close"),
            MenuAction::Quit => fl!("menu-quit"),
        }
    }
}

/// Whether a menu entry shows a check mark, and whether it is on. None for entries that are not a choice.
pub fn checked(a: MenuAction, mode: Mode, history: bool, exact: bool) -> Option<bool> {
    match a {
        MenuAction::Mode(m) => Some(m == mode),
        MenuAction::ToggleHistory => Some(history),
        MenuAction::ToggleExact => Some(exact),
        _ => None,
    }
}

/// The keys in the order the shortcuts view lists them. None is one COSMIC uses: no Super, no Super+letter.
/// An action may have several keys; a shifted symbol arrives as either of its two characters.
pub fn table() -> Vec<(KeyBind, MenuAction)> {
    use Modifier::{Ctrl, Shift};
    let ch = |c: &str| Key::Character(c.into());
    let bind = |mods: &[Modifier], key: Key, a: MenuAction| {
        (
            KeyBind {
                modifiers: mods.to_vec(),
                key,
            },
            a,
        )
    };
    let mut t: Vec<(KeyBind, MenuAction)> = ["1", "2", "3", "4", "5", "6"]
        .iter()
        .zip(crate::app::MODES)
        .map(|(n, m)| bind(&[Ctrl], ch(n), MenuAction::Mode(m)))
        .collect();
    t.extend([
        bind(&[Ctrl], ch("z"), MenuAction::Undo),
        bind(&[Ctrl, Shift], ch("z"), MenuAction::Redo),
        bind(&[Ctrl], ch("c"), MenuAction::CopyResult),
        bind(&[Ctrl, Shift], ch("c"), MenuAction::CopyExpression),
        bind(&[], Key::Named(Named::Escape), MenuAction::Clear),
        bind(&[Ctrl, Shift], ch("s"), MenuAction::Swap),
        bind(&[Ctrl], ch("n"), MenuAction::New),
        bind(&[Ctrl], ch("f"), MenuAction::Search),
        bind(&[], Key::Named(Named::F2), MenuAction::Rename),
        bind(&[], Key::Named(Named::Delete), MenuAction::Delete),
        bind(&[Ctrl], ch("h"), MenuAction::ToggleHistory),
        bind(&[Ctrl], ch("e"), MenuAction::ToggleExact),
    ]);
    t.extend(cosmic_keylabel::help_binds().map(|kb| (kb, MenuAction::Shortcuts)));
    t.extend([
        bind(&[Ctrl], ch("w"), MenuAction::CloseWindow),
        bind(&[Ctrl], ch("q"), MenuAction::Quit),
    ]);
    t
}

/// The table as the map key presses are matched against.
pub fn keybinds() -> HashMap<KeyBind, MenuAction> {
    table().into_iter().collect()
}

/// The map as the menus print it. A menu shows one key for an action, so the shifted forms of Ctrl+? are left out.
pub fn menu_keys() -> HashMap<KeyBind, MenuAction> {
    let mut shown = cosmic_keylabel::for_menus(&keybinds());
    shown.retain(|kb, a| *a != MenuAction::Shortcuts || !kb.modifiers.contains(&Modifier::Shift));
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_rows_share_a_key() {
        assert_eq!(keybinds().len(), table().len());
    }
}
