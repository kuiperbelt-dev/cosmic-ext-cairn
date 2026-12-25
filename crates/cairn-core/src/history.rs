//! The tape: committed calculations, newest last, kept between runs.

use calc_engine::Date;
use serde::{Deserialize, Serialize};

pub const MAX_ENTRIES: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub expr: String,
    pub result: String,
    /// The result as the clipboard gets it.
    pub copy: String,
    /// Seconds since 1970-01-01 UTC.
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    entries: Vec<HistoryEntry>,
}

/// A heading of the history list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayLabel {
    Today,
    Yesterday,
    Date(Date),
}

impl History {
    /// The tape from stored text; None when the text is not a saved tape.
    pub fn try_parse(text: &str) -> Option<History> {
        let mut entries: Vec<HistoryEntry> = serde_json::from_str(text).ok()?;
        let extra = entries.len().saturating_sub(MAX_ENTRIES);
        entries.drain(..extra);
        Some(History { entries })
    }

    pub fn parse(text: &str) -> History {
        History::try_parse(text).unwrap_or_default()
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(&self.entries).expect("history is plain data")
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn push(&mut self, e: HistoryEntry) {
        self.entries.push(e);
        let extra = self.entries.len().saturating_sub(MAX_ENTRIES);
        self.entries.drain(..extra);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Puts cleared entries back before those made since. An entry that is still there is not doubled.
    pub fn restore(&mut self, mut old: Vec<HistoryEntry>) {
        old.retain(|e| !self.entries.contains(e));
        old.append(&mut self.entries);
        old.drain(..old.len().saturating_sub(MAX_ENTRIES));
        self.entries = old;
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.entries.len() {
            self.entries.remove(index);
        }
    }

    /// Indexes of the entries whose expression or result contains `query`, ignoring case.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        (0..self.entries.len())
            .filter(|&i| {
                let e = &self.entries[i];
                q.is_empty()
                    || e.expr.to_lowercase().contains(&q)
                    || e.result.to_lowercase().contains(&q)
            })
            .collect()
    }

    /// The entries to show, newest first, under day headings. `offset_at` gives the local time's distance from
    /// UTC in seconds at a moment (it changes with daylight saving), `now` is the current time.
    pub fn groups(
        &self,
        indexes: &[usize],
        now: u64,
        offset_at: &dyn Fn(u64) -> i64,
    ) -> Vec<(DayLabel, Vec<usize>)> {
        let day = |t: u64| (t as i64 + offset_at(t)).div_euclid(86_400);
        let today = day(now);
        let mut out: Vec<(DayLabel, Vec<usize>)> = Vec::new();
        for &i in indexes.iter().rev() {
            let d = day(self.entries[i].at);
            let label = match today - d {
                0 => DayLabel::Today,
                1 => DayLabel::Yesterday,
                _ => DayLabel::Date(Date::from_days(d)),
            };
            match out.last_mut() {
                Some((l, v)) if *l == label => v.push(i),
                _ => out.push((label, vec![i])),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(expr: &str, result: &str, at: u64) -> HistoryEntry {
        HistoryEntry {
            expr: expr.into(),
            result: result.into(),
            copy: result.into(),
            at,
        }
    }

    // 2027-01-12 12:00:00 UTC is 1_799_755_200.
    const NOON: u64 = 1_799_755_200;

    #[test]
    fn saved_text_loads_back() {
        let mut h = History::default();
        h.push(e("1+1", "2", 5));
        h.push(e("2\u{d7}3", "6", 9));
        assert_eq!(History::parse(&h.to_text()), h);
        assert_eq!(History::parse("garbage"), History::default());
    }

    #[test]
    fn only_the_newest_500_are_kept() {
        let mut h = History::default();
        for i in 0..503 {
            h.push(e(&format!("{i}"), "x", i));
        }
        assert_eq!(h.entries().len(), 500);
        assert_eq!(h.entries()[0].expr, "3");
        let loaded = History::parse(&h.to_text());
        assert_eq!(loaded.entries()[499].expr, "502");
    }

    #[test]
    fn search_matches_expression_or_result_ignoring_case() {
        let mut h = History::default();
        h.push(e("15% of 84", "12.6", 0));
        h.push(e("sqrt(2)", "1.414213562", 0));
        h.push(e("5 MI to km", "8.04672 km", 0));
        assert_eq!(h.search("MI"), vec![2]);
        assert_eq!(h.search("12"), vec![0]);
        assert_eq!(h.search("KM"), vec![2]);
        assert_eq!(h.search(""), vec![0, 1, 2]);
        assert_eq!(h.search("zzz"), Vec::<usize>::new());
    }

    #[test]
    fn groups_run_newest_first_under_today_yesterday_and_dates() {
        let mut h = History::default();
        h.push(e("a", "1", NOON - 3 * 86_400));
        h.push(e("b", "2", NOON - 86_400));
        h.push(e("c", "3", NOON - 7200));
        h.push(e("d", "4", NOON));
        let all = h.search("");
        let g = h.groups(&all, NOON, &|_| 0);
        assert_eq!(
            g,
            vec![
                (DayLabel::Today, vec![3, 2]),
                (DayLabel::Yesterday, vec![1]),
                (DayLabel::Date(Date::new(2027, 1, 9).unwrap()), vec![0]),
            ]
        );
    }

    #[test]
    fn the_local_offset_moves_the_day_boundary() {
        let mut h = History::default();
        // 23:30 UTC on Jan 11 is 00:30 on Jan 12 at UTC+1.
        h.push(e("a", "1", NOON - 12 * 3600 - 1800));
        let all = h.search("");
        assert_eq!(h.groups(&all, NOON, &|_| 0)[0].0, DayLabel::Yesterday);
        assert_eq!(h.groups(&all, NOON, &|_| 3600)[0].0, DayLabel::Today);
    }

    #[test]
    fn each_entry_uses_the_offset_of_its_own_time() {
        // Clocks go forward an hour at 02:00 UTC on Jan 12: before that the offset is 0, after it 3600.
        let switch = NOON - 10 * 3600;
        let offset_at = |t: u64| if t < switch { 0 } else { 3600 };
        let mut h = History::default();
        // 23:30 UTC on Jan 11, before the change: still Jan 11 on that clock, though 00:30 Jan 12 by today's.
        h.push(e("a", "1", NOON - 12 * 3600 - 1800));
        let all = h.search("");
        assert_eq!(h.groups(&all, NOON, &offset_at)[0].0, DayLabel::Yesterday);
    }

    #[test]
    fn restored_entries_go_before_newer_ones_and_only_the_newest_stay() {
        let mut h = History::default();
        h.push(e("new", "1", 600));
        h.restore(
            (0..MAX_ENTRIES as u64)
                .map(|i| e(&format!("{i}"), "x", i))
                .collect(),
        );
        assert_eq!(h.entries().len(), 500);
        assert_eq!(h.entries()[0].expr, "1");
        assert_eq!(h.entries()[498].expr, "499");
        assert_eq!(h.entries()[499].expr, "new");
    }

    #[test]
    fn removing_an_entry_ignores_a_bad_index() {
        let mut h = History::default();
        h.push(e("a", "1", 0));
        h.remove(5);
        assert_eq!(h.entries().len(), 1);
        h.remove(0);
        assert!(h.entries().is_empty());
    }
}
