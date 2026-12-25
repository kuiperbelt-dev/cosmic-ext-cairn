//! How a result is written where its full form does not fit, and how wide the notepad's results are.

/// "Tuesday, 23 February 2027" as "Tue, 23 Feb 2027", in the engine's own order. None for any other text.
pub fn short_date(text: &str) -> Option<String> {
    let (weekday, rest) = text.split_once(", ")?;
    let mut parts = rest.split(' ');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    (parts.next().is_none() && weekday.ends_with("day") && digits(day) && digits(year)).then(
        || {
            Some(format!(
                "{}, {day} {} {year}",
                weekday.get(..3)?,
                month.get(..3)?
            ))
        },
    )?
}

/// The longest whole part that is never written in scientific form, and the figures that form has.
const PLAIN_DIGITS: usize = 12;
const FIGURES: usize = 10;

/// A number with more than twelve digits before the point in the engine's scientific form ("1.219329969e23"),
/// with its unit. `decimal` and `group` are the separators it was written with. None for any other text.
pub fn compact_number(text: &str, decimal: char, group: Option<char>) -> Option<String> {
    let (number, unit) = text
        .split_once(' ')
        .map_or((text, None), |(n, u)| (n, Some(u)));
    // A space that groups digits also ends the number for `split_once`, so such a number stays as it is.
    let (sign, number) = match number.strip_prefix('-') {
        Some(n) => ("-", n),
        None => ("", number),
    };
    let (whole, fraction) = number.split_once(decimal).unwrap_or((number, ""));
    let whole: String = whole.chars().filter(|c| Some(*c) != group).collect();
    if whole.len() <= PLAIN_DIGITS
        || !whole
            .chars()
            .chain(fraction.chars())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let mut digits: Vec<u8> = whole
        .bytes()
        .chain(fraction.bytes())
        .map(|b| b - b'0')
        .collect();
    let mut exponent = whole.len() - 1;
    let round_up = digits.get(FIGURES).is_some_and(|d| *d >= 5);
    digits.truncate(FIGURES);
    if round_up {
        match digits.iter().rposition(|d| *d < 9) {
            Some(at) => {
                digits[at] += 1;
                digits.truncate(at + 1);
            }
            None => {
                digits = vec![1];
                exponent += 1;
            }
        }
    }
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    let mut out = format!("{sign}{}", digits[0]);
    if digits.len() > 1 {
        out.push(decimal);
        out.extend(digits[1..].iter().map(|d| char::from(b'0' + d)));
    }
    out.push_str(&format!("e{exponent}"));
    if let Some(u) = unit {
        out.push(' ');
        out.push_str(u);
    }
    Some(out)
}

/// Which form of a notepad result is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Full,
    ShortDate,
    Compact,
}

/// The widths of a notepad result's forms; a form it does not have is None.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    pub full: f32,
    pub short_date: Option<f32>,
    pub compact: Option<f32>,
}

/// The share of the sheet's width the results have when they fit in it.
pub const RESULT_SHARE: f32 = 0.4;
/// The least width the text keeps beside a long result.
pub const MIN_TEXT_W: f32 = 96.0;

/// The width of the results column in `width` shared with the text, and the form of each result.
pub fn result_column(width: f32, results: &[Widths]) -> (f32, Vec<Form>) {
    let share = width * RESULT_SHARE;
    let most = (width - MIN_TEXT_W).max(share);
    let mut column = share;
    // One long date shortens them all, so a sheet's dates read alike.
    let shorten = results
        .iter()
        .any(|r| r.short_date.is_some() && r.full > share);
    let forms = results
        .iter()
        .map(|r| {
            let (form, w) = match (r.short_date, r.compact) {
                (Some(short), _) if shorten => (Form::ShortDate, short),
                (_, Some(compact)) if r.full > most => (Form::Compact, compact),
                _ => (Form::Full, r.full),
            };
            column = column.max(w);
            form
        })
        .collect();
    (column.min(most), forms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_date_shortens_and_keeps_its_year() {
        assert_eq!(
            short_date("Tuesday, 23 February 2027").as_deref(),
            Some("Tue, 23 Feb 2027")
        );
        assert_eq!(
            short_date("Saturday, 1 May 2027").as_deref(),
            Some("Sat, 1 May 2027")
        );
        assert_eq!(short_date("1,234,567"), None);
        assert_eq!(short_date("5 weeks"), None);
    }

    #[test]
    fn a_huge_number_has_a_scientific_form_in_its_separators() {
        assert_eq!(
            compact_number("121,932,996,910,528,606,905,812", '.', Some(',')).as_deref(),
            Some("1.219329969e23")
        );
        assert_eq!(
            compact_number("-2.000.000.000.000,5 km", ',', Some('.')).as_deref(),
            Some("-2e12 km")
        );
        // Rounding carries into a new digit.
        assert_eq!(
            compact_number("9999999999999", '.', None).as_deref(),
            Some("1e13")
        );
        assert_eq!(compact_number("999,999,999,999", '.', Some(',')), None);
        assert_eq!(
            compact_number("Tuesday, 23 February 2027", '.', Some(',')),
            None
        );
    }

    fn w(full: f32, short_date: Option<f32>, compact: Option<f32>) -> Widths {
        Widths {
            full,
            short_date,
            compact,
        }
    }

    #[test]
    fn short_results_leave_the_column_at_its_share() {
        let (col, forms) =
            result_column(600.0, &[w(40.0, None, None), w(180.0, Some(110.0), None)]);
        assert_eq!(col, 240.0);
        assert_eq!(forms, [Form::Full, Form::Full]);
    }

    #[test]
    fn a_date_shortens_before_the_column_widens() {
        let (col, forms) = result_column(300.0, &[w(180.0, Some(110.0), None)]);
        assert_eq!(forms, [Form::ShortDate]);
        assert_eq!(col, 120.0);
        let (col, forms) = result_column(250.0, &[w(180.0, Some(110.0), None)]);
        assert_eq!(forms, [Form::ShortDate]);
        assert_eq!(col, 110.0);
    }

    #[test]
    fn one_long_date_shortens_every_date() {
        let dates = [w(130.0, Some(90.0), None), w(100.0, Some(80.0), None)];
        let (_, forms) = result_column(300.0, &dates);
        assert_eq!(forms, [Form::ShortDate, Form::ShortDate]);
    }

    #[test]
    fn a_number_widens_the_column_and_is_compacted_only_past_the_text() {
        let number = [w(220.0, None, Some(100.0))];
        assert_eq!(result_column(400.0, &number), (220.0, vec![Form::Full]));
        assert_eq!(result_column(300.0, &number), (120.0, vec![Form::Compact]));
    }

    #[test]
    fn the_text_keeps_its_least_width() {
        let (col, forms) = result_column(283.0, &[w(500.0, None, None)]);
        assert_eq!(col, 187.0);
        assert_eq!(forms, [Form::Full]);
    }
}
