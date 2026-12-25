# Cairn

A calculator for the COSMIC desktop. It has a keypad, a programmer mode, graphs, a unit and currency converter and a
notepad where each line is worked out as you type.

![Cairn in Basic mode](docs/images/basic.png)

## What it does

- Basic and Scientific: a keypad, a line you can type into and a history.
- Programmer: hexadecimal, decimal, octal and binary at once, word sizes of 8 to 64 bits, bit operations.
- Graphing: up to eight functions of x with pan, zoom, roots, crossings and sliders.
- Converter: length, currency, area, data, energy, fuel economy, mass, pressure, speed, temperature, time, volume
  and angle.
- Notepad: sheets of text with names, totals, line references, percent, dates and time ranges.

The [manual](docs/MANUAL.md) describes each mode.

## Install

Download the `.deb` from the [releases page](https://github.com/prestonbrown/cosmic-ext-cairn/releases) and install it:

```sh
sudo apt install ./cosmic-ext-cairn_*_amd64.deb
```

The package is built on Ubuntu 24.04 for 64-bit Intel and AMD processors. `sudo apt remove cosmic-ext-cairn` removes it.

### From source

Building needs a current stable Rust, `just`, `pkg-config` and the libxkbcommon and Wayland development files. Cargo
fetches the math library, [calc-engine](https://github.com/prestonbrown/calc-engine), with the other dependencies.

```sh
just build-release
sudo just install
```

`sudo just uninstall` removes it.

## Keys

Ctrl+1 to Ctrl+6 pick the mode, Enter evaluates, Ctrl+C copies the result and Ctrl+? lists every shortcut. The
[manual](docs/MANUAL.md#keyboard-reference) has the full table.

## Where data is stored

| Path | Holds |
|---|---|
| `~/.config/cairn/settings.json` | the mode, options, memory, open and pinned sheets |
| `~/.config/cairn/graph.json` | the graphed functions and the view |
| `~/.local/share/cairn/history.json` | the newest 500 results |
| `~/.local/share/cairn/rates.xml`, `rates.json` | the exchange rates and when they were downloaded |
| `~/Documents/Calculator/` | notepad sheets, one text file each |

## What it connects to

One address, `https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`, for the European Central Bank's
exchange rates: at most once a day, and when you press **Update now**. Nothing you type is sent. Set
`CAIRN_OFFLINE=1` to stop all downloads.

## Known limits

- English only.
- Notepad sheets are always in `Documents/Calculator`.
- Graphs have no pinch zoom. Roots and extrema are not found for functions that use units, percent or dates.
- Programmer mode works on whole numbers of up to 64 bits.

## Building and testing

```sh
cargo build --release
cargo test --workspace
tools/e2e.sh        # clicks and keys in a virtual desktop; needs vdesk and wl-paste
```

`vdesk`, a virtual desktop helper, is not part of this repository; without it the scripts in `tools/` that open a
window stop at once. `cargo test` needs none of it.

### Working on the engine too

To build against a local checkout of calc-engine, put this in a `.cargo/config.toml` in the folder above both
checkouts. `just package` removes the one inside this repository, so do not put it there.

```toml
[patch."https://github.com/prestonbrown/calc-engine"]
calc-engine = { path = "calc-engine/crates/calc-engine" }
```

Cargo then rewrites `Cargo.lock`, and `--locked` builds fail. Commit neither the patch nor that change.

## License

GPL-3.0-or-later. The libraries Cairn is built from are listed in [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md);
three of them are GPL-3.0-only, so the built program is distributed under GPL-3.0.

COSMIC is a trademark of System76, Inc.; this is an independent project.
