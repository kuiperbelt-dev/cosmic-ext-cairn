//! Cairn: a calculator for the COSMIC desktop. The math is in `calc-engine`, the logic in `cairn-core`.

#![cfg_attr(not(test), warn(clippy::print_stderr, clippy::print_stdout))]

#[macro_use]
mod say;
pub mod app;
mod app_graph;
mod app_modes;
mod app_sheets;
mod app_toast;
pub mod convview;
pub mod fl;
pub mod graphpanel;
pub mod graphview;
mod helpview;
mod histview;
pub mod keymap;
pub mod keypad;
mod measure;
mod menus;
mod message;
mod named;
pub mod padview;
mod progview;
pub mod rates_net;
pub mod sheetview;
mod toastview;
mod unsaved;
pub mod view;

/// The name shown to people. The .desktop and metainfo files carry it too.
pub const APP_NAME: &str = "Cairn";

/// The application id, also the D-Bus name of the single running window. libcosmic turns the id into an object
/// path by replacing dots with slashes and does not replace hyphens, which a path may not hold, so the id uses
/// underscores.
pub const APP_ID: &str = "io.github.prestonbrown.cosmic_ext_cairn";

/// Local time of day with milliseconds, for log lines.
pub fn clock() -> String {
    chrono::Local::now().format("%H:%M:%S%.3f").to_string()
}

/// Seconds since 1970.
pub fn now() -> u64 {
    chrono::Local::now().timestamp().max(0) as u64
}

/// The local zone's distance from UTC in seconds at a moment (seconds since 1970).
pub fn offset_at(time: u64) -> i64 {
    use chrono::{Offset, TimeZone};
    chrono::Local
        .timestamp_opt(time as i64, 0)
        .single()
        .map_or(0, |t| i64::from(t.offset().fix().local_minus_utc()))
}

/// Whether a closed surface ends the app. libcosmic reports every surface that closes, popup menus included, so
/// only the main window counts. With no main window known, any close does.
pub fn closing_ends_app(
    closed: cosmic::iced::window::Id,
    main: Option<cosmic::iced::window::Id>,
) -> bool {
    main.is_none_or(|m| m == closed)
}

/// Ends the process once everything is saved. Closing the toolkit's event loop instead frees the Wayland connection
/// while the toolkit's own Wayland thread may still be destroying its popups and cursors on it, which crashes.
pub fn leave() -> ! {
    std::process::exit(0)
}

/// Replaces the default panic output with the time and place only.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        match info.location() {
            Some(l) => say!("{} panic at {}:{}", clock(), l.file(), l.line()),
            None => say!("{} panic at an unknown place", clock()),
        };
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_closing_does_not_end_the_app() {
        use cosmic::iced::window::Id;
        let main = Id::unique();
        let popup = Id::unique();
        assert!(closing_ends_app(main, Some(main)));
        assert!(!closing_ends_app(popup, Some(main)));
        assert!(closing_ends_app(popup, None));
    }

    #[test]
    fn the_app_id_has_no_hyphens() {
        assert!(!APP_ID.contains('-'));
    }
}
