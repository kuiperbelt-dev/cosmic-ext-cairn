# Cairn changelog

## 0.2.0 (2027-01-01)

- Two currencies without an amount give the exchange rate for 1, to five digits: `usd to eur`, `usd eur` or
  `yen to dollars`.

## 0.1.6 (2026-12-30)

- Buttons and spacing follow the density set in COSMIC.
- Problems are written to the system log.

## 0.1.5 (2026-12-28)

- **+ New** is at the top of the list now.

## 0.1.4 (2026-12-28)

- Dates are written in your desktop's order: "December 25, 2026" or "25 December 2026".
- "days until Dec 25 2027" counts the days. Weeks, months, years, "since" and "between" work too.
- A date taken from the History, or typed with its weekday, is read.
- "a quarter of 80" is 20. The "a" was read as amperes.
- Exact results keep the thousands separators.
- A very large number such as 170! is shown short, as 7.257415615e306.
- A line that is only a percentage, such as "tip 18%", counts in the totals. A discount takes away.
- Keyboard shortcuts and About open beside the calculator where the window has room, and no longer cover it.
- The list of sheets looks like a COSMIC sidebar.
- A "+ New" button in the header makes a new sheet.
- Keyboard shortcuts are grouped in boxes.
- An empty history shows a clearer page.
- "Close window" is gone from the File menu; Ctrl+W still works.
- In a window about 650 wide, the memory keys no longer push the result into the line above them. The history is
  a drawer there now.
- The notepad has Undo and Redo, for each sheet.
- Shortcut keys no longer type their character into a sheet.
- A sheet that is not UTF-8 text opens with its contents. A file that cannot be read is left alone.
- A notepad line that could not be worked out says so, and a total says what it leaves out.
- Money typed with two decimals keeps two in the notepad.
- After a mode is chosen by its key, typing goes there. Escape keeps the cursor where it was.
- A pasted column of numbers is added up, not run together into one number.
- The graph has its own angle unit and starts in radians. Basic shows Rad or Grad where it matters.
- No large 0 where there is no answer.
- In a sheet, Ctrl+C with nothing selected copies the line's result, and "Copied" goes away after two seconds.
- Right-click a sheet to rename, pin or delete it; F2 renames, Delete deletes, Ctrl+F searches. Menu entries that do not apply are gray.
- Long sheet names keep their end.
- Renaming to a name with a slash says why it is refused.
- The date of the exchange rates is written out, such as "June 15, 2026".
- A finished expression without an answer says why where the answer would be.
- Built on the December version of the COSMIC toolkit.
- About has a link to send feedback.
- A new icon. Your history, sheets, settings and a pin in the dock come along.
- Messages in plain words.

## 0.1.3 (2026-12-27)

- Right answers when a term multiplied or divided by a percentage is added: 10 + 200/50% is 410.
- Dividing by an amount with a unit works: 60 km / 2 hours is 30 km / hour.
- The letter x multiplies: 5% x 1000, 3x4, 5 ft x 3 ft.

## 0.1.2 (2026-12-26)

- Double-clicking an entry in a menu no longer closes the app.

## 0.1.1 (2026-12-25)

- Keeps running when its log cannot be written.
- In a narrow window the converter's line keeps the keyboard when the answer appears.
- The notepad wraps a line that does not fit, and each result stays beside its line.
- A date keeps its year in narrow windows: it is written shorter, such as Tue, 23 Feb 2027.
- Long numbers are no longer cut off in the display, the history or the converter. Where the notepad has no room for
  one, it shows in scientific form, with every digit under the sheet while the cursor is on its line.

## 0.1.0 (2026-12-25)

- First version. A calculator with a keypad, a programmer mode, graphs, a converter and a notepad.
- Menus open on every click, also right after another menu was used or closed. Escape closes an open menu.
- Deleting a sheet, clearing the history and removing a graph function happen at once, with Undo.
- Short messages never cover a key or the line being typed.
- In small windows the keys stay large enough to read: the display and the option buttons make room for them.
