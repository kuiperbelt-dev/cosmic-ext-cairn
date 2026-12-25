//! The keypad as data: what each key shows, what typing it looks like and what it does.

use crate::settings::{AngleChoice, BaseChoice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Put this text at the end of the entry.
    Insert(&'static str),
    /// Put a named constant at the end of the entry; after a number it is multiplied in, not read as an exponent.
    Constant(&'static str),
    /// Put the locale's decimal mark at the end of the entry.
    Point,
    Clear,
    Backspace,
    Negate,
    Equals,
    /// Switch between degrees and radians.
    ToggleAngle,
    /// Show the inverse functions on the trig row.
    Second,
    MemoryClear,
    MemoryRecall,
    /// Add the current result to the memory.
    MemoryAdd,
    /// Subtract the current result from the memory.
    MemorySubtract,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Digit,
    Function,
    Operator,
    Clear,
    Equals,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub label: &'static str,
    /// The key as typed on a keyboard, shown in the key's corner. Empty for none.
    pub hint: &'static str,
    pub action: Action,
    pub style: Style,
    /// Grid columns the key spans.
    pub span: u8,
    /// A key for a digit the input base does not have is off.
    pub enabled: bool,
}

const fn key(label: &'static str, hint: &'static str, action: Action, style: Style) -> Key {
    Key {
        label,
        hint,
        action,
        style,
        span: 1,
        enabled: true,
    }
}

const fn ins(label: &'static str, text: &'static str, hint: &'static str, style: Style) -> Key {
    key(label, hint, Action::Insert(text), style)
}

const fn digit(d: &'static str) -> Key {
    ins(d, d, "", Style::Digit)
}

const fn wide(mut k: Key, span: u8) -> Key {
    k.span = span;
    k
}

const CLEAR: Key = key("C", "Esc", Action::Clear, Style::Clear);
const BACK: Key = key("\u{232b}", "Bksp", Action::Backspace, Style::Function);
const EQUALS: Key = key("=", "Enter", Action::Equals, Style::Equals);
const NEG: Key = key("\u{b1}", "", Action::Negate, Style::Digit);
/// The decimal key, labeled with the mark the locale writes.
fn point(decimal: char) -> Key {
    let label = if decimal == ',' { "," } else { "." };
    key(label, "", Action::Point, Style::Digit)
}
const PERCENT: Key = ins("%", "%", "%", Style::Function);
const DIV: Key = ins("\u{f7}", "\u{f7}", "/", Style::Operator);
const MUL: Key = ins("\u{d7}", "\u{d7}", "*", Style::Operator);
const SUB: Key = ins("\u{2212}", "\u{2212}", "-", Style::Operator);
const ADD: Key = ins("+", "+", "+", Style::Operator);
const OPEN: Key = ins("(", "(", "(", Style::Function);
const CLOSE: Key = ins(")", ")", ")", Style::Function);

/// Basic keypad: four columns, six rows.
pub fn basic(decimal: char) -> Vec<Vec<Key>> {
    vec![
        vec![CLEAR, BACK, OPEN, CLOSE],
        vec![
            PERCENT,
            ins("x\u{b2}", "^2", "^2", Style::Function),
            ins("\u{221a}", "sqrt(", "sqrt", Style::Function),
            DIV,
        ],
        vec![digit("7"), digit("8"), digit("9"), MUL],
        vec![digit("4"), digit("5"), digit("6"), SUB],
        vec![digit("1"), digit("2"), digit("3"), ADD],
        vec![NEG, digit("0"), point(decimal), EQUALS],
    ]
}

/// The five trig keys, plain or inverse.
fn trig(second: bool) -> [Key; 5] {
    if second {
        [
            ins("sin\u{207b}\u{b9}", "asin(", "asin(", Style::Function),
            ins("cos\u{207b}\u{b9}", "acos(", "acos(", Style::Function),
            ins("tan\u{207b}\u{b9}", "atan(", "atan(", Style::Function),
            ins("sinh\u{207b}\u{b9}", "asinh(", "asinh(", Style::Function),
            ins("cosh\u{207b}\u{b9}", "acosh(", "acosh(", Style::Function),
        ]
    } else {
        [
            ins("sin", "sin(", "sin(", Style::Function),
            ins("cos", "cos(", "cos(", Style::Function),
            ins("tan", "tan(", "tan(", Style::Function),
            ins("sinh", "sinh(", "sinh(", Style::Function),
            ins("cosh", "cosh(", "cosh(", Style::Function),
        ]
    }
}

/// Scientific keypad: nine columns (five function keys, four number keys), six rows.
pub fn scientific(second: bool, angle: AngleChoice, decimal: char) -> Vec<Vec<Key>> {
    let t = trig(second);
    let f = |label, text, hint| ins(label, text, hint, Style::Function);
    let angle = match angle {
        AngleChoice::Degrees => "deg",
        AngleChoice::Radians => "rad",
        AngleChoice::Gradians => "grad",
    };
    vec![
        vec![
            key("2nd", "", Action::Second, Style::Function),
            f("\u{3c0}", "pi", "pi"),
            key("e", "e", Action::Constant("e"), Style::Function),
            f("EE", "e", "e"),
            f("Ans", "ans", "ans"),
            CLEAR,
            BACK,
            PERCENT,
            DIV,
        ],
        vec![
            t[0],
            t[1],
            t[2],
            t[3],
            t[4],
            digit("7"),
            digit("8"),
            digit("9"),
            MUL,
        ],
        vec![
            f("x\u{b2}", "^2", "^2"),
            f("x\u{b3}", "^3", "^3"),
            f("x\u{2b8}", "^", "^"),
            f("e\u{2e3}", "e^", "e^"),
            f("10\u{2e3}", "10^", "10^"),
            digit("4"),
            digit("5"),
            digit("6"),
            SUB,
        ],
        vec![
            f("\u{221a}", "sqrt(", "sqrt("),
            f("\u{221b}", "cbrt(", "cbrt("),
            f("\u{2b8}\u{221a}x", "^(1/", "^(1/y)"),
            f("ln", "ln(", "ln("),
            f("log", "log(", "log("),
            digit("1"),
            digit("2"),
            digit("3"),
            ADD,
        ],
        vec![
            f("1/x", "1/(", "1/"),
            f("|x|", "abs(", "abs("),
            f("n!", "!", "!"),
            OPEN,
            CLOSE,
            wide(digit("0"), 2),
            point(decimal),
            NEG,
        ],
        vec![
            f("mod", " mod ", "mod"),
            f("nCr", " nCr ", "nCr"),
            f("nPr", " nPr ", "nPr"),
            f("log\u{2082}", "log2(", "log2("),
            key(angle, "", Action::ToggleAngle, Style::Function),
            f("\u{b0}", "\u{b0}", "\u{b0}"),
            f("00", "00", ""),
            wide(EQUALS, 2),
        ],
    ]
}

/// The programmer's keys. `digit` is off for a value the input base lacks.
fn number(label: &'static str, hint: &'static str, value: u32, base: BaseChoice) -> Key {
    let mut k = ins(label, label, hint, Style::Digit);
    k.enabled = value < base.engine().radix();
    k
}

struct ProgKeys {
    hex: [Key; 6],
    digits: [Key; 10],
    zeros: Key,
    ff: Key,
    ops: [Key; 8],
    modulo: Key,
}

fn prog_keys(base: BaseChoice) -> ProgKeys {
    let n = |label, hint, value| number(label, hint, value, base);
    let op = |label, text, hint| ins(label, text, hint, Style::Function);
    ProgKeys {
        hex: [
            n("A", "a", 10),
            n("B", "b", 11),
            n("C", "c", 12),
            n("D", "d", 13),
            n("E", "e", 14),
            n("F", "f", 15),
        ],
        digits: [
            n("0", "", 0),
            n("1", "", 1),
            n("2", "", 2),
            n("3", "", 3),
            n("4", "", 4),
            n("5", "", 5),
            n("6", "", 6),
            n("7", "", 7),
            n("8", "", 8),
            n("9", "", 9),
        ],
        zeros: n("00", "", 0),
        ff: n("FF", "", 15),
        ops: [
            op("AND", " and ", "&"),
            op("OR", " or ", "|"),
            op("XOR", " xor ", "xor"),
            op("NOT", "not ", "~"),
            op("<<", " << ", "<<"),
            op(">>", " >> ", ">>"),
            op("ROL", " rol ", "rol"),
            op("ROR", " ror ", "ror"),
        ],
        modulo: op("mod", " mod ", "%"),
    }
}

const ANS: Key = ins("Ans", "ans", "ans", Style::Function);

/// Programmer keypad: eight columns, five rows.
pub fn programmer(base: BaseChoice) -> Vec<Vec<Key>> {
    let k = prog_keys(base);
    let ([a, b, c, d, e, f], n) = (k.hex, k.digits);
    let [and, or, xor, not, shl, shr, rol, ror] = k.ops;
    let zero_x = ins("0x", "0x", "0x", Style::Function);
    vec![
        vec![a, b, n[7], n[8], n[9], DIV, and, or],
        vec![c, d, n[4], n[5], n[6], MUL, xor, not],
        vec![e, f, n[1], n[2], n[3], SUB, shl, shr],
        vec![OPEN, CLOSE, n[0], NEG, CLEAR, ADD, rol, ror],
        vec![BACK, k.modulo, k.zeros, k.ff, ANS, zero_x, wide(EQUALS, 2)],
    ]
}

/// The programmer keypad for a narrow window: six columns.
pub fn programmer_narrow(base: BaseChoice) -> Vec<Vec<Key>> {
    let k = prog_keys(base);
    let ([a, b, c, d, e, f], n) = (k.hex, k.digits);
    let [and, or, xor, not, shl, shr, rol, ror] = k.ops;
    vec![
        vec![and, or, xor, not, shl, shr],
        vec![rol, ror, k.modulo, ANS, BACK, CLEAR],
        vec![a, b, n[7], n[8], n[9], DIV],
        vec![c, d, n[4], n[5], n[6], MUL],
        vec![e, f, n[1], n[2], n[3], SUB],
        vec![OPEN, CLOSE, n[0], NEG, EQUALS, ADD],
    ]
}

/// Which of the scientific keypad's two halves a narrow window shows: the number keys or the functions.
pub fn scientific_page(rows: Vec<Vec<Key>>, functions: bool) -> Vec<Vec<Key>> {
    rows.into_iter()
        .map(|row| {
            let mut column = 0;
            row.into_iter()
                .filter(|k| {
                    let left = column < FUNCTION_COLUMNS;
                    column += k.span as usize;
                    left == functions
                })
                .collect()
        })
        .collect()
}

/// The scientific keypad's columns of function keys.
const FUNCTION_COLUMNS: usize = 5;

/// Characters the keypad inserts that continue the last answer when the entry is empty.
pub const CONTINUES_ANSWER: [&str; 8] = ["+", "\u{2212}", "\u{d7}", "\u{f7}", "^", "^2", "^3", "%"];

#[cfg(test)]
mod tests {
    use super::*;

    fn count(rows: &[Vec<Key>]) -> usize {
        rows.iter().flatten().map(|k| k.span as usize).sum()
    }

    #[test]
    fn the_basic_pad_fills_a_four_by_six_grid() {
        let rows = basic('.');
        assert_eq!(rows.len(), 6);
        assert!(
            rows.iter()
                .all(|r| r.iter().map(|k| k.span as usize).sum::<usize>() == 4)
        );
    }

    #[test]
    fn scientific_rows_fill_nine_columns() {
        let rows = scientific(false, AngleChoice::Degrees, '.');
        let sums: Vec<usize> = rows
            .iter()
            .map(|r| r.iter().map(|k| k.span as usize).sum())
            .collect();
        assert_eq!(sums, vec![9; 6]);
        assert_eq!(count(&rows), 54);
    }

    #[test]
    fn the_second_page_swaps_only_the_trig_row() {
        let plain = scientific(false, AngleChoice::Degrees, '.');
        let inv = scientific(true, AngleChoice::Degrees, '.');
        assert_eq!(plain[1][0].action, Action::Insert("sin("));
        assert_eq!(inv[1][0].action, Action::Insert("asin("));
        assert_eq!(plain[1][5], inv[1][5]);
        assert_eq!(plain[3], inv[3]);
    }

    fn widths(rows: &[Vec<Key>]) -> Vec<usize> {
        rows.iter()
            .map(|r| r.iter().map(|k| k.span as usize).sum())
            .collect()
    }

    #[test]
    fn a_narrow_scientific_pad_splits_into_functions_and_numbers() {
        let pad = scientific(false, AngleChoice::Degrees, '.');
        let numbers = scientific_page(pad.clone(), false);
        let functions = scientific_page(pad, true);
        assert_eq!(widths(&numbers), vec![4; 6]);
        assert_eq!(widths(&functions), vec![5; 6]);
        assert_eq!(numbers[5].last().unwrap().action, Action::Equals);
        assert_eq!(functions[1][0].action, Action::Insert("sin("));
    }

    #[test]
    fn programmer_pads_fill_their_grids() {
        assert_eq!(widths(&programmer(BaseChoice::Dec)), vec![8; 5]);
        assert_eq!(widths(&programmer_narrow(BaseChoice::Dec)), vec![6; 6]);
    }

    #[test]
    fn digits_the_base_lacks_are_off() {
        let off = |base| {
            let mut v: Vec<&str> = programmer(base)
                .iter()
                .flatten()
                .filter(|k| !k.enabled)
                .map(|k| k.label)
                .collect();
            v.sort_unstable();
            v
        };
        assert!(off(BaseChoice::Hex).is_empty());
        assert_eq!(off(BaseChoice::Dec), ["A", "B", "C", "D", "E", "F", "FF"]);
        assert_eq!(
            off(BaseChoice::Oct),
            ["8", "9", "A", "B", "C", "D", "E", "F", "FF"]
        );
        assert_eq!(off(BaseChoice::Bin).len(), 15);
    }

    #[test]
    fn the_angle_key_names_the_current_unit() {
        assert_eq!(
            scientific(false, AngleChoice::Degrees, '.')[5][4].label,
            "deg"
        );
        assert_eq!(
            scientific(false, AngleChoice::Radians, '.')[5][4].label,
            "rad"
        );
        assert_eq!(
            scientific(false, AngleChoice::Gradians, '.')[5][4].label,
            "grad"
        );
    }
}
