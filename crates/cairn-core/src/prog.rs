//! The programmer line: an integer expression at a word size, shown in four bases. All math is the engine's.

use calc_engine::{Base, ErrorKind, Word, evaluate_int, prefixed, rebase};

use crate::history::{History, HistoryEntry};
use crate::keys::Action;

/// Operators that continue from the last answer when typed onto an empty entry. A shift is typed one character at a
/// time, so its first half counts.
const CONTINUES: [&str; 14] = [
    "+", "\u{2212}", "\u{d7}", "\u{f7}", "%", "&", "|", "<", ">", "<<", ">>", "and", "or", "xor",
];
/// The word operators that do too.
const CONTINUES_WORDS: [&str; 3] = ["rol", "ror", "mod"];

#[derive(Default)]
pub struct Programmer {
    word: Word,
    base: Base,
    entry: String,
    /// The last value Enter worked out, as a bit pattern.
    ans: Option<u64>,
    /// The value shown: the entry's, or the last good one while the entry is unfinished.
    value: u64,
    error: Option<String>,
    /// The expression Enter last evaluated.
    committed: Option<String>,
}

fn pretty(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '*' => '\u{d7}',
            '/' => '\u{f7}',
            '-' => '\u{2212}',
            c => c,
        })
        .collect()
}

fn continues(text: &str) -> bool {
    let t = text.trim();
    CONTINUES.contains(&t) || CONTINUES_WORDS.contains(&t)
}

impl Programmer {
    pub fn new(word: Word, base: Base) -> Programmer {
        Programmer {
            word,
            base,
            ..Programmer::default()
        }
    }

    pub fn word(&self) -> Word {
        self.word
    }

    pub fn base(&self) -> Base {
        self.base
    }

    pub fn entry(&self) -> &str {
        &self.entry
    }

    pub fn value(&self) -> u64 {
        self.value
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The last expression, shown under an empty entry.
    pub fn committed(&self) -> Option<&str> {
        self.committed.as_deref().filter(|_| self.entry.is_empty())
    }

    pub fn set_entry(&mut self, text: &str) {
        let mut typed = pretty(text);
        if self.entry.is_empty() && self.committed.is_some() && continues(&typed) {
            typed = format!("ans{typed}");
        }
        self.entry = typed;
        if !self.entry.is_empty() {
            self.committed = None;
        }
        self.refresh();
    }

    pub fn type_text(&mut self, text: &str) {
        let joined = format!("{}{text}", self.entry);
        self.set_entry(&joined);
    }

    /// The value the entry stands for, when it is complete. An empty entry is the last value.
    fn current(&self) -> Result<Option<u64>, calc_engine::EvalError> {
        if self.entry.trim().is_empty() {
            return Ok(None);
        }
        evaluate_int(&self.entry, self.word, self.base, self.ans).map(Some)
    }

    fn refresh(&mut self) {
        self.error = None;
        match self.current() {
            Ok(Some(v)) => self.value = v,
            Ok(None) => self.value = self.committed.as_ref().and(self.ans).unwrap_or(0),
            // Unfinished text says nothing; a number too wide or a division by zero says so at once.
            Err(e) if e.kind == ErrorKind::Math => self.error = Some(e.message),
            Err(_) => {}
        }
    }

    pub fn apply(&mut self, action: Action, history: &mut History, now: u64) {
        match action {
            Action::Insert(text) | Action::Constant(text) => {
                if self.entry.is_empty() {
                    if self.committed.is_some() && continues(text) {
                        self.entry.push_str("ans");
                    }
                    self.committed = None;
                }
                self.entry.push_str(text);
            }
            Action::Clear => {
                self.entry.clear();
                self.committed = None;
            }
            Action::Backspace => self.backspace(),
            Action::Negate => self.negate(),
            Action::Equals => return self.equals(history, now),
            _ => {}
        }
        self.refresh();
    }

    /// Removes the last character; a spaced operator goes whole.
    fn backspace(&mut self) {
        if self.entry.ends_with(' ') {
            self.entry.pop();
            while self
                .entry
                .ends_with(|c: char| c != ' ' && !c.is_ascii_digit() && c != ')')
            {
                self.entry.pop();
            }
            if self.entry.ends_with(' ') {
                self.entry.pop();
            }
        } else {
            self.entry.pop();
        }
    }

    fn negate(&mut self) {
        if self.entry.is_empty() {
            if self.committed.take().is_some() {
                self.entry = "\u{2212}ans".into();
            }
            return;
        }
        let plain = |t: &str| t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        self.entry = match self.entry.strip_prefix('\u{2212}') {
            Some(rest) if plain(rest) => rest.to_string(),
            _ if plain(&self.entry) => format!("\u{2212}{}", self.entry),
            _ => format!("\u{2212}({})", self.entry),
        };
    }

    fn equals(&mut self, history: &mut History, now: u64) {
        match self.current() {
            Ok(None) => {}
            Ok(Some(v)) => {
                let expr = std::mem::take(&mut self.entry);
                let result = self.word.literal(v, self.base);
                history.push(HistoryEntry {
                    expr: prefixed(&expr, self.base),
                    result: result.clone(),
                    copy: result,
                    at: now,
                });
                self.ans = Some(v);
                self.value = v;
                self.committed = Some(expr);
                self.error = None;
            }
            Err(e) => self.error = Some(e.message),
        }
    }

    /// The value as digits the entry reads in the current base.
    fn bare(&self, bits: u64) -> String {
        let text = self.word.digits(bits, self.base);
        match self.base {
            Base::Dec => pretty(&text),
            _ => match text.trim_start_matches('0') {
                "" => "0".into(),
                t => t.to_string(),
            },
        }
    }

    /// Flips one bit of the value shown; the entry becomes the new value.
    pub fn flip(&mut self, index: u32) {
        let v = self.word.flip(self.value, index);
        self.committed = None;
        self.entry = self.bare(v);
        self.refresh();
    }

    /// Changes the base bare digits are read and written in; the numbers typed keep their values.
    pub fn set_base(&mut self, base: Base) {
        self.entry = rebase(&self.entry, self.base, base);
        self.committed = self.committed.take().map(|c| rebase(&c, self.base, base));
        self.base = base;
        self.refresh();
    }

    /// Changes the word size or the sign. A value that no longer fits is cut to the word, as a bit pattern. Text
    /// without a value, unfinished or refused, stays as typed.
    pub fn set_word(&mut self, word: Word) {
        let old = self.word;
        let had_value = self.current().is_ok_and(|v| v.is_some());
        let carry = |bits: u64| old.number(bits) as u64 & word.mask();
        let value = carry(self.value);
        self.ans = self.ans.map(carry);
        self.word = word;
        self.value = value;
        // An entry that no longer stands for that value is replaced by it.
        if had_value && self.current().ok().flatten() != Some(value) {
            self.entry = self.bare(value);
        }
        self.refresh();
    }

    /// Puts a history entry's expression in the line. Its numbers carry their base.
    pub fn use_expression(&mut self, expr: &str) {
        // Bare numbers in a saved expression are decimal.
        self.entry = rebase(expr, Base::Dec, self.base);
        self.committed = None;
        self.refresh();
    }

    /// Appends a saved result, in the current base. A result that is not a whole number that fits says why.
    pub fn use_result(&mut self, saved: &str) {
        match evaluate_int(saved, self.word, Base::Dec, None) {
            Ok(v) => {
                let text = self.bare(v);
                self.committed = None;
                self.entry.push_str(&text);
                self.refresh();
            }
            Err(e) => self.error = Some(e.message),
        }
    }

    /// The clipboard text of the value shown.
    pub fn copy_result(&self) -> String {
        self.word.literal(self.value, self.base)
    }

    pub fn copy_expression(&self) -> Option<String> {
        let e = if self.entry.is_empty() {
            self.committed.clone()?
        } else {
            self.entry.clone()
        };
        Some(prefixed(&e, self.base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calc_engine::WordSize;

    fn word(size: WordSize, signed: bool) -> Word {
        Word { size, signed }
    }

    fn prog(size: WordSize, base: Base) -> (Programmer, History) {
        (Programmer::new(word(size, false), base), History::default())
    }

    fn run(p: &mut Programmer, h: &mut History, actions: &[Action]) {
        for a in actions {
            p.apply(*a, h, 100);
        }
    }

    #[test]
    fn the_value_follows_the_entry_and_keeps_the_last_good_one() {
        let (mut p, _) = prog(WordSize::Byte, Base::Dec);
        p.set_entry("12 + ");
        assert_eq!((p.value(), p.error()), (0, None));
        p.set_entry("12 + 3");
        assert_eq!(p.value(), 15);
        p.set_entry("12 + 3 +");
        assert_eq!((p.value(), p.error()), (15, None));
        p.set_entry("300");
        assert_eq!(p.error(), Some("300 does not fit in 8 bits"));
    }

    #[test]
    fn enter_saves_an_expression_that_reads_the_same_in_any_base() {
        let (mut p, mut h) = prog(WordSize::DWord, Base::Hex);
        p.set_entry("F0 + 1");
        run(&mut p, &mut h, &[Action::Equals]);
        let e = &h.entries()[0];
        assert_eq!((e.expr.as_str(), e.result.as_str()), ("0xF0 + 0x1", "0xF1"));
        assert_eq!(p.entry(), "");
        assert_eq!(p.value(), 0xF1);
        assert_eq!(p.committed(), Some("F0 + 1"));
    }

    #[test]
    fn an_operator_after_an_answer_continues_from_it() {
        let (mut p, mut h) = prog(WordSize::Byte, Base::Dec);
        p.set_entry("5");
        run(
            &mut p,
            &mut h,
            &[Action::Equals, Action::Insert(" rol "), Action::Insert("1")],
        );
        assert_eq!((p.entry(), p.value()), ("ans rol 1", 10));
        p.set_entry("");
        p.set_entry("7");
        run(&mut p, &mut h, &[Action::Equals]);
        p.set_entry("-");
        assert_eq!(p.entry(), "ans\u{2212}");
    }

    #[test]
    fn a_click_on_a_bit_writes_the_new_value_in_the_current_base() {
        let (mut p, _) = prog(WordSize::Byte, Base::Hex);
        p.set_entry("F");
        p.flip(7);
        assert_eq!((p.entry(), p.value()), ("8F", 0x8F));
        p.set_base(Base::Dec);
        p.set_word(word(WordSize::Byte, true));
        p.flip(0);
        assert_eq!(p.entry(), "\u{2212}114");
    }

    #[test]
    fn a_new_base_keeps_the_numbers_typed() {
        let (mut p, _) = prog(WordSize::Byte, Base::Dec);
        p.set_entry("12 xor 3");
        p.set_base(Base::Bin);
        assert_eq!(p.entry(), "1100 xor 11");
        assert_eq!(p.value(), 15);
    }

    #[test]
    fn a_narrower_word_cuts_the_value_and_a_wider_signed_one_keeps_the_number() {
        let (mut p, _) = prog(WordSize::Word, Base::Dec);
        p.set_entry("511");
        p.set_word(word(WordSize::Byte, false));
        assert_eq!((p.entry(), p.value()), ("255", 255));
        p.set_word(word(WordSize::Byte, true));
        assert_eq!(p.value(), 255);
        p.set_word(word(WordSize::Word, true));
        assert_eq!((p.entry(), p.value()), ("\u{2212}1", 0xFFFF));
    }

    #[test]
    fn negate_and_backspace() {
        let (mut p, mut h) = prog(WordSize::Byte, Base::Dec);
        p.set_entry("5");
        run(&mut p, &mut h, &[Action::Negate]);
        assert_eq!(p.entry(), "\u{2212}5");
        run(
            &mut p,
            &mut h,
            &[Action::Negate, Action::Insert(" << "), Action::Backspace],
        );
        assert_eq!(p.entry(), "5");
        run(
            &mut p,
            &mut h,
            &[Action::Insert(" and "), Action::Backspace],
        );
        assert_eq!(p.entry(), "5");
    }

    #[test]
    fn a_saved_result_comes_back_in_the_current_base() {
        let (mut p, _) = prog(WordSize::Byte, Base::Hex);
        p.use_result("255");
        assert_eq!(p.entry(), "FF");
        p.set_entry("");
        p.use_result("0b101");
        assert_eq!(p.entry(), "5");
        p.set_entry("");
        p.use_result("12.6");
        assert!(p.error().is_some());
    }

    #[test]
    fn a_new_base_rewrites_the_last_expression_too() {
        let (mut p, mut h) = prog(WordSize::DWord, Base::Hex);
        p.set_entry("10 + 1");
        run(&mut p, &mut h, &[Action::Equals]);
        p.set_base(Base::Dec);
        assert_eq!(p.committed(), Some("16 + 1"));
        assert_eq!(p.value(), 17);
        assert_eq!(p.copy_expression().as_deref(), Some("16 + 1"));
    }

    #[test]
    fn a_binary_history_entry_keeps_its_value_in_hexadecimal() {
        let (mut p, _) = prog(WordSize::DWord, Base::Hex);
        p.use_expression("0b101 + 1");
        assert_eq!(p.value(), 6);
        let (mut p, _) = prog(WordSize::DWord, Base::Dec);
        p.set_entry("0b101");
        p.set_base(Base::Hex);
        assert_eq!(p.value(), 5);
    }

    #[test]
    fn a_new_word_keeps_text_that_had_no_value() {
        let (mut p, _) = prog(WordSize::Byte, Base::Dec);
        p.set_entry("12");
        p.set_entry("12 + ");
        p.set_word(word(WordSize::Word, false));
        assert_eq!((p.entry(), p.value()), ("12 + ", 12));
        // A number refused for its width is accepted once the word is wide enough.
        let (mut p, _) = prog(WordSize::Byte, Base::Dec);
        p.set_entry("300");
        assert!(p.error().is_some());
        p.set_word(word(WordSize::Word, false));
        assert_eq!((p.entry(), p.value(), p.error()), ("300", 300, None));
    }

    #[test]
    fn a_shift_or_mod_typed_after_an_answer_continues_from_it() {
        for (keys, text, value) in [
            (["<", "<", "1"], "ans<<1", 10),
            ([">", ">", "1"], "ans>>1", 2),
            (["%", " ", "3"], "ans% 3", 2),
        ] {
            let (mut p, mut h) = prog(WordSize::Byte, Base::Dec);
            p.set_entry("5");
            run(&mut p, &mut h, &[Action::Equals]);
            for k in keys {
                p.type_text(k);
            }
            assert_eq!((p.entry(), p.value()), (text, value));
        }
    }
}
