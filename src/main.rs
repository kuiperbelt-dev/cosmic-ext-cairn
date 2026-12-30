#![cfg_attr(not(test), warn(clippy::print_stderr, clippy::print_stdout))]

#[macro_use]
mod say;

use cosmic::iced::Size;
use cosmic_ext_cairn::app::{App, DEFAULT_SIZE, Flags};

const USAGE: &str = "usage: cosmic-ext-cairn\n       cosmic-ext-cairn --version | --help";

fn main() {
    if std::env::args_os().len() > 1 {
        cosmic_ext_log::start_quietly("cosmic-ext-cairn", env!("CARGO_PKG_VERSION"));
    } else {
        cosmic_ext_log::start("cosmic-ext-cairn", env!("CARGO_PKG_VERSION"));
    }
    let args: Vec<String> = match std::env::args_os()
        .skip(1)
        .map(|a| a.into_string())
        .collect()
    {
        Ok(a) => a,
        Err(_) => {
            say!("{USAGE}");
            std::process::exit(2);
        }
    };
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            answer!("cosmic-ext-cairn {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h") => {
            answer!("{USAGE}");
            return;
        }
        Some(_) => {
            say!("{USAGE}");
            std::process::exit(2);
        }
        None => {}
    }
    let settings = cosmic::app::Settings::default()
        .size(Size::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1))
        .size_limits(
            cosmic::iced::Limits::NONE
                .min_width(360.0)
                .min_height(480.0),
        );
    if cosmic::app::run_single_instance::<App>(settings, Flags).is_err() {
        cosmic_ext_log::error!("window-stopped", "The window stopped on a fault");
        std::process::exit(1);
    }
}
