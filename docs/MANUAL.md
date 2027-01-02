# Cairn manual

Cairn is a calculator for the COSMIC desktop. It has six modes: Basic, Scientific, Programmer, Graphing, Converter
and Notepad.

For installing and building, and for where Cairn keeps its files, see the [README](../README.md).

## Contents

- [The window](#the-window)
- [Basic](#basic)
- [Scientific](#scientific)
- [History](#history)
- [Programmer](#programmer)
- [Graphing](#graphing)
- [Converter](#converter)
- [Notepad](#notepad)
- [Exchange rates](#exchange-rates)
- [Narrow windows](#narrow-windows)
- [Keyboard reference](#keyboard-reference)
- [Troubleshooting](#troubleshooting)

## The window

Pick a mode from the tabs in the header, from the View menu, or with Ctrl+1 to Ctrl+6. In a smaller window the tabs
become a list. Cairn opens in the mode you used last.

## Basic

![Basic mode](images/basic.png)

Type an expression, or click the keys. The result shows as you type. Press Enter or `=` to add it to the history.

- Type an operator right after Enter to continue from the answer. `ans` is the last answer.
- You can write units, percent and currencies: `5 mi to km`, `80 + 15%`, `$12 * 3`.
- Two currencies without an amount give the exchange rate for 1: `usd to eur`, `yen to dollars`.
- **Exact** shows fractions and every digit of whole numbers: `1/3` stays `1/3`.
- **M+** and **M−** add the result to the memory or subtract it, **MR** types the memory into the entry, **MC**
  clears it.
- In a large window, the small text in a key's corner is what you can type for it.

## Scientific

![Scientific mode](images/scientific.png)

Scientific adds functions, powers, roots, factorials and combinations.

- **Notation** is normal, scientific or engineering.
- **Angles** is degrees, radians or gradians. Basic shows Rad or Grad when a sine, cosine or tangent uses it.
  The graph has its own setting, radians at first.
- **digits** sets how many significant digits a rounded result shows, from 4 to 12.
- **2nd** swaps the trigonometry keys for their inverses.

## History

The history lists your results by day, newest first.

- Click a result or an expression to put it in the entry.
- The magnifier searches. The trash button clears the history; **Undo** brings it back for a few seconds.
- Ctrl+H shows or hides it.

## Programmer

![Programmer mode](images/programmer.png)

Programmer works on whole numbers. The value shows in hexadecimal, decimal, octal and binary at once.

- Click a base's row to type in that base. Keys for digits the base does not have are off.
- Write `0x`, `0o` or `0b` before a number to give it its own base. In hexadecimal input, `0b` is two digits.
- Choose a word size: Byte (8 bits), Word (16), DWord (32) or QWord (64). Results wrap to the word.
- **Signed** reads the top bit as a minus sign: `200` in a signed byte is `-56`.
- Click a bit to flip it. In a small window, the **Bits** button shows the bits in place of the keys.

Operators: `+ - * /`, `mod`, `and`, `or`, `xor`, `not` (also `& | ~`), `<<`, `>>`, `rol`, `ror` and parentheses.

- `/` and `mod` cut the fraction off.
- `>>` keeps the sign in a signed word.
- A rotate count larger than the word wraps around.

## Graphing

![Graphing mode](images/graphing.png)

Type up to eight functions of `x` in the list. Removing one can be undone for a few seconds.

- Drag the plot to move it. Scroll to zoom, or use the plus and minus buttons.
- Point at a curve to read its value.
- Dots mark roots and crossings (solid) and minima and maxima (rings). Point at one to read it. The
  **Roots and crossings** switch hides them.
- Type a range in the x and y boxes and press **Apply**. **Fit** frames the curves and **Reset** returns to the
  origin.
- A single letter other than `x`, `e` and `pi`, as in `a*sin(x)`, gets a slider with a range and a step you can
  change.

## Converter

![Converter mode](images/converter.png)

Pick a category, type an amount and choose the two units. **Also in** lists the amount in related units.

- You can type the whole conversion in the top field instead: `5 mi to km`, `250 USD to EUR`.
- The arrow button between the cards, or Ctrl+Shift+S, swaps the units.
- The copy buttons copy a value.
- Press Enter to add the conversion to the history.

## Notepad

![Notepad mode](images/notepad.png)

Each line is worked out as you type, and its result shows at the right. Click a result to copy it.

### Sheets

The list at the left holds your sheets. **+ New** at the top of the list or Ctrl+N makes one. Right-click a sheet, or use the
buttons under the list, to pin, rename or delete it. **Undo** in the message that follows brings a deleted sheet back
for a few seconds.

Ctrl+Z and Ctrl+Shift+Z undo and redo changes to a sheet's text.

A line with a number that could not be worked out says **Not worked out**, and a total says what it leaves out.
Plain words are a note and stay unmarked.

Each sheet is a text file in `Documents/Calculator`.

### What a line can be

| Line | Meaning |
|---|---|
| `# Trip` | a heading |
| `// check this` | a comment |
| `Dinner 45 + 12` | math with words around it: the result is 57 |
| `Start: Mar 3 2027 + 10 days` | a label, then math |
| `rent = 1200` | a name you can use on the lines below |
| `ask about the permit` | text: no result |

A name is letters, digits and underscores, and starts with a letter or underscore. `Rent` and `rent` are two
names. A name works only on the lines below it. Setting it again changes it from that line down.

A name or `half` directly before a number is an error, not a multiplication. Write `rent * 12` and
`half of line 2`.

### Totals

- `sum` and `subtotal` add the numbers above, up to the nearest blank line, heading or earlier total.
- `total` adds every number above, leaving out the other total lines.
- A line that is only a percentage counts as that share of the amounts above it: `Dinner 86.40`, `tip 18%`,
  `total` adds the tip.
- Two percentages are each taken of the amounts, not of each other.
- It takes away when it is negative or says `discount`, `off`, `coupon`, `rebate` or `savings`.
- `rate = 5%`, or a label with the word `rate`, only notes a rate and does not count.
- A percentage with no amount above it is left out.

### Referring to other lines

- `above` (or `prev` or `ans`) is the nearest result above.
- `line 3` is the result of line 3. Count every line, including blank ones and headings.

### Percent

| Line | Result |
|---|---|
| `200 - 10%` | 180 |
| `$18 + 15%` | 20.70 USD |
| `25% of 420` | 105 |
| `15% off $80` | 68 USD |
| `50 as a % of 200` | 25% |

### Dates and times

- Give the year: `Mar 3 2027`, `3 March 2027` or `2027-03-03`. `Mar 3` alone is an error.
- `today`, `tomorrow` and `yesterday` work: `today + 3 weeks`.
- One date minus another is a number of days.
- `9:30 to 17:15` (or `until`) is 7 h 45 min. A range that ends earlier than it starts runs past midnight.
- With a minus sign, `17:15 - 9:30`, the smaller time is taken from the larger.

## Exchange rates

Currency conversion uses the European Central Bank's reference rates. They are for information, not the rate a bank
or card gives you.

- Cairn downloads them at most once a day and keeps the last file, so conversion works offline.
- The Converter shows the date of the rates. **Update now** downloads them again.
- Before the first download, converting between two currencies has no result.

## Narrow windows

The history opens as a drawer from the side in a window under about 900 pixels wide (720 in Basic), and the sheet list
under 700. Keyboard shortcuts and About open beside the window's content where there is room for both, and
over it where not. Under 500 the menus fold into one button. The smallest window is 360 by 480.

In a narrow window the notepad wraps long lines, and a date is written shorter, such as Tue, 23 Feb 2027. A number too
long for the results column shows in scientific form; clicking it still copies every digit.

## Keyboard reference

View, Keyboard shortcuts… (Ctrl+?) lists these in the app.

| Keys | Does |
|---|---|
| Ctrl+1 to Ctrl+6 | Basic, Scientific, Programmer, Graphing, Converter, Notepad |
| Enter | Evaluate |
| Backspace | Delete the last character |
| Escape | Clear; in a search, empty it, then leave it |
| Ctrl+Z, Ctrl+Shift+Z | Undo, redo |
| Ctrl+F | Search the sheets or the history |
| F2 | Rename the sheet |
| Delete | Delete the sheet, when no text field has the keyboard |
| Ctrl+C | Copy the result (in Notepad, of the line, when nothing is selected) |
| Ctrl+Shift+C | Copy the expression (in Notepad, the line) |
| Ctrl+Shift+S | Swap units |
| Ctrl+N | New sheet or function |
| Ctrl+H | Show or hide the history |
| Ctrl+E | Exact results on or off |
| Tab, Shift+Tab | Move between controls |
| Ctrl+? | Keyboard shortcuts |
| Ctrl+W | Close the window |
| Ctrl+Q | Quit |

## Troubleshooting

**A currency conversion has no result.** There are no rates yet. Connect to the internet, open the Converter,
choose Currency and press **Update now**.

**A notepad line shows an error for a date.** Add the year.

**A notepad line shows "a name directly before a value".** Put `*` between the name and the number, or write
`half of`.

**A total is smaller than expected.** `sum` stops at a blank line or heading. Use `total` for everything above.

**A number is refused in Programmer mode.** It has more bits than the word. Choose a larger word size.

**Cairn says a file could not be read.** It started without that file and kept it next to the original, with
`.corrupt` added to the name. **Show file** opens the folder.
