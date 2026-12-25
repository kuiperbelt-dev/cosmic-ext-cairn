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
    CopyResult,
    CopyExpression,
    Clear,
    ClearHistory,
    Swap,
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
            MenuAction::CopyResult => fl!("menu-copy-result"),
            MenuAction::CopyExpression => fl!("menu-copy-expression"),
            MenuAction::Clear => fl!("menu-clear"),
            MenuAction::ClearHistory => fl!("menu-clear-history"),
            MenuAction::Swap => fl!("menu-swap"),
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
        bind(&[Ctrl], ch("c"), MenuAction::CopyResult),
        bind(&[Ctrl, Shift], ch("c"), MenuAction::CopyExpression),
        bind(&[], Key::Named(Named::Escape), MenuAction::Clear),
        bind(&[Ctrl, Shift], ch("s"), MenuAction::Swap),
        bind(&[Ctrl], ch("n"), MenuAction::New),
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
    use cosmic::iced::keyboard::Modifiers;

    fn pressed(mods: Modifiers, key: &str) -> Option<MenuAction> {
        keybinds()
            .into_iter()
            .find(|(kb, _)| kb.matches(mods, &Key::Character(key.into()), None))
            .map(|(_, a)| a)
    }

    #[test]
    fn the_shortcuts_view_opens_with_either_character_of_its_key() {
        let shifted = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(pressed(shifted, "?"), Some(MenuAction::Shortcuts));
        assert_eq!(pressed(shifted, "/"), Some(MenuAction::Shortcuts));
        assert_eq!(pressed(Modifiers::CTRL, "?"), Some(MenuAction::Shortcuts));
    }

    #[test]
    fn the_mode_keys_follow_the_tabs() {
        assert_eq!(
            pressed(Modifiers::CTRL, "3"),
            Some(MenuAction::Mode(Mode::Programmer))
        );
        assert_eq!(
            pressed(Modifiers::CTRL, "5"),
            Some(MenuAction::Mode(Mode::Converter))
        );
        assert_eq!(
            pressed(Modifiers::CTRL, "6"),
            Some(MenuAction::Mode(Mode::Notepad))
        );
    }

    #[test]
    fn a_menu_shows_one_key_for_each_action() {
        let shown = menu_keys();
        let of = |a| -> Vec<String> {
            shown
                .iter()
                .filter(|(_, b)| **b == a)
                .map(|(kb, _)| kb.to_string())
                .collect()
        };
        assert_eq!(of(MenuAction::Shortcuts), ["Ctrl + ?"]);
        assert_eq!(of(MenuAction::Clear), ["ESC"]);
        assert_eq!(of(MenuAction::CopyExpression), ["Ctrl + Shift + C"]);
        assert_eq!(shown.len(), keybinds().len() - 2);
    }

    #[test]
    fn the_view_menu_marks_the_mode_history_and_exact_results() {
        let at = |a| checked(a, Mode::Graphing, true, false);
        assert_eq!(at(MenuAction::Mode(Mode::Graphing)), Some(true));
        assert_eq!(at(MenuAction::Mode(Mode::Basic)), Some(false));
        assert_eq!(at(MenuAction::ToggleHistory), Some(true));
        assert_eq!(at(MenuAction::ToggleExact), Some(false));
        assert_eq!(at(MenuAction::Shortcuts), None);
    }

    #[test]
    fn no_two_rows_share_a_key() {
        assert_eq!(keybinds().len(), table().len());
    }
}
