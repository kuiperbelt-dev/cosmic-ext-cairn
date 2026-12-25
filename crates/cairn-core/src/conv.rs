//! The converter: an amount, two units of a category, and the line that says so. The units and every
//! conversion are the engine's.

use calc_engine::{
    Answer, Category, Context, EvalError, Unit, categories, convert, evaluate, find_unit,
    parse_conversion,
};
use serde::{Deserialize, Serialize};

use crate::calc::copy_text;

/// The categories listed first.
const FIRST: [&str; 2] = ["length", "currency"];
/// How many other units the "also in" list shows.
pub const ALSO: usize = 5;

/// What is kept between runs: the typed line, and the cards it last matched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvState {
    pub category: String,
    pub amount: String,
    pub from: String,
    pub to: String,
    pub line: String,
}

impl Default for ConvState {
    fn default() -> Self {
        let mut s = ConvState {
            category: "length".into(),
            amount: "1".into(),
            from: "mi".into(),
            to: "km".into(),
            line: String::new(),
        };
        s.line = s.written();
        s
    }
}

/// The pair a category starts with.
fn default_pair(id: &str) -> (&'static str, &'static str) {
    match id {
        "length" => ("mi", "km"),
        "currency" => ("USD", "EUR"),
        "area" => ("acre", "m^2"),
        "data" => ("GB", "GiB"),
        "energy" => ("kcal", "kJ"),
        "fuel" => ("mpg", "L/100km"),
        "mass" => ("lb", "kg"),
        "pressure" => ("psi", "bar"),
        "speed" => ("mph", "km/h"),
        "temperature" => ("°F", "°C"),
        "time" => ("h", "min"),
        "volume" => ("gal", "L"),
        "angle" => ("°", "rad"),
        _ => ("", ""),
    }
}

/// The categories in the order the list shows them.
pub fn listed() -> Vec<&'static Category> {
    let all = categories();
    let first = FIRST
        .iter()
        .filter_map(|id| all.iter().find(|c| c.id == *id));
    first
        .chain(all.iter().filter(|c| !FIRST.contains(&c.id)))
        .collect()
}

/// One conversion, ready to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    /// The number alone.
    pub number: String,
    /// The number and unit.
    pub text: String,
    /// The same without digit grouping, for the clipboard.
    pub copy: String,
}

fn value_of(a: &Answer, unit: &Unit, ctx: &Context) -> Value {
    let bare = |text: String| match &a.unit {
        Some(u) => text
            .strip_suffix(u.as_str())
            .map_or(text.clone(), |t| t.trim_end().to_string()),
        None => text,
    };
    let plain = bare(a.plain_text(ctx.options()));
    let plain = match ctx.options().locale.decimal {
        '.' => plain,
        mark => plain.replace('.', &mark.to_string()),
    };
    let number = bare(a.text.clone());
    Value {
        text: format!("{number} {}", unit.code),
        number,
        copy: format!("{plain} {}", unit.code),
    }
}

impl ConvState {
    /// The cards as a line.
    fn written(&self) -> String {
        format!("{} {} to {}", self.amount, self.from, self.to)
    }

    pub fn category(&self) -> &'static Category {
        categories()
            .iter()
            .find(|c| c.id == self.category)
            .unwrap_or(&categories()[0])
    }

    fn unit(&self, code: &str, fallback: &str) -> &'static Unit {
        let units = self.category().units;
        units
            .iter()
            .find(|u| u.code == code)
            .or_else(|| units.iter().find(|u| u.code == fallback))
            .unwrap_or(&units[0])
    }

    pub fn from_unit(&self) -> &'static Unit {
        self.unit(&self.from, default_pair(self.category().id).0)
    }

    pub fn to_unit(&self) -> &'static Unit {
        self.unit(&self.to, default_pair(self.category().id).1)
    }

    pub fn set_line(&mut self, text: &str) {
        self.line = text.to_string();
        if let Some(c) = parse_conversion(text) {
            self.category = c.category.id.into();
            self.amount = c.amount;
            self.from = c.from.code.into();
            self.to = c.to.code.into();
        }
    }

    pub fn set_category(&mut self, id: &str) {
        if id == self.category {
            return;
        }
        let (from, to) = default_pair(id);
        self.category = id.into();
        self.from = from.into();
        self.to = to.into();
        self.line = self.written();
    }

    pub fn set_amount(&mut self, amount: &str) {
        self.amount = amount.to_string();
        self.line = self.written();
    }

    pub fn set_from(&mut self, code: &str) {
        // Picking the other card's unit swaps them.
        if code == self.to {
            self.to = self.from.clone();
        }
        self.from = code.into();
        self.line = self.written();
    }

    pub fn set_to(&mut self, code: &str) {
        if code == self.from {
            self.from = self.to.clone();
        }
        self.to = code.into();
        self.line = self.written();
    }

    pub fn swap(&mut self) {
        std::mem::swap(&mut self.from, &mut self.to);
        self.line = self.written();
    }

    /// Whether the line is one the cards show. A line of anything else is worked out as typed.
    pub fn line_is_cards(&self) -> bool {
        self.line == self.written() || parse_conversion(&self.line).is_some()
    }

    /// The line worked out: the cards' conversion, or whatever else was typed. None while there is nothing to work
    /// out.
    pub fn line_result(&self, ctx: &Context) -> Option<Result<Value, EvalError>> {
        if self.line.trim().is_empty() {
            return None;
        }
        if self.line_is_cards() {
            return self.result(ctx);
        }
        Some(evaluate(&self.line, ctx).map(|a| Value {
            number: a.text.clone(),
            text: a.text.clone(),
            copy: copy_text(&a, ctx.options()),
        }))
    }

    /// The "to" card's number. None while there is no amount or it cannot be converted.
    pub fn result(&self, ctx: &Context) -> Option<Result<Value, EvalError>> {
        if self.amount.trim().is_empty() {
            return None;
        }
        let to = self.to_unit();
        Some(convert(&self.amount, self.from_unit(), to, ctx).map(|a| value_of(&a, to, ctx)))
    }

    /// The units the category offers. A currency without a rate is left out once there are rates.
    pub fn units(&self, ctx: &Context) -> Vec<&'static Unit> {
        let money = self.category().id == "currency";
        self.category()
            .units
            .iter()
            .filter(|u| !money || ctx.rates().is_none_or(|r| r.has(u.code)))
            .collect()
    }

    /// The amount in other units of the category.
    pub fn also_in(&self, ctx: &Context) -> Vec<(&'static Unit, Value)> {
        if self.amount.trim().is_empty() {
            return Vec::new();
        }
        let (from, to) = (self.from_unit(), self.to_unit());
        self.units(ctx)
            .into_iter()
            .filter(|u| u.code != from.code && u.code != to.code)
            .filter_map(|u| {
                let a = convert(&self.amount, from, u, ctx).ok()?;
                Some((u, value_of(&a, u, ctx)))
            })
            .take(ALSO)
            .collect()
    }

    /// Makes the state one the catalog knows, as a saved file may name a unit it does not.
    pub fn repaired(mut self) -> ConvState {
        if find_unit(&self.from).is_none() || find_unit(&self.to).is_none() {
            return ConvState::default();
        }
        self.category = self.category().id.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calc_engine::Rates;

    fn ctx() -> Context {
        let mut c = Context::new();
        c.set_rates(Rates::from_pairs(
            "2026-12-18",
            &[("USD", 1.25), ("GBP", 0.8), ("JPY", 160.0)],
        ));
        c
    }

    #[test]
    fn a_typed_line_moves_the_cards_and_the_cards_write_the_line() {
        let mut s = ConvState::default();
        s.set_line("250 USD to EUR");
        assert_eq!(
            (s.category.as_str(), s.from_unit().code, s.to_unit().code),
            ("currency", "USD", "EUR")
        );
        assert_eq!(s.result(&ctx()).unwrap().unwrap().number, "200");
        s.swap();
        assert_eq!(s.line, "250 EUR to USD");
        assert_eq!(s.result(&ctx()).unwrap().unwrap().copy, "312.50 USD");
        s.set_amount("4");
        assert_eq!(s.line, "4 EUR to USD");
        s.set_to("GBP");
        assert_eq!(s.line, "4 EUR to GBP");
    }

    #[test]
    fn picking_the_other_cards_unit_swaps_the_two() {
        let mut s = ConvState::default();
        s.set_from("km");
        assert_eq!(s.line, "1 km to mi");
        s.set_to("km");
        assert_eq!(s.line, "1 mi to km");
    }

    #[test]
    fn a_line_that_is_not_a_listed_conversion_is_still_worked_out_and_leaves_the_cards() {
        let mut s = ConvState::default();
        s.set_line("2 + 3");
        assert_eq!(s.line_result(&ctx()).unwrap().unwrap().text, "5");
        assert!(!s.line_is_cards());
        assert_eq!(s.from_unit().code, "mi");
    }

    #[test]
    fn each_category_starts_with_a_pair_of_its_own_units() {
        for c in listed() {
            let mut s = ConvState {
                category: "".into(),
                ..ConvState::default()
            };
            s.set_category(c.id);
            let (from, to) = default_pair(c.id);
            assert_eq!(
                (s.from_unit().code, s.to_unit().code),
                (from, to),
                "{}",
                c.id
            );
            assert_ne!(from, to);
        }
        assert_eq!(listed()[0].id, "length");
        assert_eq!(listed()[1].id, "currency");
    }

    #[test]
    fn also_in_skips_the_two_shown_and_currencies_without_a_rate() {
        let mut s = ConvState::default();
        s.set_line("10 EUR to USD");
        let codes: Vec<&str> = s.also_in(&ctx()).iter().map(|(u, _)| u.code).collect();
        assert_eq!(codes, ["GBP", "JPY"]);
        s.set_line("1 km to m");
        let also = s.also_in(&ctx());
        assert_eq!(also.len(), ALSO);
        assert_eq!(also[0].0.code, "mm");
        assert_eq!(also[0].1.number, "1,000,000");
    }

    #[test]
    fn without_rates_money_says_so_and_offers_every_currency() {
        let mut s = ConvState::default();
        s.set_category("currency");
        let none = Context::new();
        assert!(s.result(&none).unwrap().is_err());
        assert!(s.also_in(&none).is_empty());
        assert!(s.units(&none).len() > 20);
    }

    #[test]
    fn a_saved_unit_the_catalog_does_not_have_starts_over() {
        let s = ConvState {
            from: "cubit".into(),
            ..ConvState::default()
        };
        assert_eq!(s.repaired(), ConvState::default());
    }

    #[test]
    fn the_line_names_the_unit_of_the_card() {
        let of = |line: &str| {
            let mut s = ConvState::default();
            s.set_line(line);
            let v = s.line_result(&ctx()).unwrap().unwrap();
            (v.text, v.copy)
        };
        let both = |t: &str| (t.to_string(), t.to_string());
        assert_eq!(of("5 km/L to L/100km"), both("20 L/100km"));
        assert_eq!(of("-40 °C to °F"), both("-40 °F"));
        assert_eq!(of("5 mph to km/h"), both("8.04672 km/h"));
        // Lines that are not the cards' keep the evaluator's words.
        assert_eq!(of("2 km + 3 km to m"), ("5,000 m".into(), "5000 m".into()));
    }

    #[test]
    fn an_emptied_amount_is_not_an_error() {
        let mut s = ConvState::default();
        s.set_amount("");
        assert!(s.line_result(&ctx()).is_none());
    }
}
