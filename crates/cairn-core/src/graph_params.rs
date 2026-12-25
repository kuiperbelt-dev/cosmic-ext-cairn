//! The parameters of a function: every letter other than x that nothing defines gets a slider's worth of state.

use serde::{Deserialize, Serialize};

/// A named number a slider drives: `a` in `a*sin(x)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Param {
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Default for Param {
    fn default() -> Self {
        Param {
            name: String::new(),
            value: 1.0,
            min: -10.0,
            max: 10.0,
            step: 0.1,
        }
    }
}

impl Param {
    pub fn new(name: &str) -> Param {
        Param {
            name: name.to_string(),
            ..Param::default()
        }
    }

    /// Sets the value, held inside the range. A number that is not finite is ignored.
    pub fn set_value(&mut self, value: f64) {
        if value.is_finite() {
            self.value = value.clamp(self.min, self.max);
        }
    }

    /// Sets the range when `min` is below `max`; the value stays inside it. Returns whether it was taken.
    pub fn set_range(&mut self, min: f64, max: f64) -> bool {
        let ok = min.is_finite() && max.is_finite() && min < max;
        if ok {
            self.min = min;
            self.max = max;
            self.value = self.value.clamp(min, max);
        }
        ok
    }

    /// Sets the step when it is above zero. Returns whether it was taken.
    pub fn set_step(&mut self, step: f64) -> bool {
        let ok = step.is_finite() && step > 0.0;
        if ok {
            self.step = step;
        }
        ok
    }

    /// Whether a file's numbers can be used as they are.
    pub(crate) fn is_sane(&self) -> bool {
        self.value.is_finite()
            && self.min.is_finite()
            && self.max.is_finite()
            && self.min < self.max
            && self.step.is_finite()
            && self.step > 0.0
    }
}

/// Makes `params` match `names`, in that order: a name already there keeps its settings, a new one gets the
/// defaults, one no longer used goes.
pub fn sync(params: &mut Vec<Param>, names: &[String]) {
    let mut old = std::mem::take(params);
    *params = names
        .iter()
        .map(|n| match old.iter().position(|p| &p.name == n) {
            Some(i) => old.swap_remove(i),
            None => Param::new(n),
        })
        .collect();
}

/// A number as typed into a field: `.` or `,` as the decimal mark, nothing else but sign and digits and exponent.
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A number for a field or a readout: seven significant digits, no trailing zeros.
pub fn number_text(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return if value == 0.0 { "0".into() } else { "-".into() };
    }
    if value.abs() >= 1e9 || value.abs() < 1e-6 {
        return format!("{value:e}");
    }
    let digits = (6.0 - value.abs().log10().floor()).clamp(0.0, 14.0) as usize;
    let s = format!("{value:.digits$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_new_parameter_starts_at_one_between_minus_ten_and_ten() {
        let mut p = Vec::new();
        sync(&mut p, &names(&["a", "b"]));
        assert_eq!(p.len(), 2);
        assert_eq!(
            (
                p[1].name.as_str(),
                p[1].value,
                p[1].min,
                p[1].max,
                p[1].step
            ),
            ("b", 1.0, -10.0, 10.0, 0.1)
        );
    }

    #[test]
    fn syncing_keeps_the_settings_of_names_that_stay_and_drops_the_rest() {
        let mut p = vec![Param::new("a"), Param::new("b")];
        p[0].set_value(3.0);
        assert!(p[0].set_range(0.0, 5.0));
        sync(&mut p, &names(&["c", "a"]));
        assert_eq!(
            p.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["c", "a"]
        );
        assert_eq!((p[1].value, p[1].min, p[1].max), (3.0, 0.0, 5.0));
        assert_eq!(p[0].value, 1.0);
    }

    #[test]
    fn a_value_stays_inside_the_range() {
        let mut p = Param::new("a");
        p.set_value(99.0);
        assert_eq!(p.value, 10.0);
        p.set_value(-99.0);
        assert_eq!(p.value, -10.0);
        p.set_value(f64::NAN);
        assert_eq!(p.value, -10.0);
    }

    #[test]
    fn narrowing_the_range_pulls_the_value_in_and_a_backwards_range_is_refused() {
        let mut p = Param::new("a");
        p.set_value(8.0);
        assert!(p.set_range(0.0, 5.0));
        assert_eq!(p.value, 5.0);
        assert!(!p.set_range(5.0, 5.0));
        assert!(!p.set_range(6.0, 2.0));
        assert!(!p.set_range(f64::NAN, 2.0));
        assert_eq!((p.min, p.max), (0.0, 5.0));
    }

    #[test]
    fn a_step_must_be_above_zero() {
        let mut p = Param::new("a");
        assert!(!p.set_step(0.0));
        assert!(!p.set_step(-1.0));
        assert!(p.set_step(0.25));
        assert_eq!(p.step, 0.25);
    }

    #[test]
    fn typed_numbers_take_either_decimal_mark_and_nothing_else() {
        assert_eq!(parse_number(" 2.5 "), Some(2.5));
        assert_eq!(parse_number("2,5"), Some(2.5));
        assert_eq!(parse_number("-1e3"), Some(-1000.0));
        assert_eq!(parse_number("-"), None);
        assert_eq!(parse_number("1+1"), None);
        assert_eq!(parse_number("inf"), None);
        assert_eq!(parse_number(""), None);
    }

    #[test]
    fn numbers_are_written_without_trailing_zeros() {
        assert_eq!(number_text(0.0), "0");
        assert_eq!(number_text(2.0), "2");
        assert_eq!(number_text(0.1), "0.1");
        assert_eq!(number_text(-12.5), "-12.5");
        // Float noise from stepping a slider is not shown.
        assert_eq!(number_text(0.1 + 0.2), "0.3");
        assert_eq!(number_text(1234.5678912), "1234.568");
        assert_eq!(number_text(-0.0000123), "-0.0000123");
        assert_eq!(number_text(2e-9), "2e-9");
        assert_eq!(number_text(f64::NAN), "-");
    }
}
