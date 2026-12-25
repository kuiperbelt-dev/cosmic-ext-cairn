//! A notepad sheet: the text, a result for each line, and how each line's text is colored.

use std::ops::Range;

use calc_engine::{Context, LineKind, Locale, Notepad, Options, Rates};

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
        };
        s.set_text("");
        s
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
        for line in self.pad.lines() {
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
            rows.push(Row {
                kind: line.kind,
                result: line.answer.as_ref().map(|a| a.text.clone()),
                copy: line
                    .answer
                    .as_ref()
                    .map(|a| crate::calc::copy_text(a, &self.options)),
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
    fn line_references_and_above_use_earlier_results() {
        let s = sheet("10 + 5\nabove * 2\nline 1 + line 2");
        assert_eq!(results(&s), some(&["15", "30", "45"]));
    }

    #[test]
    fn words_around_math_are_dimmed_and_the_math_is_not() {
        let s = sheet("Dinner 45 + 12");
        assert_eq!(
            s.rows()[0].spans,
            vec![(0..7, SpanKind::Dim), (7..14, SpanKind::Normal)]
        );
        assert_eq!(s.rows()[0].result.as_deref(), Some("57"));
    }

    #[test]
    fn defined_names_and_reference_words_are_marked() {
        let s = sheet("rent = 1200\nrent * 12\nsum");
        assert_eq!(
            s.rows()[0].spans,
            vec![(0..4, SpanKind::Name), (4..11, SpanKind::Normal)]
        );
        assert_eq!(
            s.rows()[1].spans,
            vec![(0..4, SpanKind::Name), (4..9, SpanKind::Normal)]
        );
        assert_eq!(s.rows()[2].spans, vec![(0..3, SpanKind::Name)]);
    }

    #[test]
    fn a_name_is_marked_only_below_its_definition() {
        let s = sheet("rent * 2\nrent = 5\nrent * 2");
        assert_eq!(
            s.rows()[0]
                .spans
                .iter()
                .filter(|(_, k)| *k == SpanKind::Name)
                .count(),
            0
        );
        assert_eq!(s.rows()[2].spans[0].1, SpanKind::Name);
    }

    #[test]
    fn a_line_reference_is_marked_with_its_number() {
        let s = sheet("4\nline 1 / 2");
        let name: Vec<_> = s.rows()[1]
            .spans
            .iter()
            .filter(|(_, k)| *k == SpanKind::Name)
            .collect();
        assert_eq!(name, vec![&(0..6, SpanKind::Name)]);
        assert_eq!(s.rows()[1].result.as_deref(), Some("2"));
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
        assert_eq!(s.rows()[1].error.as_deref(), Some("division by zero"));
    }

    #[test]
    fn editing_one_line_evaluates_only_what_depends_on_it() {
        let mut s = sheet("a = 2\nb = 3\n10 + 1\nc = a * 4\n7 + 7");
        let before = s.evaluations();
        s.set_text("a = 2\nb = 3\n10 + 1\nc = a * 5\n7 + 7");
        assert_eq!(s.evaluations() - before, 1);
        assert_eq!(s.rows()[3].result.as_deref(), Some("10"));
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

    #[test]
    fn the_version_changes_with_every_edit() {
        let mut s = sheet("1");
        let v = s.version();
        s.set_text("2");
        assert!(s.version() > v);
    }

    #[test]
    fn the_total_adds_numeric_lines() {
        let s = sheet("10\n20\n30");
        assert_eq!(s.total().as_deref(), Some("60"));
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
