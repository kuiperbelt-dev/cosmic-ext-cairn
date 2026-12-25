//! The calculator line: what is typed, what it works out to, and the history of what was committed.
//! All math goes through `calc_engine`.

use calc_engine::{Answer, Context, ErrorKind, Locale, Notation, Options, Rates, evaluate};

use crate::history::{History, HistoryEntry};
use crate::keys::{Action, CONTINUES_ANSWER};
use crate::settings::Settings;

/// A result ready to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultText {
    pub text: String,
    /// The text the clipboard gets: period decimal point, no grouping.
    pub copy: String,
    pub approximate: bool,
}

/// Everything the window draws for the calculator.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Display {
    /// The line above the result: the entry, or the last committed expression.
    pub expr: String,
    pub result: Option<ResultText>,
    /// Why Enter found no answer.
    pub error: Option<String>,
    /// The last answer, as text.
    pub ans: Option<String>,
    /// The result in plain notation, when the chosen notation writes it differently.
    pub normal: Option<String>,
    /// The result as a plain number for the memory keys: a percentage as its fraction (`10%` is 0.1), nothing for
    /// a quantity with a unit.
    pub value: Option<f64>,
    /// The date of the rates a currency conversion used.
    pub rates_date: Option<String>,
}

const MEMORY_DIGITS: usize = 15;

struct Committed {
    expr: String,
    /// The answer before this expression, for a repeat evaluation after a settings change.
    prev_ans: Option<Answer>,
}

pub struct Calc {
    settings: Settings,
    locale: Locale,
    ctx: Context,
    entry: String,
    committed: Option<Committed>,
    error: Option<String>,
    pub history: History,
    display: Display,
}

/// `*`, `/` and `-` typed on a keyboard become the signs the keypad writes.
pub fn prettify_typed(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '*' => '\u{d7}',
            '/' => '\u{f7}',
            '-' => '\u{2212}',
            c => c,
        })
        .collect()
}

/// The text as the engine reads it: `2e−3` (minus sign after an exponent mark) becomes `2e-3`, and open
/// parentheses are closed.
pub fn engine_text(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() + 2);
    for (i, &c) in chars.iter().enumerate() {
        let after_exponent =
            i >= 2 && chars[i - 1] == 'e' && (chars[i - 2].is_ascii_digit() || chars[i - 2] == '.');
        out.push(if c == '\u{2212}' && after_exponent {
            '-'
        } else {
            c
        });
    }
    let open = out.chars().filter(|&c| c == '(').count();
    let close = out.chars().filter(|&c| c == ')').count();
    for _ in close..open {
        out.push(')');
    }
    out
}

/// The text the clipboard and the entry get for an answer: no grouping, and the decimal mark the locale writes and
/// reads (`2,5` in a decimal-comma locale). Text that is not a plain number is left as shown.
pub fn copy_text(a: &Answer, options: &Options) -> String {
    let text = a.plain_text(options);
    match options.locale.decimal {
        '.' => text,
        mark if a.value.is_some() => text.replace('.', &mark.to_string()),
        _ => text,
    }
}

/// An answer as the number it stands for, when it is one: a percentage is its fraction, a quantity with a unit
/// is not a plain number.
fn plain_number(a: &Answer) -> Option<f64> {
    match a.unit.as_deref() {
        None => a.value,
        Some("%") => a.value.map(|v| v / 100.0),
        Some(_) => None,
    }
}

/// Replaces `1.5e14` with `1.5\u{d7}10\u{b9}\u{2074}` so the exponent reads as a power.
pub fn pretty_exponent(text: &str) -> String {
    let Some(at) = text.find('e') else {
        return text.to_string();
    };
    let (mantissa, rest) = text.split_at(at);
    let exp = &rest[1..];
    let digits = exp.strip_prefix('-').unwrap_or(exp);
    if mantissa.is_empty()
        || !mantissa
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | ' '))
        || digits.is_empty()
        || !digits.chars().all(|c| c.is_ascii_digit())
    {
        return text.to_string();
    }
    let mut out = format!("{mantissa} \u{d7} 10");
    if exp.starts_with('-') {
        out.push('\u{207b}');
    }
    for d in digits.chars() {
        out.push(match d {
            '0' => '\u{2070}',
            '1' => '\u{b9}',
            '2' => '\u{b2}',
            '3' => '\u{b3}',
            d => char::from_u32(0x2070 + d as u32 - '0' as u32).unwrap_or(d),
        });
    }
    out
}

impl Calc {
    pub fn new(settings: Settings, locale: Locale, history: History) -> Calc {
        let mut calc = Calc {
            settings,
            locale,
            ctx: Context::new(),
            entry: String::new(),
            committed: None,
            error: None,
            history,
            display: Display::default(),
        };
        calc.apply_options();
        calc.refresh();
        calc
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn display(&self) -> &Display {
        &self.display
    }

    pub fn entry(&self) -> &str {
        &self.entry
    }

    fn options(&self, notation: Notation) -> Options {
        Options {
            angle: self.settings.angle.engine(),
            notation,
            digits: self.settings.digits,
            locale: self.locale.clone(),
            ..Options::default()
        }
    }

    fn apply_options(&mut self) {
        let o = self.options(self.settings.notation.engine());
        self.ctx.set_options(o);
    }

    /// Uses these currency rates from now on.
    pub fn set_rates(&mut self, rates: Rates) {
        self.ctx.set_rates(rates);
        self.refresh();
    }

    /// Changes a setting and works the display out again.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.apply_options();
        self.refresh();
    }

    /// The entry as the text field holds it.
    pub fn set_entry(&mut self, text: &str) {
        let typed = prettify_typed(text);
        // An operator typed right after an answer continues from it, as the keypad does.
        self.entry = if self.entry.is_empty()
            && self.committed.is_some()
            && CONTINUES_ANSWER.contains(&typed.as_str())
        {
            format!("ans{typed}")
        } else {
            typed
        };
        self.committed = self.committed.take().filter(|_| self.entry.is_empty());
        self.error = None;
        self.refresh();
    }

    /// Text typed with no field focused: it goes after the entry.
    pub fn type_text(&mut self, text: &str) {
        let joined = format!("{}{text}", self.entry);
        self.set_entry(&joined);
    }

    pub fn apply(&mut self, action: Action, now: u64) {
        match action {
            Action::Insert(text) => self.insert(text),
            Action::Constant(name) => self.insert_constant(name),
            Action::Point => {
                let mark = self.locale.decimal.to_string();
                self.insert(&mark);
            }
            Action::Clear => {
                self.entry.clear();
                self.committed = None;
                self.error = None;
            }
            Action::Backspace => {
                self.backspace();
                self.error = None;
            }
            Action::Negate => self.negate(),
            Action::Equals => self.equals(now),
            Action::ToggleAngle => {
                self.settings.angle = match self.settings.angle {
                    crate::AngleChoice::Degrees => crate::AngleChoice::Radians,
                    crate::AngleChoice::Radians => crate::AngleChoice::Gradians,
                    crate::AngleChoice::Gradians => crate::AngleChoice::Degrees,
                };
                self.apply_options();
            }
            Action::MemoryClear => self.settings.memory = None,
            Action::MemoryRecall => self.recall_memory(),
            Action::MemoryAdd => self.add_to_memory(1.0),
            Action::MemorySubtract => self.add_to_memory(-1.0),
            Action::Second => self.settings.second = !self.settings.second,
        }
        self.refresh();
    }

    fn add_to_memory(&mut self, sign: f64) {
        if let Some(v) = self.display.value.filter(|v| v.is_finite()) {
            self.settings.memory = Some(self.settings.memory.unwrap_or(0.0) + sign * v);
        }
    }

    /// The memory as text for the entry: plain digits, at most 15 of them, more than the display shows.
    pub fn memory_text(&self) -> Option<String> {
        let m = self.settings.memory?;
        let opts = Options {
            notation: Notation::Plain,
            digits: MEMORY_DIGITS,
            locale: Locale {
                group: None,
                ..self.locale.clone()
            },
            ..Options::default()
        };
        let ctx = Context::with_options(Options {
            locale: Locale::plain(),
            ..opts.clone()
        });
        evaluate(&format!("{m:?}"), &ctx)
            .ok()
            .map(|a| copy_text(&a, &opts))
    }

    fn recall_memory(&mut self) {
        if let Some(t) = self.memory_text() {
            self.insert(&prettify_typed(&t));
        }
    }

    /// A constant after a digit or a closing parenthesis is multiplied in: `2e` would read as an exponent mark.
    fn insert_constant(&mut self, name: &str) {
        let joins = self.error.is_none()
            && !self.entry.is_empty()
            && self
                .entry
                .ends_with(|c: char| c.is_ascii_digit() || c == ')');
        if joins {
            self.insert("\u{d7}");
        }
        self.insert(name);
    }

    fn insert(&mut self, text: &str) {
        self.error = None;
        if self.entry.is_empty() {
            if self.committed.is_some() && CONTINUES_ANSWER.contains(&text) {
                self.entry.push_str("ans");
            }
            self.committed = None;
        }
        self.entry.push_str(text);
    }

    /// Removes the last character; a function name or spaced word goes whole.
    fn backspace(&mut self) {
        if self.entry.is_empty() {
            return;
        }
        let last = self.entry.pop().expect("not empty");
        if last == '(' {
            while self.entry.ends_with(|c: char| c.is_ascii_alphabetic()) {
                self.entry.pop();
            }
        } else if last == ' ' {
            while self.entry.ends_with(|c: char| c.is_ascii_alphabetic()) {
                self.entry.pop();
            }
            if self.entry.ends_with(' ') {
                self.entry.pop();
            }
        }
    }

    /// Flips the sign of the whole entry. A plain number just gains or loses its minus.
    fn negate(&mut self) {
        if self.entry.is_empty() {
            if self.committed.is_some() {
                self.committed = None;
                self.entry = "\u{2212}(ans)".into();
            }
            return;
        }
        if let Some(rest) = self.entry.strip_prefix('\u{2212}') {
            let is_plain = !rest.contains(['+', '\u{2212}', '\u{d7}', '\u{f7}', '(', ' ', '^']);
            let wrapped = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')'));
            self.entry = match (is_plain, wrapped) {
                (true, _) => rest.to_string(),
                (false, Some(inner)) if !inner.contains(['(', ')']) => inner.to_string(),
                _ => format!("\u{2212}({})", self.entry),
            };
        } else if self
            .entry
            .contains(['+', '\u{2212}', '\u{d7}', '\u{f7}', '(', ' ', '^', '%'])
        {
            self.entry = format!("\u{2212}({})", self.entry);
        } else {
            self.entry.insert(0, '\u{2212}');
        }
    }

    fn equals(&mut self, now: u64) {
        if self.entry.trim().is_empty() {
            return;
        }
        let expr = std::mem::take(&mut self.entry);
        let prev_ans = self.ctx.variable("ans").cloned();
        match evaluate(&engine_text(&expr), &self.ctx) {
            Ok(answer) => {
                let shown = self.render(&answer);
                self.history.push(HistoryEntry {
                    expr: expr.clone(),
                    result: shown.text,
                    copy: shown.copy,
                    at: now,
                });
                let _ = self.ctx.set_variable("ans", answer);
                self.committed = Some(Committed { expr, prev_ans });
                self.error = None;
            }
            Err(e) => {
                self.entry = expr;
                self.error = Some(match e.kind {
                    ErrorKind::NotMath => String::new(),
                    _ => e.message,
                })
                .filter(|m| !m.is_empty());
            }
        }
    }

    /// Uses a history entry: its expression becomes the entry.
    pub fn use_expression(&mut self, index: usize) {
        if let Some(e) = self.history.entries().get(index) {
            self.entry = e.expr.clone();
            self.committed = None;
            self.error = None;
            self.refresh();
        }
    }

    /// Uses a history entry: its result is appended to the entry, or becomes it.
    pub fn use_result(&mut self, index: usize) {
        if let Some(e) = self.history.entries().get(index) {
            let text = e.copy.clone();
            self.insert(&text);
            self.refresh();
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    fn render(&self, a: &Answer) -> ResultText {
        let opts = self.options(self.settings.notation.engine());
        let mut text = a.text.clone();
        let mut copy = copy_text(a, &opts);
        if self.settings.exact
            && let Some(exact) = &a.exact
        {
            let with_unit = match &a.unit {
                Some(u) => format!("{exact} {u}"),
                None => exact.clone(),
            };
            text = with_unit.clone();
            copy = with_unit.replace('.', &self.locale.decimal.to_string());
        }
        ResultText {
            text,
            copy,
            approximate: a.approximate,
        }
    }

    /// Works out the display from the entry or the committed expression.
    fn refresh(&mut self) {
        let mut d = Display::default();
        let ans_now = self.ctx.variable("ans").cloned();
        let source = if !self.entry.is_empty() {
            d.expr = self.entry.clone();
            Some((self.entry.clone(), None))
        } else if let Some(c) = &self.committed {
            d.expr = c.expr.clone();
            Some((c.expr.clone(), Some(c.prev_ans.clone())))
        } else {
            None
        };
        if let Some((expr, repeat)) = source {
            if let Some(prev) = &repeat {
                match prev {
                    Some(p) => {
                        let _ = self.ctx.set_variable("ans", p.clone());
                    }
                    None => {
                        self.ctx.remove_variable("ans");
                    }
                }
            }
            if let Ok(a) = evaluate(&engine_text(&expr), &self.ctx) {
                d.result = Some(self.render(&a));
                d.value = plain_number(&a);
                d.rates_date = a.rates_date.clone();
                d.normal = self.normal_form(&expr, &a);
                if repeat.is_some() {
                    let _ = self.ctx.set_variable("ans", a);
                }
            } else if repeat.is_some()
                && let Some(a) = ans_now.clone()
            {
                let _ = self.ctx.set_variable("ans", a);
            }
        }
        d.error = self.error.clone();
        d.ans = self.ctx.variable("ans").map(|a| a.text.clone());
        self.display = d;
    }

    /// The plain-notation text of a result the chosen notation writes differently.
    fn normal_form(&mut self, expr: &str, a: &Answer) -> Option<String> {
        use crate::settings::NotationChoice;
        if self.settings.notation == NotationChoice::Normal || a.value.is_none() {
            return None;
        }
        let saved = self.options(self.settings.notation.engine());
        self.ctx.set_options(self.options(Notation::Plain));
        let plain = evaluate(&engine_text(expr), &self.ctx).ok().map(|p| p.text);
        self.ctx.set_options(saved);
        plain.filter(|p| *p != a.text)
    }

    /// The text Ctrl+C copies: the result, or nothing while there is none.
    pub fn copy_result(&self) -> Option<String> {
        self.display.result.as_ref().map(|r| r.copy.clone())
    }

    pub fn copy_expression(&self) -> Option<String> {
        (!self.display.expr.is_empty()).then(|| self.display.expr.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Action::*;
    use crate::settings::{AngleChoice, NotationChoice};

    fn calc() -> Calc {
        Calc::new(Settings::default(), Locale::en_us(), History::default())
    }

    fn type_keys(c: &mut Calc, keys: &[&'static str]) {
        for k in keys {
            c.apply(Insert(k), 0);
        }
    }

    fn result(c: &Calc) -> String {
        c.display().result.as_ref().expect("a result").text.clone()
    }

    #[test]
    fn keypad_input_gives_a_live_result_and_equals_commits_it() {
        let mut c = calc();
        type_keys(&mut c, &["1", "2", "+", "3", "\u{d7}", "4"]);
        assert_eq!(c.display().expr, "12+3\u{d7}4");
        assert_eq!(result(&c), "24");
        c.apply(Equals, 100);
        assert_eq!(c.entry(), "");
        assert_eq!(c.display().expr, "12+3\u{d7}4");
        assert_eq!(result(&c), "24");
        assert_eq!(c.history.entries().len(), 1);
        assert_eq!(c.history.entries()[0].result, "24");
        assert_eq!(c.history.entries()[0].at, 100);
        assert_eq!(c.display().ans.as_deref(), Some("24"));
    }

    #[test]
    fn an_operator_after_equals_continues_from_the_answer_and_a_digit_starts_over() {
        let mut c = calc();
        type_keys(&mut c, &["6", "\u{d7}", "7"]);
        c.apply(Equals, 0);
        type_keys(&mut c, &["+", "8"]);
        assert_eq!(c.entry(), "ans+8");
        assert_eq!(result(&c), "50");
        c.apply(Equals, 0);
        assert_eq!(result(&c), "50");
        type_keys(&mut c, &["9"]);
        assert_eq!(c.entry(), "9");
        assert_eq!(result(&c), "9");
    }

    #[test]
    fn typed_text_works_like_a_text_field_and_stars_become_signs() {
        let mut c = calc();
        c.set_entry("2*(3+4)/7");
        assert_eq!(c.entry(), "2\u{d7}(3+4)\u{f7}7");
        assert_eq!(result(&c), "2");
    }

    #[test]
    fn a_typed_operator_after_an_answer_continues_from_it() {
        let mut c = calc();
        c.set_entry("6*7");
        c.apply(Equals, 0);
        c.set_entry("-");
        assert_eq!(c.entry(), "ans\u{2212}");
        c.type_text("2");
        assert_eq!(result(&c), "40");
        c.apply(Equals, 0);
        c.set_entry("9");
        assert_eq!(c.entry(), "9");
    }

    #[test]
    fn an_unfinished_expression_shows_no_result_and_no_error_until_enter() {
        let mut c = calc();
        type_keys(&mut c, &["3", "+"]);
        assert!(c.display().result.is_none());
        assert!(c.display().error.is_none());
        c.apply(Equals, 0);
        assert!(c.display().error.as_deref().unwrap().contains('+'));
        assert_eq!(c.entry(), "3+", "a failed Enter keeps the text to fix");
        assert!(c.history.entries().is_empty());
        type_keys(&mut c, &["4"]);
        assert!(c.display().error.is_none());
        assert_eq!(result(&c), "7");
    }

    #[test]
    fn open_parentheses_are_closed_for_the_result() {
        let mut c = calc();
        type_keys(&mut c, &["sqrt(", "1", "6"]);
        assert_eq!(result(&c), "4");
        c.apply(Equals, 0);
        assert_eq!(c.history.entries()[0].expr, "sqrt(16");
    }

    #[test]
    fn division_by_zero_is_reported_and_not_recorded() {
        let mut c = calc();
        type_keys(&mut c, &["1", "\u{f7}", "0"]);
        c.apply(Equals, 0);
        assert_eq!(c.display().error.as_deref(), Some("division by zero"));
        assert!(c.history.entries().is_empty());
    }

    #[test]
    fn backspace_removes_a_whole_function_name_and_a_spaced_word() {
        let mut c = calc();
        type_keys(&mut c, &["2", "+", "sin("]);
        c.apply(Backspace, 0);
        assert_eq!(c.entry(), "2+");
        let mut c = calc();
        type_keys(&mut c, &["7", " mod "]);
        c.apply(Backspace, 0);
        assert_eq!(c.entry(), "7");
        c.apply(Backspace, 0);
        assert_eq!(c.entry(), "");
        c.apply(Backspace, 0);
        assert_eq!(c.entry(), "");
    }

    #[test]
    fn negate_toggles_a_number_and_wraps_an_expression() {
        let mut c = calc();
        type_keys(&mut c, &["5"]);
        c.apply(Negate, 0);
        assert_eq!(c.entry(), "\u{2212}5");
        assert_eq!(result(&c), "-5");
        c.apply(Negate, 0);
        assert_eq!(c.entry(), "5");
        type_keys(&mut c, &["+", "2"]);
        c.apply(Negate, 0);
        assert_eq!(c.entry(), "\u{2212}(5+2)");
        assert_eq!(result(&c), "-7");
        c.apply(Negate, 0);
        assert_eq!(c.entry(), "5+2");
    }

    #[test]
    fn negate_after_equals_flips_the_answer() {
        let mut c = calc();
        type_keys(&mut c, &["4", "+", "1"]);
        c.apply(Equals, 0);
        c.apply(Negate, 0);
        assert_eq!(result(&c), "-5");
    }

    #[test]
    fn clear_empties_everything_but_the_history() {
        let mut c = calc();
        type_keys(&mut c, &["4", "+", "1"]);
        c.apply(Equals, 0);
        c.apply(Clear, 0);
        assert_eq!(c.display().expr, "");
        assert!(c.display().result.is_none());
        assert_eq!(c.history.entries().len(), 1);
    }

    #[test]
    fn angle_mode_changes_trig() {
        let mut c = calc();
        type_keys(&mut c, &["sin(", "3", "0", ")"]);
        assert_eq!(result(&c), "0.5");
        c.apply(ToggleAngle, 0);
        assert_eq!(c.settings().angle, AngleChoice::Radians);
        assert_eq!(result(&c), "-0.9880316241");
    }

    #[test]
    fn exact_shows_a_fraction_and_approximate_a_decimal() {
        let mut c = calc();
        type_keys(&mut c, &["1", "\u{f7}", "3"]);
        assert_eq!(result(&c), "0.3333333333");
        assert!(c.display().result.as_ref().unwrap().approximate);
        c.update_settings(|s| s.exact = true);
        assert_eq!(result(&c), "1/3");
        assert_eq!(c.copy_result().as_deref(), Some("1/3"));
    }

    #[test]
    fn scientific_notation_shows_the_plain_number_below() {
        let mut c = calc();
        c.update_settings(|s| {
            s.notation = NotationChoice::Scientific;
            s.digits = 8;
        });
        c.set_entry("6.674e-11\u{d7}5.972e24");
        assert_eq!(result(&c), "3.9857128e14");
        assert_eq!(c.display().normal.as_deref(), Some("398,571,280,000,000"));
        assert_eq!(c.copy_result().as_deref(), Some("3.9857128e14"));
    }

    #[test]
    fn a_minus_sign_after_an_exponent_mark_is_read_as_part_of_the_number() {
        let mut c = calc();
        c.set_entry("2e\u{2212}3\u{d7}1000");
        assert_eq!(result(&c), "2");
    }

    #[test]
    fn changing_the_notation_of_a_committed_expression_keeps_its_ans() {
        let mut c = calc();
        c.set_entry("10");
        c.apply(Equals, 0);
        type_keys(&mut c, &["\u{d7}", "5"]);
        c.apply(Equals, 0);
        assert_eq!(result(&c), "50");
        c.update_settings(|s| s.notation = NotationChoice::Engineering);
        assert_eq!(c.display().expr, "ans\u{d7}5");
        assert_eq!(result(&c), "50e0");
        assert_eq!(c.display().ans.as_deref(), Some("50e0"));
    }

    #[test]
    fn using_a_history_entry_fills_the_entry() {
        let mut c = calc();
        c.set_entry("15% of 84");
        c.apply(Equals, 0);
        c.apply(Clear, 0);
        c.use_expression(0);
        assert_eq!(c.entry(), "15% of 84");
        c.apply(Clear, 0);
        c.use_result(0);
        assert_eq!(c.entry(), "12.6");
        type_keys(&mut c, &["+", "1"]);
        assert_eq!(result(&c), "13.6");
    }

    #[test]
    fn exponents_read_as_powers_of_ten() {
        assert_eq!(
            pretty_exponent("3.9857128e14"),
            "3.9857128 \u{d7} 10\u{b9}\u{2074}"
        );
        assert_eq!(pretty_exponent("1.5e-7"), "1.5 \u{d7} 10\u{207b}\u{2077}");
        assert_eq!(pretty_exponent("12"), "12");
        assert_eq!(pretty_exponent("e"), "e");
        assert_eq!(pretty_exponent("2e"), "2e");
        assert_eq!(pretty_exponent("1e5 km"), "1e5 km");
    }

    #[test]
    fn copy_gives_the_result_and_the_expression() {
        let mut c = calc();
        assert_eq!(c.copy_result(), None);
        c.set_entry("1000\u{d7}1000");
        assert_eq!(c.display().result.as_ref().unwrap().text, "1,000,000");
        assert_eq!(c.copy_result().as_deref(), Some("1000000"));
        assert_eq!(c.copy_expression().as_deref(), Some("1000\u{d7}1000"));
    }

    #[test]
    fn the_angle_key_cycles_through_degrees_radians_and_gradians() {
        let mut c = calc();
        let mut seen = vec![c.settings().angle];
        for _ in 0..3 {
            c.apply(ToggleAngle, 0);
            seen.push(c.settings().angle);
        }
        assert_eq!(
            seen,
            vec![
                AngleChoice::Degrees,
                AngleChoice::Radians,
                AngleChoice::Gradians,
                AngleChoice::Degrees
            ]
        );
    }

    #[test]
    fn gradians_read_a_right_angle_as_one_hundred() {
        let mut c = calc();
        c.update_settings(|s| s.angle = AngleChoice::Gradians);
        type_keys(&mut c, &["sin(", "1", "0", "0"]);
        assert_eq!(result(&c), "1");
    }

    fn press_label(c: &mut Calc, label: &str) {
        let pad = crate::keys::scientific(false, AngleChoice::Radians, '.');
        let key = pad.iter().flatten().find(|k| k.label == label).unwrap();
        c.apply(key.action, 0);
    }

    #[test]
    fn the_e_key_after_a_number_multiplies_and_the_ee_key_makes_an_exponent() {
        let mut c = calc();
        press_label(&mut c, "2");
        press_label(&mut c, "e");
        press_label(&mut c, "\u{2212}");
        press_label(&mut c, "3");
        assert_eq!(c.entry(), "2\u{d7}e\u{2212}3");
        // 2 * 2.718281828459 - 3 = 2.43656365692, shown to ten digits
        assert_eq!(result(&c), "2.436563657");

        c.apply(Clear, 0);
        press_label(&mut c, "2");
        press_label(&mut c, "EE");
        press_label(&mut c, "\u{2212}");
        press_label(&mut c, "3");
        assert_eq!(c.entry(), "2e\u{2212}3");
        assert_eq!(result(&c), "0.002");
    }

    #[test]
    fn the_e_key_alone_or_after_an_operator_is_just_e() {
        let mut c = calc();
        press_label(&mut c, "e");
        assert_eq!(c.entry(), "e");
        c.apply(Clear, 0);
        press_label(&mut c, "(");
        press_label(&mut c, "e");
        assert_eq!(c.entry(), "(e");
        press_label(&mut c, ")");
        press_label(&mut c, "e");
        assert_eq!(c.entry(), "(e)\u{d7}e");
    }

    fn german() -> Calc {
        Calc::new(Settings::default(), Locale::de_de(), History::default())
    }

    fn press_pad(c: &mut Calc, labels: &[&str]) {
        let pad = crate::keys::basic(c.locale.decimal);
        for l in labels {
            let key = pad.iter().flatten().find(|k| k.label == *l).unwrap();
            c.apply(key.action, 0);
        }
    }

    #[test]
    fn the_decimal_key_writes_the_locales_mark() {
        let mut c = calc();
        press_pad(&mut c, &["2", ".", "5"]);
        assert_eq!(c.entry(), "2.5");
        let mut g = german();
        press_pad(&mut g, &[",", "5"]);
        assert_eq!(g.entry(), ",5");
        assert!(
            crate::keys::basic(',')
                .iter()
                .flatten()
                .all(|k| k.label != ".")
        );
    }

    // The next three need an engine that reads input in the locale.
    #[test]
    fn german_keys_give_a_german_result_and_copy() {
        let mut c = german();
        press_pad(&mut c, &["1", ",", "5", "+", "1"]);
        assert_eq!(result(&c), "2,5");
        assert_eq!(c.copy_result().as_deref(), Some("2,5"));
    }

    #[test]
    fn german_memory_recalls_with_the_comma() {
        let mut c = german();
        press_pad(&mut c, &["2", ",", "5"]);
        c.apply(MemoryAdd, 0);
        c.apply(Clear, 0);
        c.apply(MemoryRecall, 0);
        assert_eq!(c.entry(), "2,5");
    }

    #[test]
    fn a_german_thousand_is_read_as_a_thousand_and_copied_without_grouping() {
        let mut c = german();
        c.type_text("1.000+1,5");
        assert_eq!(result(&c), "1.001,5");
        assert_eq!(c.copy_result().as_deref(), Some("1001,5"));
    }

    #[test]
    fn memory_adds_subtracts_recalls_and_clears() {
        let mut c = calc();
        type_keys(&mut c, &["1", "2", "+", "3"]);
        c.apply(MemoryAdd, 0);
        assert_eq!(c.settings().memory, Some(15.0));
        c.apply(Clear, 0);
        type_keys(&mut c, &["4"]);
        c.apply(MemorySubtract, 0);
        assert_eq!(c.settings().memory, Some(11.0));
        c.apply(Clear, 0);
        c.apply(MemoryRecall, 0);
        assert_eq!(c.entry(), "11");
        type_keys(&mut c, &["\u{d7}", "2"]);
        assert_eq!(result(&c), "22");
        c.apply(MemoryClear, 0);
        assert_eq!(c.settings().memory, None);
    }

    #[test]
    fn memory_stores_a_percentage_as_its_fraction() {
        let mut c = calc();
        c.type_text("10%");
        c.apply(MemoryAdd, 0);
        assert_eq!(c.settings().memory, Some(0.1));
        c.apply(Clear, 0);
        c.apply(MemoryRecall, 0);
        assert_eq!(c.entry(), "0.1");
    }

    #[test]
    fn memory_refuses_a_quantity_with_a_unit() {
        let mut c = calc();
        c.type_text("5 km");
        assert_eq!(result(&c), "5 km");
        c.apply(MemoryAdd, 0);
        assert_eq!(c.settings().memory, None);
    }

    #[test]
    fn memory_recalls_fifteen_digits_not_the_digits_shown() {
        let mut c = calc();
        c.type_text("1\u{f7}3");
        c.apply(MemoryAdd, 0);
        c.apply(Clear, 0);
        c.apply(MemoryRecall, 0);
        type_keys(&mut c, &["\u{d7}", "3"]);
        assert_eq!(c.entry(), "0.333333333333333\u{d7}3");
        // Cut to the ten shown digits, three of them would give 0.9999999999.
        assert_eq!(result(&c), "0.999999999999999");
    }

    #[test]
    fn memory_keys_do_nothing_without_a_result() {
        let mut c = calc();
        c.apply(MemoryAdd, 0);
        assert_eq!(c.settings().memory, None);
        c.apply(MemoryRecall, 0);
        assert_eq!(c.entry(), "");
    }

    #[test]
    fn recalled_memory_is_written_without_float_noise() {
        let mut c = calc();
        type_keys(&mut c, &["0", ".", "1", "+", "0", ".", "2"]);
        c.apply(MemoryAdd, 0);
        c.apply(Clear, 0);
        c.apply(MemoryRecall, 0);
        assert_eq!(c.entry(), "0.3");
    }

    #[test]
    fn currency_converts_with_the_given_rates() {
        let mut c = calc();
        c.set_entry("\u{20ac}100 in JPY");
        assert!(c.display().result.is_none());
        c.set_rates(Rates::from_pairs("2026-12-18", &[("JPY", 150.0)]));
        assert_eq!(result(&c), "15,000 JPY");
    }
}
