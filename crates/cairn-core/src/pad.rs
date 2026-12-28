//! A notepad sheet: the text, a result for each line, and how each line's text is colored.

use crate::dates;
use std::ops::Range;

use calc_engine::{Context, LineKind, LineResult, Locale, Notepad, Options, Rates};

use crate::marks;
use crate::settings::Settings;

/// How a stretch of a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanKind {
    Normal,
    /// Words around the math, which the engine ignored.
    Dim,
    /// A name the sheet defines, or a reference such as `sum` or `line 5`.
    Name,
    Heading,
    Comment,
}

/// One line of the sheet as the window draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: LineKind,
    /// The result shown at the right.
    pub result: Option<String>,
    /// The result as the clipboard gets it.
    pub copy: Option<String>,
    /// What went wrong, shown when the line is clicked.
    pub error: Option<String>,
    pub is_total: bool,
    /// The line was meant to be worked out and was not.
    pub failed: bool,
    /// On a total: how many lines it would add failed.
    pub left_out: usize,
    /// On a total: the lines it would add that are only a percentage.
    pub without: Vec<String>,
    /// The date of the rates a currency conversion on the line used.
    pub rates_date: Option<String>,
    /// Byte ranges covering the whole line, in order.
    pub spans: Vec<(Range<usize>, SpanKind)>,
}

pub struct Sheet {
    pad: Notepad,
    options: Options,
    rates: Option<Rates>,
    rows: Vec<Row>,
    version: u64,
    /// Whether a date answer is written "December 25" rather than "25 December".
    month_first: bool,
}

fn context(settings: &Settings, locale: &Locale, rates: Option<&Rates>) -> (Context, Options) {
    let options = Options {
        angle: settings.angle.engine(),
        notation: settings.notation.engine(),
        digits: settings.digits,
        locale: locale.clone(),
        ..Options::default()
    };
    let mut ctx = Context::with_options(options.clone());
    if let Some(r) = rates {
        ctx.set_rates(r.clone());
    }
    (ctx, options)
}

const REFERENCE_WORDS: [&str; 6] = ["above", "prev", "ans", "sum", "subtotal", "total"];

impl Sheet {
    pub fn new(settings: &Settings, locale: &Locale) -> Sheet {
        let (ctx, options) = context(settings, locale, None);
        let mut s = Sheet {
            pad: Notepad::new(ctx),
            options,
            rates: None,
            rows: Vec::new(),
            version: 0,
            month_first: false,
        };
        s.set_text("");
        s
    }

    pub fn set_month_first(&mut self, month_first: bool) {
        self.month_first = month_first;
        self.rebuild();
    }

    pub fn text(&self) -> String {
        self.pad.text()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Changes whenever the rows do.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Replaces the text. Returns how many lines the engine evaluated again.
    pub fn set_text(&mut self, text: &str) -> usize {
        let n = self.pad.set_text(text);
        self.rebuild();
        n
    }

    /// Applies new options (angle, notation, digits) and evaluates every line again.
    pub fn set_settings(&mut self, settings: &Settings, locale: &Locale) {
        let (ctx, options) = context(settings, locale, self.rates.as_ref());
        self.options = options;
        self.pad.set_context(ctx);
        self.rebuild();
    }

    /// Uses these currency rates, and evaluates every line again.
    pub fn set_rates(&mut self, rates: Option<Rates>, settings: &Settings, locale: &Locale) {
        self.rates = rates;
        self.set_settings(settings, locale);
    }

    /// Lines evaluated since the sheet was created.
    pub fn evaluations(&self) -> usize {
        self.pad.evaluations()
    }

    /// The sum of the numeric lines, as text, when there is one.
    pub fn total(&self) -> Option<String> {
        self.pad.total().and_then(|t| t.ok()).map(|a| a.text)
    }

    fn rebuild(&mut self) {
        let mut names: Vec<String> = Vec::new();
        let mut rows = Vec::with_capacity(self.pad.lines().len());
        let decimal = self.options.locale.decimal;
        let lines: Vec<&LineResult> = self.pad.lines().collect();
        let defined: Vec<String> = lines.iter().filter_map(|l| l.name.clone()).collect();
        let failed: Vec<bool> = lines
            .iter()
            .map(|l| l.kind == LineKind::Error && marks::meant_as_a_sum(&l.text, &defined, decimal))
            .collect();
        for (i, line) in lines.iter().copied().enumerate() {
            let spans = spans(
                &line.text,
                line.kind,
                line.math_span.clone(),
                line.name.as_deref(),
                &names,
            );
            if let Some(n) = &line.name
                && !names.contains(n)
            {
                names.push(n.clone());
            }
            let (left_out, without) = if line.is_total {
                marks::left_out(&lines, i, &failed)
            } else {
                Default::default()
            };
            let money_total = line.is_total && marks::adds_money(&lines, i, decimal);
            let shown = |text: String| {
                let money = if money_total {
                    marks::total_as_money(&text, decimal)
                } else {
                    marks::as_money(&line.text, &text, decimal)
                };
                dates::answer(&money.unwrap_or(text), self.month_first)
            };
            rows.push(Row {
                kind: line.kind,
                result: line.answer.as_ref().map(|a| shown(a.text.clone())),
                copy: line
                    .answer
                    .as_ref()
                    .map(|a| shown(crate::calc::copy_text(a, &self.options))),
                failed: failed[i],
                left_out,
                without,
                error: line.error.as_ref().map(|e| e.message.clone()),
                is_total: line.is_total,
                rates_date: line.answer.as_ref().and_then(|a| a.rates_date.clone()),
                spans,
            });
        }
        self.rows = rows;
        self.version += 1;
    }
}

/// Colors for one line. `names` are the names defined on the lines above; `own` is the name this line defines.
pub fn spans(
    text: &str,
    kind: LineKind,
    math: Option<Range<usize>>,
    own: Option<&str>,
    names: &[String],
) -> Vec<(Range<usize>, SpanKind)> {
    if text.is_empty() {
        return Vec::new();
    }
    let whole = |k| vec![(0..text.len(), k)];
    match kind {
        LineKind::Blank => return Vec::new(),
        LineKind::Heading => return whole(SpanKind::Heading),
        LineKind::Comment => return whole(SpanKind::Comment),
        LineKind::Text => return whole(SpanKind::Dim),
        _ => {}
    }
    let mut math = math.unwrap_or(0..text.len());
    if kind == LineKind::Assignment {
        // The name and the equals sign belong to the math.
        math.start = 0;
    }
    let mut kinds: Vec<SpanKind> = (0..text.len())
        .map(|i| {
            if math.contains(&i) {
                SpanKind::Normal
            } else {
                SpanKind::Dim
            }
        })
        .collect();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let defining = own == Some(word) && text[i..].trim_start().starts_with('=');
            let used = math.contains(&start)
                && (names.iter().any(|n| n == word) || REFERENCE_WORDS.contains(&word));
            let line_ref = math.contains(&start) && word == "line" && {
                let rest = text[i..].trim_start();
                rest.starts_with(|c: char| c.is_ascii_digit())
            };
            if defining || used {
                kinds[start..i].fill(SpanKind::Name);
            } else if line_ref {
                let rest = &text[i..];
                let digits = rest.trim_start().len()
                    - rest
                        .trim_start()
                        .trim_start_matches(|c: char| c.is_ascii_digit())
                        .len();
                let end = i + (rest.len() - rest.trim_start().len()) + digits;
                kinds[start..end].fill(SpanKind::Name);
                i = end;
            }
        } else {
            i += 1;
        }
    }
    let mut out: Vec<(Range<usize>, SpanKind)> = Vec::new();
    for (i, k) in kinds.into_iter().enumerate() {
        match out.last_mut() {
            Some((r, last)) if *last == k => r.end = i + 1,
            _ => out.push((i..i + 1, k)),
        }
    }
    // Byte ranges must not split a character: widen each run to the next boundary.
    let mut fixed: Vec<(Range<usize>, SpanKind)> = Vec::new();
    for (r, k) in out {
        let start = fixed.last().map_or(0, |(p, _)| p.end).max(r.start);
        let mut end = r.end.max(start);
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        if start < end {
            fixed.push((start..end, k));
        }
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(text: &str) -> Sheet {
        let mut s = Sheet::new(&Settings::default(), &Locale::en_us());
        s.set_text(text);
        s
    }

    #[test]
    fn a_date_line_follows_the_desktops_order() {
        let mut s = Sheet::new(&Settings::default(), &Locale::en_us());
        s.set_text("2026-12-24 + 1 week");
        s.set_month_first(true);
        assert_eq!(
            s.rows()[0].result.as_deref(),
            Some("Thursday, December 31, 2026")
        );
        assert_eq!(
            s.rows()[0].copy.as_deref(),
            Some("Thursday, December 31, 2026")
        );
    }

    #[test]
    fn a_line_copies_with_the_locales_decimal_mark() {
        let mut s = Sheet::new(&Settings::default(), &Locale::de_de());
        s.set_text("1,5 + 1");
        assert_eq!(s.rows()[0].result.as_deref(), Some("2,5"));
        assert_eq!(s.rows()[0].copy.as_deref(), Some("2,5"));
    }

    fn results(s: &Sheet) -> Vec<Option<String>> {
        s.rows().iter().map(|r| r.result.clone()).collect()
    }

    fn some(v: &[&str]) -> Vec<Option<String>> {
        v.iter()
            .map(|s| (!s.is_empty()).then(|| s.to_string()))
            .collect()
    }

    #[test]
    fn each_line_has_a_result_and_names_and_references_carry_through() {
        let s = sheet("# Budget\nrent = 1200\nfood 300 + 150\nsum\nrent * 12\n\n// note");
        assert_eq!(
            results(&s),
            some(&["", "1,200", "450", "1,650", "14,400", "", ""])
        );
        assert_eq!(s.rows()[0].kind, LineKind::Heading);
        assert!(s.rows()[3].is_total);
        assert_eq!(s.rows()[6].kind, LineKind::Comment);
    }

    #[test]
    fn spans_cover_non_ascii_text_on_character_boundaries() {
        let s = sheet("café \u{20ac}5 + 3");
        let row = &s.rows()[0];
        let text = "café \u{20ac}5 + 3";
        let mut at = 0;
        for (r, _) in &row.spans {
            assert_eq!(r.start, at);
            assert!(text.is_char_boundary(r.start) && text.is_char_boundary(r.end));
            at = r.end;
        }
        assert_eq!(at, text.len());
    }

    #[test]
    fn an_unreadable_line_has_no_result_and_a_failed_one_says_why() {
        let s = sheet("ask about the permit\n1 / 0");
        assert_eq!(s.rows()[0].result, None);
        assert_eq!(s.rows()[0].error, None);
        assert_eq!(s.rows()[1].result, None);
        assert_eq!(s.rows()[1].error.as_deref(), Some("Can't divide by zero"));
    }

    fn marks(s: &Sheet) -> Vec<bool> {
        s.rows().iter().map(|r| r.failed).collect()
    }

    #[test]
    fn a_failed_sum_is_marked_and_a_note_is_not() {
        let s = sheet(
            "rent = 5\nhotel 3 nights 120\n5 kg + 3 m\n5 mi to kmm\nrent + gas\nask about the permit\nroom 12 is free\n1 / 0",
        );
        assert_eq!(
            marks(&s),
            [false, true, true, true, false, false, false, true]
        );
        assert!(sheet("rent = 5\nrent 4").rows()[1].failed);
    }

    #[test]
    fn a_total_says_what_it_leaves_out() {
        let s = sheet("flight 420\nhotel 3 nights 120\nfood 50\ntotal\n\ndinner 80\n18%\nsum");
        let total = &s.rows()[3];
        assert_eq!((total.result.as_deref(), total.left_out), (Some("470"), 1));
        assert!(total.without.is_empty());
        let block = &s.rows()[7];
        assert_eq!((block.result.as_deref(), block.left_out), (Some("94.4"), 0));
        assert!(block.without.is_empty());
        let s = sheet("tip 20%\ndinner 80\ntax rate 7%\ntip 18%\ntotal");
        let total = &s.rows()[4];
        assert_eq!(total.result.as_deref(), Some("94.4"));
        assert_eq!(total.without, ["20%", "7%"]);
    }

    #[test]
    fn money_typed_with_two_decimals_keeps_two() {
        let s = sheet("Dinner 86.60\n86.60 + 18%\ntaxi 12\ntotal");
        assert_eq!(results(&s), some(&["86.60", "102.19", "12", "200.79"]));
        assert_eq!(s.rows()[1].copy.as_deref(), Some("102.19"));
        let other = sheet("0.05 * 0.05\n1.25 / 3.00\n2.5 + 2.50\n3 * 12.50\n999.99 + 0.01");
        assert_eq!(
            results(&other),
            some(&["0.0025", "0.4166666667", "5", "37.50", "1,000.00"])
        );
    }

    #[test]
    fn changing_a_name_updates_the_lines_that_use_it() {
        let mut s = sheet("x = 2\nx * 10");
        s.set_text("x = 3\nx * 10");
        assert_eq!(s.rows()[1].result.as_deref(), Some("30"));
    }

    #[test]
    fn new_settings_evaluate_every_line_again() {
        let mut s = sheet("sin(30)");
        assert_eq!(s.rows()[0].result.as_deref(), Some("0.5"));
        let settings = Settings {
            angle: crate::AngleChoice::Radians,
            ..Settings::default()
        };
        s.set_settings(&settings, &Locale::en_us());
        assert_eq!(s.rows()[0].result.as_deref(), Some("-0.9880316241"));
    }

    fn fixture_rates() -> Rates {
        Rates::from_pairs("2026-12-18", &[("USD", 1.25), ("JPY", 150.0)])
    }

    #[test]
    fn a_conversion_has_no_answer_until_rates_arrive_and_then_uses_them() {
        let mut s = sheet("\u{20ac}1,200 in USD");
        assert_eq!(s.rows()[0].result, None);
        assert!(s.rows()[0].error.is_some());
        s.set_rates(
            Some(fixture_rates()),
            &Settings::default(),
            &Locale::en_us(),
        );
        assert_eq!(s.rows()[0].result.as_deref(), Some("1,500 USD"));
        // A later settings change keeps the rates.
        let more = Settings {
            digits: 6,
            ..Settings::default()
        };
        s.set_settings(&more, &Locale::en_us());
        assert_eq!(s.rows()[0].result.as_deref(), Some("1,500 USD"));
    }
}
