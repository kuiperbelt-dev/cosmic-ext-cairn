# Cairn design

Cairn is a calculator for the COSMIC desktop. This file says how the code is arranged.

## Modes

- **Basic**: entry line, big result, keypad, history pane. The entry is a text field: type anywhere in the window, or
  click keys. Enter evaluates, Esc clears, Ctrl+C copies the result, Ctrl+Shift+C the expression.
- **Scientific**: the same plus notation (normal, scientific, engineering), angle unit (degrees, radians, gradians), digits
  (4 to 12) and a second page of inverse trig keys.
- **Programmer**: an integer line at a word size (`cairn-core::Programmer`), shown in four bases with the bits below.
  Picking a base row makes it the input base and keys for digits it lacks are off. History entries carry the base
  prefixes, so they read the same whatever the base is later.
- **Converter**: a category, an amount and two units, plus a typed line that stays in step with them
  (`cairn-core::ConvState`). The unit catalog and the conversion are the engine's.
- **Graphing**: up to eight functions of x (`Graph`), each with a theme color and a show/hide dot. The plot is a canvas
  (`graphview.rs`): drag pans, the wheel zooms about the pointer, the buttons zoom about the middle or show the origin.
  Axis marks fall on 1, 2 or 5 times a power of ten. Pointing near a curve traces it: a dot and `f1  x = .., y = ..`.
  The view is a center and one scale for both axes, so a resize shows more or less plane and nothing is stretched.
  Samples come from `calc_engine::sample`, one per pixel of width, and are kept until the view, a function, the angle
  unit, a slider or the size changes.
  A one-letter name other than x, e and pi that nothing defines is a parameter: its function gets a slider (value,
  range, step; saved with the function). Roots, minima, maxima and intersections of the visible functions are
  dots (solid: roots and crossings, ring: extrema); pointing at one reads it, clicking pins the reading, the
  "Roots and crossings" switch hides them. The x and y fields type the visible range; Fit frames the curves in y,
  Reset shows the origin. A typed range gives the axes separate scales (`View::yscale`, 1 unless typed or fitted).
- **Notepad**: sheets of text, listed at the left under **+ New** (search, pinned, recent). Each line is worked out by the engine; results sit in a right column level with their
  lines. Names, `sum`, `above`, `line N` and percent forms are the engine's rules.

## Layout

Widths under 500 fold the menus into one button (one flat list) and the modes into a dropdown; under 960 the mode tabs
are a dropdown; history is a drawer under 720 (Basic) or 900 (Scientific, Programmer); the sheet list is a drawer and
the graph's lists sit under the plot below 700. Keys keep their proportions: the keypad is sized from the room left
and capped, and corner hints are dropped from small keys.

In a short window the keys come first (`cairn-core::layout`). What is above them takes its compact form while keys
would be under 40 high: a display of entry, result and memory keys, and the notation, angle and word choices as one
line of lists. As the window grows the display, then the tape, then the option buttons return, and the keys never
shrink for it. Short windows also allow wider keys (2 times the height below 500, easing to 1.5 at 600), and the gap
between keys narrows with the room. The programmer's narrow keypad is six columns where it has the height and eight
where it does not; the bits have a page of their own when they would leave keys under 30 high.

Text that may not fit is measured with the shaper that draws it (`src/measure.rs`). The display and the converter's
answer step down through the title sizes, a date taking its short form first. The notepad wraps its lines and gives each
result the height of its line; `cairn-core::fit` decides the results column's width and each result's form.

## Parts

- `calc-engine` parses and evaluates. Cairn hands it text and an option set and shows `Answer.text`.
- `cairn-core::Calc` holds the entry, the last committed expression, `ans` and the history. It evaluates after every
  change so the window only reads `Calc::display()`.
- `cairn-core::Sheet` wraps the engine's incremental `Notepad` and adds the colors of each line (dim words, names,
  headings, comments) as byte ranges.
- `cairn-core::graph` holds the functions, the view, sampling, axis marks and tracing as plain numbers.
- `cairn-core::sheets` lists, creates, renames, deletes and searches the `.txt` files of a folder, and moves the
  first version's single sheet into it.
- `cairn-core::rates` keeps the ECB rates file and decides when a download is allowed; the fetch is passed in.
  `src/rates_net.rs` is the only network code.
- `cairn-core::store` writes settings, history, graph and sheets through a temporary file and a rename.

## Currency rates

Source: the European Central Bank's euro foreign exchange reference rates,
`https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`. No account or key. The ECB's terms allow free reuse
with the source named; the rates are reference rates, not for transactions. The app downloads the file at most once
a local day (after a failure it waits an hour), only when the file passes the parser, and keeps it as
`~/.local/share/cairn/rates.xml`. Offline, the saved file is used and results show "Rates from DATE". A conversion
with no rates says so. `CAIRN_OFFLINE=1` stops all downloads (the GUI tests set it).

## Saved state (rebuilds on reload)

| File | Holds |
|---|---|
| `~/.config/cairn/settings.json` | mode, notation, angle, digits, exact, history pane, memory, open sheet, pinned sheets, word, base, converter |
| `~/.config/cairn/graph.json` | the functions (text, shown or hidden) and the view |
| `~/.local/share/cairn/history.json` | newest 500 entries: expression, result, clipboard text, time |
| `~/.local/share/cairn/rates.xml`, `rates.json` | the ECB file and when it was fetched |
| `~/Documents/Calculator/NAME.txt` | one sheet each, plain text, no results; results are worked out again on open |
| `~/.local/share/cairn/undo/N.json` | what was just deleted, while its Undo is offered |

A toast is drawn over something already there (`src/toastview.rs`), so nothing moves when it comes or goes: the foot of
an open side drawer, else the foot of the History pane, else the mode's readout (the display between the entry and the
memory keys, the programmer's base rows, the plot, the converter's page, or the notepad's page at the end away from
the cursor). It never lies on a key.

A deletion happens at once and is written to `undo/` first (`cairn-core::undo`). The file goes when the toast closes,
expires or gives way to another deletion, and on a normal quit. One still there at start belongs to a run that ended
early, and what it holds is put back.

History entries carry their own timestamp; day headings are computed from it and the local offset at draw time.

## Look

libcosmic widgets and theme tokens only. Keys are `button::custom` with the standard, suggested and destructive
classes, so density, corner roundness, accent and dark/light follow the theme. The software renderer is used (no wgpu).

## Not done yet

A user-chosen sheets folder; "Open in Calculator" from Sextant and a shared history file.
