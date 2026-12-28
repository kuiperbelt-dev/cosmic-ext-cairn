//! Dates written in the order the desktop writes them: "December 25, 2026" or "25 December 2026". The words
//! are English, as the rest of the app is.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Whether a numeric date format (`%m/%d/%Y`, `%d.%m.%Y`) puts the month before the day.
pub fn month_first(d_fmt: &str) -> bool {
    let at = |codes: &[&str]| codes.iter().filter_map(|c| d_fmt.find(c)).min();
    let month = at(&["%m", "%-m", "%b", "%B", "%D", "%F"]);
    let day = at(&["%d", "%-d", "%e"]);
    month.is_some_and(|m| day.is_none_or(|d| m < d))
}

/// "June 15, 2026" or "15 June 2026". `month` is 1 to 12.
pub fn written(year: i32, month: u32, day: u32, month_first: bool) -> String {
    let name = MONTHS[(month.clamp(1, 12) - 1) as usize];
    if month_first {
        format!("{name} {day}, {year}")
    } else {
        format!("{day} {name} {year}")
    }
}

/// The engine's date answer ("Friday, 25 December 2026") in the desktop's order. Other text stays as it is.
pub fn answer(text: &str, month_first: bool) -> String {
    let parsed = || {
        let (weekday, rest) = text.split_once(", ")?;
        let mut parts = rest.split(' ');
        let day: u32 = parts.next()?.parse().ok()?;
        let name = parts.next()?;
        let month = MONTHS.iter().position(|m| *m == name)? as u32 + 1;
        let year: i32 = parts.next()?.parse().ok()?;
        (weekday.ends_with("day") && parts.next().is_none())
            .then(|| format!("{weekday}, {}", written(year, month, day, month_first)))
    };
    parsed().unwrap_or_else(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numeric_format_says_which_comes_first() {
        for (d_fmt, first) in [
            ("%m/%d/%Y", true),
            ("%m/%d/%y", true),
            ("%F", true),
            ("%Y-%m-%d", true),
            ("%d/%m/%y", false),
            ("%d.%m.%Y", false),
            ("", false),
        ] {
            assert_eq!(month_first(d_fmt), first, "{d_fmt}");
        }
    }

    #[test]
    fn a_date_answer_is_written_in_that_order() {
        let text = "Friday, 25 December 2026";
        assert_eq!(answer(text, true), "Friday, December 25, 2026");
        assert_eq!(answer(text, false), text);
        for other in ["152.4 cm", "1, 2, 3", "Friday, 25 Smarch 2026"] {
            assert_eq!(answer(other, true), other);
        }
    }
}
