<img src="https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-cairn/main/res/dev.kuiperbelt.Cairn.svg" alt="" width="96" align="right">

# Cairn

A calculator and notepad in one. Work line by line and change any number later, plot functions, and convert units and currencies. Has scientific and programmer modes.

[Manual](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/blob/main/docs/MANUAL.md) · [kuiperbelt.dev/cairn](https://kuiperbelt.dev/cairn/) · [What's new](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/blob/main/CHANGELOG.md)

![A notepad sheet with a result at the right of each line](https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-cairn/main/docs/images/notepad.png)

There's a normal keypad too, and the programmer mode has hexadecimal and binary.

## Install

For Pop!_OS, Ubuntu 24.04 or newer, Debian 13, and Fedora 44 and 45, on 64-bit Intel and AMD processors. Cairn is made for COSMIC.

On Pop!_OS, Ubuntu and Debian, add my package source once, and you get updates with the rest of your system:

```sh
wget https://apt.kuiperbelt.dev/kuiperbelt-archive.deb
sudo apt install ./kuiperbelt-archive.deb
sudo apt update
sudo apt install cosmic-ext-cairn
```

After that all my apps are in COSMIC Store too.

On Fedora:

```sh
sudo curl -Lo /etc/yum.repos.d/kuiperbelt.repo \
  https://dnf.kuiperbelt.dev/kuiperbelt.repo
sudo dnf install cosmic-ext-cairn
```

To install without the package source, download the `.deb` from the [releases page](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/releases), open a terminal in that folder and run `sudo apt install ./cosmic-ext-cairn_*_amd64.deb`. The Fedora `.rpm` is on the same page.

## First steps

Press Ctrl+6 for the notepad and type a line. The answer shows at the right.

```
cabinets = $6400
labor 64 hours at $48/hour
subtotal = sum
contingency = 15% of subtotal
total = subtotal + contingency
```

Words around the numbers are fine, and a name you give a line works on the lines below it. The keypad takes units and percent as well: `5 mi to km`, `80 + 15%`.

| Key | Does |
|---|---|
| Ctrl+1 to Ctrl+6 | Basic, Scientific, Programmer, Graphing, Converter, Notepad |
| Ctrl+C | Copy the result |
| Ctrl+N | New sheet, or a new function in Graphing |
| Ctrl+H | History |
| Ctrl+? | All keys |

## Known limits

- Sheets are always in `Documents/Calculator`.
- Programmer mode works with whole numbers of up to 64 bits.
- A graph takes up to eight functions of x. Roots and extrema are not found for functions with units, percent or dates.
- Exchange rates are the European Central Bank's, not what your bank gives you.
- English only.

## Privacy and files

Cairn doesn't collect anything. It downloads the exchange rates from the European Central Bank at most once a day, and nothing you type goes along. Start it with `CAIRN_OFFLINE=1` to stop even that.

| Where | What |
|---|---|
| `~/Documents/Calculator/` | Your sheets, one text file each |
| `~/.config/cairn/` | Settings and graphs |
| `~/.local/share/cairn/` | History and exchange rates |

## Build it yourself

You need a current stable [Rust](https://rustup.rs) and these packages:

```sh
sudo apt install build-essential just pkg-config libxkbcommon-dev libwayland-dev
git clone https://github.com/kuiperbelt-dev/cosmic-ext-cairn
cd cosmic-ext-cairn
just build-release
sudo just install
```

The math is in a library of its own, [calc-engine](https://github.com/kuiperbelt-dev/calc-engine). Its README says [how to change both at once](https://github.com/kuiperbelt-dev/calc-engine#change-it-along-with-your-program).

## Feedback and contributing

My apps don't phone home, so I only know what you tell me. What broke, what's missing, what gets on your nerves? [Send feedback](https://kuiperbelt.dev/feedback/) or open an [issue](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/issues). Tell me if you like something, too.

If you like to tinker, it's all here. Take Cairn apart, build your own version, send me a pull request. [docs/DESIGN.md](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/blob/main/docs/DESIGN.md) explains how it works inside.

## License

[GPL-3.0-or-later](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/blob/main/LICENSE). The package includes some GPL-3.0-only code from COSMIC, so the package as a whole is GPL-3.0. [THIRD-PARTY-LICENSES.md](https://github.com/kuiperbelt-dev/cosmic-ext-cairn/blob/main/THIRD-PARTY-LICENSES.md) lists everything built into it.

COSMIC is a trademark of System76, Inc. Cairn is an independent project and is not affiliated with or endorsed by System76.

This project was written with substantial help from AI coding tools, and reviewed and tested by a human.
