//! What the user chose, kept between runs.

use calc_engine::{Angle, Base, Notation, Word, WordSize};
use serde::{Deserialize, Serialize};

use crate::conv::ConvState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Basic,
    Scientific,
    Programmer,
    Graphing,
    Converter,
    Notepad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotationChoice {
    Normal,
    Scientific,
    Engineering,
}

impl NotationChoice {
    pub fn engine(self) -> Notation {
        match self {
            NotationChoice::Normal => Notation::Auto,
            NotationChoice::Scientific => Notation::Scientific,
            NotationChoice::Engineering => Notation::Engineering,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AngleChoice {
    Degrees,
    Radians,
    Gradians,
}

impl AngleChoice {
    pub fn engine(self) -> Angle {
        match self {
            AngleChoice::Degrees => Angle::Degrees,
            AngleChoice::Radians => Angle::Radians,
            AngleChoice::Gradians => Angle::Gradians,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WordChoice {
    Byte,
    Word,
    DWord,
    QWord,
}

impl WordChoice {
    pub fn engine(self) -> WordSize {
        match self {
            WordChoice::Byte => WordSize::Byte,
            WordChoice::Word => WordSize::Word,
            WordChoice::DWord => WordSize::DWord,
            WordChoice::QWord => WordSize::QWord,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaseChoice {
    Hex,
    Dec,
    Oct,
    Bin,
}

impl BaseChoice {
    pub fn engine(self) -> Base {
        match self {
            BaseChoice::Hex => Base::Hex,
            BaseChoice::Dec => Base::Dec,
            BaseChoice::Oct => Base::Oct,
            BaseChoice::Bin => Base::Bin,
        }
    }
}

pub const DIGITS_MIN: usize = 4;
pub const DIGITS_MAX: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub notation: NotationChoice,
    pub angle: AngleChoice,
    /// The graph's own angle unit, apart from the calculator's.
    pub graph_angle: AngleChoice,
    pub digits: usize,
    /// Show fractions and full-precision integers instead of rounded decimals.
    pub exact: bool,
    pub history_open: bool,
    /// The second page of scientific keys (inverse functions).
    pub second: bool,
    /// The calculator's memory register, when something is stored.
    pub memory: Option<f64>,
    /// The open notepad sheet's name.
    pub sheet: String,
    /// Names of the sheets kept at the top of the list.
    pub pinned: Vec<String>,
    /// Programmer mode: the word size, whether it is signed, and the base bare digits are read in.
    pub word: WordChoice,
    pub signed: bool,
    pub base: BaseChoice,
    pub converter: ConvState,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mode: Mode::Basic,
            notation: NotationChoice::Normal,
            angle: AngleChoice::Degrees,
            graph_angle: AngleChoice::Radians,
            digits: 10,
            exact: false,
            history_open: true,
            second: false,
            memory: None,
            sheet: String::new(),
            pinned: Vec::new(),
            word: WordChoice::DWord,
            signed: false,
            base: BaseChoice::Dec,
            converter: ConvState::default(),
        }
    }
}

impl Settings {
    /// The programmer's word, as the engine names it.
    pub fn engine_word(&self) -> Word {
        Word {
            size: self.word.engine(),
            signed: self.signed,
        }
    }

    /// The settings as stored text; unknown or missing fields fall back to the defaults.
    pub fn try_parse(text: &str) -> Option<Settings> {
        let mut s: Settings = serde_json::from_str(text).ok()?;
        s.digits = s.digits.clamp(DIGITS_MIN, DIGITS_MAX);
        s.converter = s.converter.repaired();
        Some(s)
    }

    pub fn parse(text: &str) -> Settings {
        Settings::try_parse(text).unwrap_or_default()
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings are plain data")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_text_comes_back_as_it_was_saved() {
        let s = Settings {
            mode: Mode::Notepad,
            notation: NotationChoice::Engineering,
            angle: AngleChoice::Radians,
            graph_angle: AngleChoice::Gradians,
            digits: 7,
            exact: true,
            history_open: false,
            second: true,
            memory: Some(-2.5),
            sheet: "Budget".into(),
            pinned: vec!["Budget".into(), "Trip".into()],
            word: WordChoice::Byte,
            signed: true,
            base: BaseChoice::Hex,
            converter: ConvState {
                category: "mass".into(),
                amount: "3".into(),
                from: "lb".into(),
                to: "kg".into(),
                line: "3 lb to kg".into(),
            },
        };
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn the_graph_is_in_radians_whatever_the_calculator_was_set_to() {
        let s = Settings::parse("{\"angle\": \"Degrees\"}");
        assert_eq!(s.angle, AngleChoice::Degrees);
        assert_eq!(s.graph_angle, AngleChoice::Radians);
    }

    #[test]
    fn garbage_gives_the_defaults_and_digits_stay_in_range() {
        assert_eq!(Settings::parse("not json"), Settings::default());
        assert_eq!(Settings::parse("{\"digits\": 99}").digits, 12);
        assert_eq!(Settings::parse("{\"digits\": 1}").digits, 4);
        // A field added later is missing from an old file.
        assert_eq!(
            Settings::parse("{\"mode\":\"Scientific\"}").mode,
            Mode::Scientific
        );
        assert_eq!(Settings::parse("{\"mode\":\"Scientific\"}").digits, 10);
    }
}
