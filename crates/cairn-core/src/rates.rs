//! Currency rates: the European Central Bank's daily reference file, fetched at most once a day, kept on disk
//! and read back when offline. The fetch itself is passed in, so everything here runs without a network.

use calc_engine::Rates;
use serde::{Deserialize, Serialize};

use crate::store::{Paths, read_or_empty, write_atomic};

/// The ECB's daily reference rates (euro foreign exchange reference rates), no account or key.
pub const ECB_URL: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
/// After a failed try, no new one for this many seconds.
pub const RETRY_AFTER: u64 = 3600;
/// A feed larger than this is not the ECB's.
pub const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// The local date of the last good download, YYYY-MM-DD.
    pub fetched_on: String,
    /// The date the last good download carried, YYYY-MM-DD. The ECB publishes about 16:00 CET: a download
    /// before that carries the day before.
    pub rates_date: String,
    /// Seconds since 1970 of the last try, good or not.
    pub tried_at: u64,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// New rates were downloaded and saved.
    Updated(Rates),
    /// Today's download was already made, or a failed try is too recent.
    NotDue,
    /// The download failed or was not a rates file; the saved copy stays.
    Failed(String),
}

pub fn load_meta(p: &Paths) -> Meta {
    serde_json::from_str(&read_or_empty(&p.rates_meta_file())).unwrap_or_default()
}

/// The saved rates, when there are any.
pub fn load(p: &Paths) -> Option<Rates> {
    Rates::from_ecb_xml(&read_or_empty(&p.rates_file()))
}

/// Whether a download is allowed: not yet today, or today's file still carried an older date; and not tried
/// within the last hour.
pub fn due(meta: &Meta, today: &str, now: u64) -> bool {
    let up_to_date = meta.fetched_on == today
        && (meta.rates_date.is_empty() || meta.rates_date.as_str() >= today);
    !up_to_date && (meta.tried_at == 0 || now.saturating_sub(meta.tried_at) >= RETRY_AFTER)
}

/// Downloads with `fetch` when allowed and keeps the file. A bad answer never replaces a good saved copy.
pub fn refresh(
    p: &Paths,
    today: &str,
    now: u64,
    fetch: &dyn Fn() -> Result<String, String>,
) -> Outcome {
    if !due(&load_meta(p), today, now) {
        return Outcome::NotDue;
    }
    download(p, today, now, fetch)
}

/// Downloads with `fetch` whether or not one is due: the user asked.
pub fn download(
    p: &Paths,
    today: &str,
    now: u64,
    fetch: &dyn Fn() -> Result<String, String>,
) -> Outcome {
    let meta = load_meta(p);
    let tried = Meta {
        tried_at: now,
        ..meta
    };
    let _ = save_meta(p, &tried);
    let xml = match fetch() {
        Ok(x) if x.len() <= MAX_BYTES => x,
        Ok(_) => return Outcome::Failed("the file is too large".into()),
        Err(e) => return Outcome::Failed(e),
    };
    let Some(rates) = Rates::from_ecb_xml(&xml) else {
        return Outcome::Failed("not a rates file".into());
    };
    if let Err(e) = write_atomic(&p.rates_file(), &xml) {
        return Outcome::Failed(format!("could not save: {:?}", e.kind()));
    }
    let _ = save_meta(
        p,
        &Meta {
            fetched_on: today.to_string(),
            rates_date: rates.date().to_string(),
            tried_at: now,
        },
    );
    Outcome::Updated(rates)
}

fn save_meta(p: &Paths, m: &Meta) -> std::io::Result<()> {
    write_atomic(
        &p.rates_meta_file(),
        &serde_json::to_string_pretty(m).expect("plain data"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const XML: &str = "<?xml version='1.0'?><gesmes:Envelope><Cube><Cube time='2026-12-18'>\
        <Cube currency='USD' rate='1.25'/><Cube currency='JPY' rate='150'/></Cube></Cube></gesmes:Envelope>";

    fn xml_of(date: &str) -> String {
        XML.replace("2026-12-18", date)
    }

    fn paths() -> (tempfile::TempDir, Paths) {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::under(d.path());
        (d, p)
    }

    #[test]
    fn a_download_is_saved_and_read_back_without_the_network() {
        let (_d, p) = paths();
        assert!(load(&p).is_none());
        let out = refresh(&p, "2026-12-21", 1000, &|| Ok(XML.to_string()));
        let Outcome::Updated(r) = out else {
            panic!("{out:?}")
        };
        assert_eq!(r.date(), "2026-12-18");
        let back = load(&p).unwrap();
        assert_eq!(back, r);
        assert_eq!(
            load_meta(&p),
            Meta {
                fetched_on: "2026-12-21".into(),
                rates_date: "2026-12-18".into(),
                tried_at: 1000
            }
        );
    }

    #[test]
    fn asking_downloads_even_when_none_is_due() {
        let (_d, p) = paths();
        refresh(&p, "2026-12-21", 1000, &|| Ok(xml_of("2026-12-21")));
        let out = download(&p, "2026-12-21", 1001, &|| Ok(xml_of("2026-12-22")));
        let Outcome::Updated(r) = out else {
            panic!("{out:?}")
        };
        assert_eq!(r.date(), "2026-12-22");
    }

    #[test]
    fn at_most_one_download_a_day() {
        let (_d, p) = paths();
        let calls = Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            Ok(xml_of("2026-12-21"))
        };
        assert!(matches!(
            refresh(&p, "2026-12-21", 1000, &fetch),
            Outcome::Updated(_)
        ));
        assert_eq!(refresh(&p, "2026-12-21", 90_000, &fetch), Outcome::NotDue);
        assert_eq!(calls.get(), 1);
        assert!(matches!(
            refresh(&p, "2026-12-22", 90_000, &fetch),
            Outcome::Updated(_)
        ));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_download_that_still_carries_yesterdays_date_is_tried_again_after_an_hour() {
        let (_d, p) = paths();
        let calls = Cell::new(0);
        let early = || {
            calls.set(calls.get() + 1);
            Ok(xml_of("2026-12-20"))
        };
        // 10:00 on the 21st: the ECB has not published today's file yet.
        assert!(matches!(
            refresh(&p, "2026-12-21", 1000, &early),
            Outcome::Updated(_)
        ));
        assert_eq!(
            refresh(&p, "2026-12-21", 1000 + 3599, &early),
            Outcome::NotDue
        );
        assert_eq!(calls.get(), 1);
        let late = || Ok(xml_of("2026-12-21"));
        let Outcome::Updated(r) = refresh(&p, "2026-12-21", 1000 + 3600, &late) else {
            panic!("a second download is due")
        };
        assert_eq!(r.date(), "2026-12-21");
        // Now it is current: no more downloads today.
        assert_eq!(
            refresh(&p, "2026-12-21", 1000 + 7200, &late),
            Outcome::NotDue
        );
    }

    #[test]
    fn meta_saved_before_the_feed_date_was_kept_counts_as_current_for_its_day() {
        let old = Meta {
            fetched_on: "2026-12-21".into(),
            rates_date: String::new(),
            tried_at: 5,
        };
        assert!(!due(&old, "2026-12-21", 999_999));
        assert!(due(&old, "2026-12-22", 999_999));
    }

    #[test]
    fn a_failed_try_waits_an_hour_and_keeps_the_saved_rates() {
        let (_d, p) = paths();
        refresh(&p, "2026-12-20", 1000, &|| Ok(XML.to_string()));
        let out = refresh(&p, "2026-12-21", 5000, &|| Err("offline".into()));
        assert_eq!(out, Outcome::Failed("offline".into()));
        assert_eq!(load(&p).unwrap().date(), "2026-12-18");
        let calls = Cell::new(0);
        let count = || {
            calls.set(calls.get() + 1);
            Err("offline".to_string())
        };
        assert_eq!(
            refresh(&p, "2026-12-21", 5000 + 3599, &count),
            Outcome::NotDue
        );
        assert_eq!(calls.get(), 0);
        assert!(matches!(
            refresh(&p, "2026-12-21", 5000 + 3600, &count),
            Outcome::Failed(_)
        ));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_bad_answer_never_replaces_good_rates() {
        let (_d, p) = paths();
        refresh(&p, "2026-12-20", 1000, &|| Ok(XML.to_string()));
        for bad in [
            "<html>captive portal</html>".to_string(),
            "x".repeat(MAX_BYTES + 1),
        ] {
            let out = refresh(&p, "2026-12-21", 100_000, &|| Ok(bad.clone()));
            assert!(matches!(out, Outcome::Failed(_)));
            // Each failed try needs the hour to pass again.
            assert_eq!(load(&p).unwrap().date(), "2026-12-18");
            let _ = save_meta(
                &p,
                &Meta {
                    fetched_on: "2026-12-20".into(),
                    rates_date: "2026-12-20".into(),
                    tried_at: 0,
                },
            );
        }
    }
}
