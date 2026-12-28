//! What the window can be asked to do, and the states its dialog, drawer and rates can be in.

use cairn_core::graph_edit::GraphMsg;
use cairn_core::keys::Action;
use cairn_core::{AngleChoice, BaseChoice, NotationChoice, WordChoice};
use calc_engine::Rates;
use cosmic::iced::core::keyboard::{Key, Modifiers};
use cosmic::iced::keyboard;
use cosmic::iced::widget::scrollable::Viewport;
use cosmic::iced::widget::text_editor;
use cosmic::widget::segmented_button;

use crate::keymap::MenuAction;
use crate::unsaved::Then;

/// What the drawer at the side shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    History,
    Sheets,
    Keys,
    About,
}

/// What the last try for new currency rates did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RatesState {
    #[default]
    Idle,
    Loading,
    Failed,
}
/// A question the window asks before going on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// Renaming the open sheet; holds the name as typed.
    RenameSheet(String),
    /// A save failed while leaving the open sheet or the window; holds what the user asked for.
    SaveFailed(Then),
}

#[derive(Clone, Debug)]
pub enum Message {
    Mode(segmented_button::Entity),
    Key(Action),
    Entry(String),
    /// Text pasted into the entry: what the field then holds.
    EntryPasted(String),
    /// The entry after a paste, and the clipboard it came from.
    PasteRead(String, Option<String>),
    SetNotation(NotationChoice),
    /// The notation list's entry, in the narrow layout.
    SetNotationAt(usize),
    SetAngle(AngleChoice),
    SetGraphAngle(AngleChoice),
    /// The angle list's entry, in the narrow layout.
    SetAngleAt(usize),
    SetDigits(usize),
    SetExact(bool),
    HistoryUseExpression(usize),
    HistoryUseResult(usize),
    HistoryQuery(String),
    HistorySearchToggle,
    ClearHistory,
    /// The toast's button: Undo, Try again or Show file.
    ToastAction,
    ToastClose,
    /// The time of the toast of this number is up.
    ToastExpired(u64),
    CancelDialog,
    SaveRetry,
    SaveDiscard,
    SheetOpen(String),
    SheetNew,
    SheetQuery(String),
    SheetPin,
    AskRenameSheet,
    RenameInput(String),
    RenameApply,
    DeleteSheet,
    GraphExpr(usize, String),
    GraphToggle(usize),
    GraphRemove(usize),
    GraphSelect(usize),
    GraphPan(f64, f64),
    GraphZoom {
        at: (f64, f64),
        size: (f64, f64),
        factor: f64,
    },
    GraphZoomCenter(f64),
    GraphReset,
    Graph(GraphMsg),
    /// The pointer picked a point of interest: its kind, x and y, for the log.
    GraphPicked(&'static str, f64, f64),
    RatesCheck,
    /// Download now, due or not.
    RatesUpdate,
    RatesDone(Result<Option<Rates>, crate::rates_net::Failed>),
    ProgEntry(String),
    ProgFlip(u32),
    ProgBase(BaseChoice),
    ProgWord(WordChoice),
    /// The word size list's entry, in the narrow layout.
    ProgWordAt(usize),
    ProgSigned(bool),
    ConvLine(String),
    ConvSubmit,
    ConvCategory(&'static str),
    ConvAmount(String),
    ConvFrom(&'static str),
    ConvTo(&'static str),
    ConvSwap,
    ConvCopy(String),
    /// The narrow layout's second page: scientific functions, or the programmer's bits.
    SecondPage(bool),
    ModeAt(usize),
    OpenDrawer(Drawer),
    CloseDrawer,
    OpenUrl(String),
    Resized(f32, f32),
    Pad(text_editor::Action),
    PadScrolled(Viewport),
    CopyLine(usize),
    /// Shows the folder of the sheet that cannot be read.
    ShowSheetFile,
    /// The "Copied" of the copy with this number has been up long enough.
    CopiedShown(u64),
    SaveTick,
    Focus,
    FocusDialog,
    Menu(MenuAction),
    Pressed {
        key: Key,
        physical: keyboard::key::Physical,
        modifiers: Modifiers,
        text: Option<String>,
        /// A widget took the key press.
        captured: bool,
        /// The key is being held down.
        repeat: bool,
    },
    Surface(cosmic::surface::Action<Message>),
    CloseRequested,
}
