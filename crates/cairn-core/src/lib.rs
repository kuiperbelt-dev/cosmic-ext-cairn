//! The logic of Cairn without any UI type: keypad actions, the calculator line, history, settings,
//! notepad sheets and where they are stored.

#![cfg_attr(not(test), warn(clippy::print_stderr, clippy::print_stdout))]

pub mod calc;
pub mod conv;
pub mod dates;
pub mod fit;
pub mod graph;
pub mod graph_edit;
pub mod graph_params;
pub mod graph_points;
pub mod history;
pub mod keys;
pub mod layout;
mod marks;
pub mod pad;
pub mod prog;
pub mod rates;
pub mod settings;
pub mod sheets;
pub mod store;
pub mod textlog;
pub mod undo;

pub use calc::{Calc, Display, ResultText};
pub use conv::ConvState;
pub use history::{DayLabel, History, HistoryEntry};
pub use keys::{Action, Key};
pub use pad::{Row, Sheet, SpanKind};
pub use prog::Programmer;
pub use settings::{AngleChoice, BaseChoice, Mode, NotationChoice, Settings, WordChoice};
