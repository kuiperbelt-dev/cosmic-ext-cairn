//! What a sheet says about a line beside its result: that it was not worked out, what a total leaves out, and the
//! two decimals of money.
//!
//! A line that failed is marked when it holds a number and also something that makes it a sum: a second number, a
//! sign (`+ - * / ^ = %` or a currency sign), a unit after a number, or a name the sheet defines. A line of words,
//! with one number at most, is a note and stays unmarked.

use calc_engine::{LineKind, LineResult, find_unit};

/// The numbers on a line, each with its count of decimals and whether a percent sign follows.
fn numbers(text: &str, decimal: char) -> Vec<(Option<usize>, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len()
            && (chars[i].is_ascii_digit()
                || matches!(chars[i], '.' | ',' | '\u{a0}' | '\u{202f}')
                    && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            i += 1;
        }
        let run: String = chars[start..i].iter().collect();
        let decimals = run.rsplit_once(decimal).map(|(_, d)| d.len());
        let percent = chars[i..].iter().find(|c| !c.is_whitespace()) == Some(&'%');
        out.push((decimals, percent));
    }
    out
}

/// Whether a line that failed was meant to be worked out. `names` are those the sheet defines.
pub fn meant_as_a_sum(text: &str, names: &[String], decimal: char) -> bool {
    let count = numbers(text, decimal).len();
    if count == 0 {
        return false;
    }
    let sign = text.contains(|c| "+-*/^=%×÷−$€£¥".contains(c));
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .collect();
    let unit_after_number = words
        .windows(2)
        .any(|w| w[0].chars().all(|c| c.is_ascii_digit()) && find_unit(w[1]).is_some());
    let named = words.iter().any(|w| names.iter().any(|n| n == w));
    count > 1 || sign || unit_after_number || named
}

/// The lines a total on line `at` adds up.
fn summed<'a>(
    lines: &[&'a LineResult],
    at: usize,
    everything: bool,
) -> Vec<(usize, &'a LineResult)> {
    let above = lines[..at].iter().copied().enumerate().rev();
    let mut out: Vec<(usize, &LineResult)> = if everything {
        above.filter(|(_, l)| !l.is_total).collect()
    } else {
        above
            .take_while(|(_, l)| {
                !matches!(l.kind, LineKind::Blank | LineKind::Heading) && !l.is_total
            })
            .collect()
    };
    out.reverse();
    out
}

/// What the total on line `at` leaves out: how many lines that failed, and the percentages that are no share of
/// anything, as their results read: a rate that was noted, or one with no amount above it.
pub fn left_out(lines: &[&LineResult], at: usize, failed: &[bool]) -> (usize, Vec<String>) {
    let everything = lines[at].text.trim().to_lowercase().ends_with("total")
        && !lines[at].text.trim().to_lowercase().ends_with("subtotal");
    let scope = summed(lines, at, everything);
    let lost = scope.iter().filter(|(i, _)| failed[*i]).count();
    let mut amounts = false;
    let mut percents = Vec::new();
    for (_, l) in &scope {
        let Some(a) = &l.answer else { continue };
        if a.unit.as_deref() != Some("%") {
            amounts = true;
        } else if l.kind == LineKind::Expression && !(amounts && l.is_share()) {
            percents.push(a.text.clone());
        }
    }
    (lost, percents)
}

/// Whether a line's own numbers are money: some have two decimals, none has another count.
fn is_money(text: &str, decimal: char) -> bool {
    let mut decimals = numbers(text, decimal)
        .into_iter()
        .filter(|(_, percent)| !percent)
        .filter_map(|(d, _)| d)
        .peekable();
    decimals.peek().is_some() && decimals.all(|d| d == 2) && !text.contains(['/', '÷', '^'])
}

/// Whether every number the total on line `at` adds is money or whole, and at least one is money.
pub fn adds_money(lines: &[&LineResult], at: usize, decimal: char) -> bool {
    let lower = lines[at].text.trim().to_lowercase();
    let scope = summed(
        lines,
        at,
        lower.ends_with("total") && !lower.ends_with("subtotal"),
    );
    let mut some = false;
    for (_, l) in scope {
        let Some(a) = &l.answer else { continue };
        if a.unit.is_some() {
            continue;
        }
        if is_money(&l.text, decimal) {
            some = true;
        } else if a.exact.as_deref().is_none_or(|e| e.contains(['.', '/'])) {
            return false;
        }
    }
    some
}

/// `result` with the two decimals money has. More decimals are rounded away only where `round` allows.
fn two_decimals(result: &str, decimal: char, round: bool) -> Option<String> {
    let plain = result
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '\u{202f}' | '\u{a0}' | ' '));
    if !plain {
        return None;
    }
    let (whole, part) = result.split_once(decimal).unwrap_or((result, ""));
    if part.len() <= 2 {
        return Some(format!("{whole}{decimal}{part:0<2}"));
    }
    if !round {
        return None;
    }
    let mut digits: Vec<char> = whole.chars().chain(part.chars().take(2)).collect();
    if part.as_bytes()[2] >= b'5' {
        let mut i = digits.len();
        loop {
            let Some(before) = digits[..i].iter().rposition(char::is_ascii_digit) else {
                let first = digits.iter().position(char::is_ascii_digit)?;
                digits.insert(first, '1');
                break;
            };
            i = before;
            if digits[i] == '9' {
                digits[i] = '0';
            } else {
                digits[i] = (digits[i] as u8 + 1) as char;
                break;
            }
        }
    }
    let cut = digits.len() - 2;
    let (whole, part): (String, String) = (
        digits[..cut].iter().collect(),
        digits[cut..].iter().collect(),
    );
    Some(format!("{whole}{decimal}{part}"))
}

/// A money line's result, or its copy, with two decimals; other results unchanged. Cents that a percentage made
/// longer are rounded, as on a receipt.
pub fn as_money(text: &str, result: &str, decimal: char) -> Option<String> {
    let receipt = text.contains('%') && !text.contains(['*', '×', '/', '÷', '^', '(', 'x']);
    is_money(text, decimal)
        .then(|| two_decimals(result, decimal, receipt))
        .flatten()
}

/// A total of money with two decimals.
pub fn total_as_money(result: &str, decimal: char) -> Option<String> {
    two_decimals(result, decimal, true)
}
