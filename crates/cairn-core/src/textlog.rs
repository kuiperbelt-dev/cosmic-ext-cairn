//! Undo and Redo of a sheet's text. One step is what a person would call one action: a word, a run of
//! erasing, a line break, a paste or a cut.

use std::time::Duration;

/// A pause this long ends a step.
const PAUSE: Duration = Duration::from_millis(1500);
/// How many steps are kept.
const STEPS: usize = 500;

/// What an edit did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A character typed.
    Type,
    /// A space typed, which ends a word.
    Space,
    Erase,
    /// A line break, a paste, a cut, or typing over a selection: always a step of its own.
    Whole,
}

/// The text and where the cursor was in it.
#[derive(Clone, Debug, PartialEq)]
pub struct State<C> {
    pub text: String,
    pub cursor: C,
}

#[derive(Debug)]
pub struct TextLog<C> {
    done: Vec<State<C>>,
    undone: Vec<State<C>>,
    /// The kind, time and resulting cursor of the edit that can still be added to.
    last: Option<(Kind, Duration, C)>,
    /// The text as of the last change seen, to notice a file changed by other means.
    tip: String,
}

impl<C> Default for TextLog<C> {
    fn default() -> Self {
        TextLog {
            done: Vec::new(),
            undone: Vec::new(),
            last: None,
            tip: String::new(),
        }
    }
}

impl<C: Clone + PartialEq> TextLog<C> {
    /// The sheet was opened with `text`. Steps that led to another text no longer apply.
    pub fn opened(&mut self, text: &str) {
        if self.tip != text {
            self.done.clear();
            self.undone.clear();
            self.tip = text.to_string();
        }
        self.last = None;
    }

    /// Notes an edit that changed `before` into `after`. `at` is any steadily rising time.
    pub fn edited(&mut self, kind: Kind, before: State<C>, after: State<C>, at: Duration) {
        let joins = self.last.as_ref().is_some_and(|(last, then, cursor)| {
            let same = matches!(
                (last, kind),
                (Kind::Type, Kind::Type | Kind::Space)
                    | (Kind::Space, Kind::Space)
                    | (Kind::Erase, Kind::Erase)
            );
            same && at.saturating_sub(*then) <= PAUSE && *cursor == before.cursor
        });
        if !joins {
            self.done.push(before);
            if self.done.len() > STEPS {
                self.done.remove(0);
            }
        }
        self.undone.clear();
        self.last = (kind != Kind::Whole).then_some((kind, at, after.cursor));
        self.tip = after.text;
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// The state to show instead of `now`.
    pub fn undo(&mut self, now: State<C>) -> Option<State<C>> {
        let back = self.done.pop()?;
        self.undone.push(now);
        self.last = None;
        self.tip.clone_from(&back.text);
        Some(back)
    }

    pub fn redo(&mut self, now: State<C>) -> Option<State<C>> {
        let next = self.undone.pop()?;
        self.done.push(now);
        self.last = None;
        self.tip.clone_from(&next.text);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> State<usize> {
        State {
            text: text.into(),
            cursor: text.len(),
        }
    }

    /// Types `text` onto `from` one character at a time, 100 ms apart, starting at `ms`.
    fn typed(log: &mut TextLog<usize>, from: &str, text: &str, mut ms: u64) -> String {
        let mut now = from.to_string();
        for c in text.chars() {
            let kind = if c == ' ' { Kind::Space } else { Kind::Type };
            let before = at(&now);
            now.push(c);
            log.edited(kind, before, at(&now), Duration::from_millis(ms));
            ms += 100;
        }
        now
    }

    fn texts(log: &mut TextLog<usize>, mut now: String) -> Vec<String> {
        let mut seen = Vec::new();
        while let Some(back) = log.undo(at(&now)) {
            now = back.text;
            seen.push(now.clone());
        }
        seen
    }

    #[test]
    fn undo_goes_back_a_word_at_a_time() {
        let mut log = TextLog::default();
        let now = typed(&mut log, "", "rent = 12", 0);
        assert_eq!(texts(&mut log, now), ["rent = ", "rent ", ""]);
    }

    #[test]
    fn a_pause_ends_a_step_and_so_does_a_paste() {
        let mut log = TextLog::default();
        let one = typed(&mut log, "", "ab", 0);
        let two = typed(&mut log, &one, "cd", 5000);
        log.edited(
            Kind::Whole,
            at(&two),
            at("abcdxy"),
            Duration::from_millis(5200),
        );
        let now = typed(&mut log, "abcdxy", "z", 5300);
        assert_eq!(texts(&mut log, now), ["abcdxy", "abcd", "ab", ""]);
    }

    #[test]
    fn typing_somewhere_else_starts_a_new_step() {
        let mut log = TextLog::default();
        let now = typed(&mut log, "", "ab", 0);
        let moved = State {
            text: now,
            cursor: 0,
        };
        log.edited(Kind::Type, moved, at("xab"), Duration::from_millis(300));
        assert_eq!(texts(&mut log, "xab".into()), ["ab", ""]);
    }

    #[test]
    fn redo_brings_back_what_undo_took_until_something_new_is_typed() {
        let mut log = TextLog::default();
        log.edited(Kind::Whole, at(""), at("a budget"), Duration::ZERO);
        log.edited(Kind::Whole, at("a budget"), at("x"), Duration::ZERO);
        assert_eq!(log.undo(at("x")).unwrap().text, "a budget");
        assert!(log.can_redo());
        assert_eq!(log.redo(at("a budget")).unwrap().text, "x");
        assert_eq!(log.undo(at("x")).unwrap().text, "a budget");
        log.edited(Kind::Type, at("a budget"), at("a budget!"), Duration::ZERO);
        assert!(!log.can_redo());
    }

    #[test]
    fn a_sheet_changed_by_other_means_starts_over() {
        let mut log = TextLog::default();
        typed(&mut log, "", "abc", 0);
        log.opened("abc");
        assert!(log.can_undo());
        log.opened("something else");
        assert!(!log.can_undo());
    }
}
