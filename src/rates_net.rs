//! Downloading the rates file. The only network code in the app: one GET of the ECB's daily file.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cairn_core::rates::{self, ECB_URL, MAX_BYTES};
use cairn_core::store::Paths;
use calc_engine::Rates;

/// Whether the last download failed, so that the log says it once.
static FAILING: AtomicBool = AtomicBool::new(false);

/// Set this variable to keep the app from touching the network (tests do).
pub const OFFLINE_VAR: &str = "CAIRN_OFFLINE";

pub fn offline() -> bool {
    std::env::var_os(OFFLINE_VAR).is_some()
}

fn download() -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut resp = agent
        .get(ECB_URL)
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let mut text = String::new();
    resp.body_mut()
        .as_reader()
        .take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("download failed: {e}"))?;
    Ok(text)
}

/// The download did not happen; the reason is in the log.
#[derive(Clone, Copy, Debug)]
pub struct Failed;

/// Fetches when a download is allowed today, or at once when `asked`. Runs on a worker thread. Returns new rates
/// if there are any, or an error when the download failed.
pub fn refresh_blocking(
    paths: &Paths,
    today: &str,
    now: u64,
    asked: bool,
) -> Result<Option<Rates>, Failed> {
    if offline() {
        return Err(Failed);
    }
    let outcome = if asked {
        rates::download(paths, today, now, &download)
    } else {
        rates::refresh(paths, today, now, &download)
    };
    match outcome {
        rates::Outcome::Updated(r) => {
            if FAILING.swap(false, Ordering::Relaxed) {
                cosmic_ext_log::info!("rates-back", "The exchange rates are updated again");
            }
            cosmic_ext_log::debug!("rates", "rates updated to {}", r.date());
            Ok(Some(r))
        }
        rates::Outcome::NotDue => Ok(None),
        rates::Outcome::Failed(_) => {
            if !FAILING.swap(true, Ordering::Relaxed) {
                cosmic_ext_log::warning!("rates-failed", "The exchange rates could not be updated");
            };
            Err(Failed)
        }
    }
}
