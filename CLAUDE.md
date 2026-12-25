# Cairn

A calculator for the COSMIC desktop, in Rust with libcosmic. Modes: Basic, Scientific, Programmer, Graphing, Converter
and Notepad. All math is done by the engine library calc-engine (a git dependency pinned by tag; README says how to build against a
local checkout); this repository has no math of its own.

- `docs/DESIGN.md`: how it is arranged and why.

## Layout

- `crates/cairn-core`: keypad data, the calculator line, the programmer line (`prog.rs`), the converter (`conv.rs`),
  graphs, history, settings, notepad sheets, storage. No UI types; every rule is unit tested here.
- `crates/cosmic-keylabel`: key names for menus and the shortcuts view, a copy of a crate other apps share. Change the
  original first.
- `src/`: the window. `app.rs` (state, messages, saving) with `app_modes.rs`, `app_graph.rs` and `app_sheets.rs`;
  `view.rs` (header, dialogs, calculator), `keypad.rs`, `keymap.rs` (every global key), and one view file a mode:
  `progview.rs`, `graphpanel.rs`, `convview.rs`, `padview.rs`. Quitting goes through `leave()` in `lib.rs`.
- `tools/e2e.sh`: clicks and keys in a virtual desktop, checked against the saved files.

## Build and check

```sh
cargo build --release
cargo test --workspace
cargo fmt --check
cargo clippy --workspace --all-targets
tools/e2e.sh        # THEME=light for the light theme; needs vdesk and wl-paste
tools/menu-check.py # the menu bar
```

`vdesk`, a virtual desktop helper, is not part of this repository; without it the `tools/` scripts that open a window
stop at once. `cargo test` needs none of it.

## Rules

- **Never open a window, send keys or take screenshots on the live desktop.** `tools/gui-lib.sh` starts a virtual
  desktop with `vdesk`; tests run with a scratch HOME. Never `ydotool`.
- Math belongs in `calc-engine`. If the window needs something it lacks, add it there with tests, in its own commit.
- Theme tokens and libcosmic widgets only: no literal colors, font sizes or radii. Two metrics are mirrored
  from libcosmic, which has no token for either: the notepad line height (`padview::LINE_H`, the body text preset), so
  results stay level with the text, and the plot's label size (`graphview::LABEL_SIZE`, the caption preset). Plot line
  widths and the trace dot scale from the theme's spacing step.
- The display name is the constant `APP_NAME` (and the .desktop and metainfo files). The app id uses underscores.
- Expected values in tests are written by hand. Comments say what the code does now, not its history. American spelling.
- Logs carry timestamps and never hold typed expressions or sheet text.

## Git

Stage explicit paths. No `git add -A`, no amend of shared commits, no `--no-verify`.
