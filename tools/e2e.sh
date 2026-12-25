#!/bin/bash
# End to end in a virtual desktop: real clicks (vinput.py) and keys on the real window, checked against the files
# the app saves (history.json, settings.json, the notepad sheet). Never touches the live desktop or home.
#
#   tools/e2e.sh        BIN defaults to the release build (the frame-cost budget is for an optimized build; a debug
#                       build spends about 250 ms of CPU a frame and fails it); SHOT_DIR keeps screenshots (default
#                       target/shots); THEME=light
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export VDESK_NAME=${VDESK_NAME:-cairne2e}
export BIN=${BIN:-$(dirname "$HERE")/target/release/cosmic-ext-cairn}
. "$HERE/gui-lib.sh"
gui_init
SHOT_DIR=${SHOT_DIR:-$GUI_REPO/target/shots}
mkdir -p "$SHOT_DIR"
THEME=${THEME:-dark}

PASS=0
FAILS=0
ok() { PASS=$((PASS + 1)); gsay "ok: $*"; }
bad() { FAILS=$((FAILS + 1)); gsay "FAIL: $*"; }
check() { local d=$1; shift; if "$@"; then ok "$d"; else bad "$d"; fi; }
is() { [ "$1" = "$2" ] || { gsay "  got [$1] want [$2]"; return 1; }; }

vd_start 1100x720
home_init "$THEME"
pointer_start 1100 720

HIST=$HOME_DIR/.local/share/cairn/history.json
SET=$HOME_DIR/.config/cairn/settings.json
DOCS=$HOME_DIR/Documents/Calculator
PAD=$DOCS/Notepad.txt
GRAPH=$HOME_DIR/.config/cairn/graph.json
UNDO_DIR=$HOME_DIR/.local/share/cairn/undo
# Where the toast's button is at 1100x720: at the foot of the History pane, of the plot, or of the notepad's page.
UNDO_HISTORY="838 671" UNDO_FUNCTION="798 675" UNDO_SHEET="753 630" RETRY="741 630" SHOW_FILE="742 630"
# The app's own process: the one running BIN, not the shell that started it.
app_pid() {
    local p
    for p in $(pgrep -f "$BIN"); do [ "$(readlink "/proc/$p/exe")" = "$(readlink -f "$BIN")" ] && echo "$p"; done
}
# The first version's single sheet and a saved set of rates: the app moves the sheet and reads the rates.
mkdir -p "$HOME_DIR/.local/share/cairn/sheets"
printf 'legacy = 5\nlegacy * 2' > "$HOME_DIR/.local/share/cairn/sheets/Notepad.txt"
printf "<?xml version='1.0'?><Envelope><Cube><Cube time='2026-12-18'><Cube currency='USD' rate='1.25'/></Cube></Cube></Envelope>" > "$HOME_DIR/.local/share/cairn/rates.xml"

# The newest history entry as "expr=result", and the entry count.
last() { python3 -I -c 'import json,sys; h=json.load(open(sys.argv[1])); print(h[-1]["expr"]+"="+h[-1]["result"])' "$HIST" 2> /dev/null; }
count() { python3 -I -c 'import json,sys; print(len(json.load(open(sys.argv[1]))))' "$HIST" 2> /dev/null || echo 0; }
setting() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$SET" "$1" 2> /dev/null; }
settle() { sleep 1; }
# eventually SECONDS DESC CMD ARGS...: the command must succeed within the time; the app answers a click a moment
# after it, more slowly when the machine is busy.
eventually() {
    local limit=$1 d=$2; shift 2
    for _ in $(seq $((limit * 4))); do "$@" 2> /dev/null && { ok "$d"; return; }; sleep 0.25; done
    "$@" || true
    bad "$d"
}
is_last() { is "$(last)" "$1"; }
is_setting() { is "$(setting "$1")" "$2"; }
is_count() { is "$(count)" "$1"; }
is_close() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a - b < 0.01 && b - a < 0.01) }'; }
is_less() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a < b) }'; }
is_greater() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }'; }
gis_close() { is_close "$(gfield "$1")" "$2"; }
gis_less() { is_less "$(gfield "$1")" "$2"; }
gis_greater() { is_greater "$(gfield "$1")" "$2"; }
is_graph_count() { is "$(gfield n)" "$1"; }
is_file() { is "$(cat "$1" 2> /dev/null)" "$2"; }
is_pad() { is "$(cat "$PAD" 2> /dev/null)" "$1"; }

app_start "$WORK/app.log"
sleep 3
check "the window starts in Basic mode" grep -q 'started in Basic' "$WORK/app.log"

# Basic keypad columns and rows at 1100x720.
C1=63 C2=166 C3=268 C4=371
R0=311 R1=383 R2=456 R3=528 R4=600 R5=673
# 7 x 6 =
click $C1 $R2; click $C4 $R2; click $C3 $R3; click $C4 $R5; settle
eventually 8 "keypad clicks 7 x 6 = give 42 in the history" is_last "7×6=42"

# Typing works like a text field. Typed * becomes the multiplication sign.
typ "9*9"; keys Return; settle
eventually 8 "typing 9*9 and Enter gives 81" is_last "9×9=81"
typ "2+3"; keys Return; settle
eventually 8 "typing 2+3 and Enter gives 5" is_last "2+3=5"

# An operator after = continues from the answer.
click $C4 $R4; click $C1 $R4; click $C4 $R5; settle
eventually 8 "+ 1 = after an answer continues from it" is_last "ans+1=6"

# The history list: newest first. Its first result button is at the top of the list.
H_RES=770 H_EXPR=770
n=$(count)
settle; click $H_RES 193; settle; click $C4 $R4; click $C1 $R4; click $C4 $R5; settle
eventually 8 "clicking a history result puts it in the entry" is_last "6+1=7"
settle; click $H_EXPR 158; settle; click $C4 $R5; settle
check "clicking a history expression puts it back in the entry" is "$(last)" "6+1=7"
check "each = added one entry" is "$(count)" "$((n + 2))"

# Backspace and Escape.
typ "123"; click $C2 $R0; keys Return; settle
eventually 8 "Backspace removes the last digit" is_last "12=12"
n=$(count)
typ "5+"; keys Escape; keys Return; settle
check "Escape clears the entry; Enter then adds nothing" is "$(count)" "$n"

# A failed Enter keeps the text and records nothing.
typ "1/0"; keys Return; settle
check "division by zero is not recorded" is "$(count)" "$n"
click $C1 $R0; settle   # C

# Menus: opening and closing one leaves the app running.
click 78 23; click 400 170; settle
check "the app runs after a menu opens and closes" app_alive

# Clearing the history happens at once, and the toast's Undo brings it back.
n=$(count)
check "there is a history to clear" test "$n" -gt 0
click 78 23; click 117 204
eventually 5 "Edit, Clear history empties the history at once" is_count 0
shot "$SHOT_DIR/clear-history-$THEME.png"
click $UNDO_HISTORY; settle
eventually 5 "Undo brings the history back" is_count "$n"
check "the kept copy is gone" test -z "$(ls -A "$UNDO_DIR")"

# Ctrl+C copies the result, Ctrl+Shift+C the expression.
click 78 23; click 400 170
settle; typ "6*7"; settle
vi "chord ctrl+c"; sleep 0.5
eventually 5 "Ctrl+C copies the result" is "$(clip)" "42"
vi "chord ctrl+shift+c"; sleep 0.5
eventually 5 "Ctrl+Shift+C copies the expression" is "$(clip)" "6×7"
click $C1 $R0; settle
click $C1 $R0; settle

# Memory keys: M+ adds the result, MR inserts it, M- subtracts, MC clears.
MC_X=117 MR_X=178 MP_X=239 MM_X=300 MEM_Y=232
typ "6*7"; settle; click $MP_X $MEM_Y; settle
eventually 8 "M+ stores the result" is_setting memory 42.0
click $C1 $R0; settle; click $MR_X $MEM_Y; keys Return; settle
eventually 8 "MR inserts the memory into the entry" is_last "42=42"
typ "2"; settle; click $MM_X $MEM_Y; settle
eventually 8 "M- subtracts the result" is_setting memory 40.0
click $C1 $R0; click $MC_X $MEM_Y; settle
eventually 8 "MC clears the memory" is_setting memory None

# Currency: the saved rates (2026-12-18, 1.25 USD per EUR) work without a network.
typ "€100 in USD"; keys Return; settle
eventually 8 "a currency conversion uses the saved rates" is_last "€100 in USD=125 USD"

# Mode tabs and settings.
click 383 23; settle
eventually 8 "the Scientific tab is saved" is_setting mode Scientific
shot "$SHOT_DIR/dbg.png"
# sin( 3 0 ) =  in degrees
sleep 2; click 53 420; sleep 0.6; click 640 548; sleep 0.6; click 514 612; sleep 0.6; click 389 612; sleep 0.6; click 681 677; settle
eventually 8 "sin(30) in degrees is 0.5" is_last "sin(30)=0.5"
click 388 677; settle
eventually 8 "the deg key switches to radians" is_setting angle Radians
click 388 677; settle
# Exact: 1/3
click 710 280
typ "1/3"; keys Return; settle
eventually 8 "exact shows 1/3" is_last "1÷3=1/3"
click 710 280; settle
eventually 8 "the Exact button toggles" is_setting exact False
shot "$SHOT_DIR/scientific-$THEME.png"

# Graphing: drag pans, the wheel zooms, functions are edited and kept. The view is stored as centre and scale.
gfield() { python3 -I -c 'import json,sys; g=json.load(open(sys.argv[1])); v=g["view"]; print({"cx":v["cx"],"cy":v["cy"],"ppu":v["ppu"],"yscale":v.get("yscale",1),"n":len(g["curves"]),"e0":g["curves"][0]["expr"] if g["curves"] else ""}[sys.argv[2]])' "$GRAPH" "$1" 2> /dev/null; }
click 643 23; settle
eventually 8 "the Graphing tab is saved" is_setting mode Graphing
sleep 1; shot "$SHOT_DIR/graph-start-$THEME.png"
# The plot is the area right of the function list; the middle is about (715, 385).
vi "move 690 400"; vi "move 700 400"; sleep 0.4; vi down; sleep 0.2; vi "move 750 400"; sleep 0.1; vi "move 800 400"; sleep 0.2; vi up; settle
eventually 8 "dragging 100 pixels right moves the centre 2.5 units left" gis_close cx -2.5
# The same drag with no pauses: the press and the moves reach the app together, in one batch of events.
vi "move 700 400"; sleep 0.4; printf 'down\nmove 750 400\nmove 800 400\nup\n' >&9; settle
eventually 8 "a drag sent all at once moves the centre the whole way" gis_close cx -5
vi "move 700 400"; sleep 0.3; vi "scroll -2"; settle
eventually 8 "scrolling up zooms in" gis_greater ppu 40
vi "scroll 2"; settle
eventually 8 "scrolling down zooms back out" gis_close ppu 40
click 1048 167; settle
eventually 8 "the plus button zooms in by one step" gis_greater ppu 50
click 1048 247; settle
eventually 8 "the reset button shows the origin again" gis_close cx 0
vi "chord ctrl+n"; settle; typ "x^2"; settle
eventually 8 "Ctrl+N adds a function and typing fills it" is_graph_count 2
click 305 81; settle
eventually 8 "the remove button drops a function" is_graph_count 1
shot "$SHOT_DIR/graph-removed-$THEME.png"
click $UNDO_FUNCTION; settle
eventually 8 "Undo puts the function back" is_graph_count 2
click 305 81; settle
eventually 8 "and it can be removed again" is_graph_count 1
click 1048 120; click 1048 120; click 1048 167; settle
vi "move 700 300"; sleep 0.5
shot "$SHOT_DIR/graph-$THEME.png"
# Frame cost: a long drag, counting frames drawn and the CPU the process used meanwhile.
cpu() { awk '{print $14+$15}' /proc/$1/stat; }
APP_REAL=$(app_pid)
[ -n "$APP_REAL" ] || gdie "no process runs $BIN"
c0=$(cpu "$APP_REAL"); l0=$(grep -c "plot drawn" "$WORK/app.log")
vi "move 600 400"; vi down
for i in $(seq 1 150); do echo "move $((600 + (i % 40) * 6)) $((400 + (i % 25) * 4))" >&9; sleep 0.02; done
vi up; sleep 1
c1=$(cpu "$APP_REAL"); l1=$(grep -c "plot drawn" "$WORK/app.log")
frames=$((l1 - l0)); ticks=$((c1 - c0))
gsay "drag: $frames frames, $ticks cpu ticks (10 ms each)"
check "the drag drew frames" test "$frames" -gt 20
check "each frame costs under 16 ms of CPU" test $((ticks * 10)) -lt $((frames * 16))
worst=$(grep "plot sampled" "$WORK/app.log" | sed 's/.* in \([0-9.]*\) ms/\1/' | sort -n | tail -1)
gsay "slowest sampling: $worst ms"
check "sampling stays under 16 ms" awk -v w="$worst" 'BEGIN { exit !(w < 16) }'

# Sliders: a letter other than x gets one; dragging it redraws live, and what it holds is saved.
pfield() { python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1]))["curves"][0]["params"]; print(p[int(sys.argv[2])][sys.argv[3]] if p else "")' "$GRAPH" "$1" "$2" 2> /dev/null; }
is_param() { is "$(pfield "$1" "$2")" "$3"; }
pis_greater() { is_greater "$(pfield "$1" "$2")" "$3"; }
click 548 64; settle
click 180 81; vi "chord ctrl+a"; typ "a*sin(x)"; settle
eventually 8 "a free letter in a function gets a slider" is_param 0 name a
click 1048 247; settle
shot "$SHOT_DIR/graph-sliders-$THEME.png"
# The slider for a sits at y 120 from x 70 to 244; its value 1 is a little right of the middle.
LOG0=$(wc -l < "$WORK/app.log")
c0=$(cpu "$APP_REAL"); l0=$(grep -c "plot drawn" "$WORK/app.log")
vi "move 160 120"; vi "move 166 120"; sleep 0.3; vi down
for i in $(seq 1 100); do echo "move $((166 + i * 20 / 100)) $((120 + (i % 3)))" >&9; sleep 0.02; done
vi up; sleep 1
c1=$(cpu "$APP_REAL"); l1=$(grep -c "plot drawn" "$WORK/app.log")
frames=$((l1 - l0)); ticks=$((c1 - c0))
gsay "slider drag: $frames frames, $ticks cpu ticks"
eventually 8 "dragging the slider raises a" pis_greater 0 value 2
check "the slider drag drew frames" test "$frames" -gt 20
check "each slider frame costs under 16 ms of CPU" test $((ticks * 10)) -lt $((frames * 16))
worst=$(tail -n +"$LOG0" "$WORK/app.log" | grep "plot sampled" | sed 's/.* in \([0-9.]*\) ms/\1/' | sort -n | tail -1)
worstp=$(tail -n +"$LOG0" "$WORK/app.log" | grep "points found" | sed 's/.* in \([0-9.]*\) ms/\1/' | sort -n | tail -1)
gsay "slider drag, slowest sampling: $worst ms, slowest points: $worstp ms"
check "sampling and points stay under 16 ms" awk -v a="$worst" -v b="$worstp" 'BEGIN { exit !(a + b < 16) }'

# Points of interest: sin crosses zero at pi; clicking that dot names it in the log.
click 1048 247; settle
vi "move 830 423"; vi "move 840 423"; sleep 0.4; shot "$SHOT_DIR/graph-hover-$THEME.png"
vi down; vi up; sleep 0.5
eventually 8 "clicking the root of sin at pi picks it" grep -q "picked root at x=3.14159" "$WORK/app.log"
click 1048 247; settle
# The first hump of a*sin(x) peaks at x = pi/2 (pixel 714.5 + 62.8), a units up at 40 pixels a unit from y 423.
TOP=$(awk -v a="$(pfield 0 value)" 'BEGIN { printf "%d", 423 - a * 40 }')
vi "move 770 $TOP"; vi "move 777 $TOP"; sleep 0.3; vi down; vi up
eventually 8 "clicking the top of the first hump picks a maximum" grep -q "picked maximum at x=1.5707" "$WORK/app.log"

# A typed range: the fields set the view; Fit frames the curve; Reset goes back.
click 408 109; vi "chord ctrl+a"; typ "0"
click 515 109; vi "chord ctrl+a"; typ "4"
click 626 109; vi "chord ctrl+a"; typ "-1"
click 733 109; vi "chord ctrl+a"; typ "9"; keys Return; settle
eventually 8 "a typed range centers the view on the middle of x" gis_close cx 2
eventually 8 "a typed range centers the view on the middle of y" gis_close cy 4
eventually 8 "the typed x range sets the horizontal scale" gis_greater ppu 150
eventually 8 "the axes have different scales after a typed range" gis_less yscale 0.5
shot "$SHOT_DIR/graph-range-$THEME.png"
click 885 109; settle
eventually 8 "Fit moves the middle of y to the curve" gis_less cy 3
click 955 109; settle
eventually 8 "Reset shows the origin at the start scale" gis_close ppu 40
eventually 8 "Reset gives both axes the same scale again" gis_close yscale 1

# Notepad. The first version's sheet was moved into the sheets folder with its text intact.
click 890 23; settle
eventually 8 "the Notepad tab is saved" is_setting mode Notepad
check "the first version's sheet moved to the sheets folder" is "$(cat "$PAD" 2> /dev/null)" $'legacy = 5\nlegacy * 2'
check "the old file is gone" test ! -e "$HOME_DIR/.local/share/cairn/sheets/Notepad.txt"
click 500 400; vi "chord ctrl+end"
keys Return; typ "rent = 1200"; keys Return; typ "rent * 12"; keys Return; typ "sum"
eventually 10 "typing is written to the sheet file" is_pad $'legacy = 5\nlegacy * 2\nrent = 1200\nrent * 12\nsum'
shot "$SHOT_DIR/notepad-$THEME.png"
# A result is copied by clicking it: line 4 is rent * 12 = 14,400 (copied without grouping).
click 1040 138; sleep 0.5
eventually 5 "clicking a notepad result copies it" is "$(clip)" "14400"

# Sheets: new, rename, switch, pin, delete. The sidebar's buttons are at the bottom: pin, rename, delete.
SIDE_PIN=49 SIDE_REN=89 SIDE_DEL=129 SIDE_Y=675
vi "chord ctrl+n"; settle
eventually 8 "Ctrl+N makes a new sheet and opens it" is_setting sheet "Untitled"
check "the new sheet is a file" test -e "$DOCS/Untitled.txt"
# The old name is selected, so typing replaces it.
click $SIDE_REN $SIDE_Y; sleep 1; typ "Lisbon trip"; keys Return; settle
eventually 8 "renaming moves the file" test -e "$DOCS/Lisbon trip.txt"
check "the old name is gone" test ! -e "$DOCS/Untitled.txt"
eventually 8 "the open sheet is the renamed one" is_setting sheet "Lisbon trip"
click 700 100; typ "flights = 400"
eventually 8 "text typed after a rename goes to the renamed file" is_file "$DOCS/Lisbon trip.txt" "flights = 400"
click $SIDE_PIN $SIDE_Y; settle
eventually 8 "pinning is saved" is_setting pinned "['Lisbon trip']"
shot "$SHOT_DIR/sheets-$THEME.png"
# Pinned sheets come first: Lisbon trip, then Notepad. Open Notepad again.
click 100 268; settle
eventually 8 "clicking a sheet in the list opens it" is_setting sheet Notepad
click $SIDE_REN $SIDE_Y; sleep 1; vi "chord ctrl+a"; typ "Lisbon trip"; keys Return; settle
check "renaming onto a taken name is refused" test -e "$DOCS/Notepad.txt"
shot "$SHOT_DIR/rename-taken-$THEME.png"
keys Escape; settle
NOTEPAD_TEXT=$(cat "$PAD")
click $SIDE_DEL $SIDE_Y
eventually 8 "deleting removes the file at once" test ! -e "$DOCS/Notepad.txt"
eventually 8 "and opens another sheet" is_setting sheet "Lisbon trip"
shot "$SHOT_DIR/delete-$THEME.png"
click $UNDO_SHEET; settle
eventually 8 "Undo brings the sheet back with its text" is_pad "$NOTEPAD_TEXT"
eventually 8 "and opens it" is_setting sheet Notepad
# A delete still on offer when the app dies is put back at the next start.
click $SIDE_DEL $SIDE_Y; settle
eventually 8 "the sheet is deleted again" test ! -e "$DOCS/Notepad.txt"
kill -9 "$(app_pid)"; wait "$APP_PID" 2> /dev/null
app_start "$WORK/app-killed.log"; sleep 3
eventually 8 "after a kill the deleted sheet is back" is_pad "$NOTEPAD_TEXT"
click 100 268; settle
eventually 8 "it opens from the list" is_setting sheet Notepad
# Closing the window finishes the delete.
click $SIDE_DEL $SIDE_Y; settle
vi "chord ctrl+q"; wait "$APP_PID"
check "after a normal quit the sheet stays deleted" test ! -e "$DOCS/Notepad.txt"
check "and no copy is kept" test -z "$(ls -A "$UNDO_DIR")"
app_start "$WORK/app-after.log"; sleep 3
check "it is still gone after a restart" test ! -e "$DOCS/Notepad.txt"

# A failed save warns at once, keeps the user where they are and asks before leaving.
OPEN_SHEET=$(setting sheet)
chmod a-w "$DOCS"
click 700 100; vi "chord ctrl+end"; keys Return; typ "tmp = 1"; sleep 2
shot "$SHOT_DIR/save-failed-toast-$THEME.png"
chmod u+w "$DOCS"; click $RETRY
eventually 8 "Try again on the warning saves" grep -q 'tmp = 1' "$DOCS/$OPEN_SHEET.txt"
chmod a-w "$DOCS"
click 700 100; vi "chord ctrl+end"; keys Return; typ "kept = 2"; sleep 2
vi "chord ctrl+n"; sleep 1
shot "$SHOT_DIR/save-failed-$THEME.png"
check "the sheet did not change after a failed save" is_setting sheet "$OPEN_SHEET"
check "no new sheet file appeared" test ! -e "$DOCS/Untitled.txt"
keys Escape; settle
vi "chord ctrl+q"; sleep 1
check "Ctrl+Q with an unsaved sheet that cannot be written keeps the app running" app_alive
# Enter presses Try again, which has the keyboard; nothing is typed into the sheet behind the dialog.
chmod u+w "$DOCS"; typ "zzz"; keys Return
eventually 8 "Enter in the dialog saves and quits" bash -c "! kill -0 $APP_PID 2> /dev/null"
wait "$APP_PID" 2> /dev/null
check "the edit is on disk" grep -q 'kept = 2' "$DOCS/$OPEN_SHEET.txt"
check "keys pressed over the dialog did not reach the sheet" bash -c "! grep -q zzz '$DOCS/$OPEN_SHEET.txt'"

# Unreadable saved data is kept aside and announced at the next start.
printf '[{"expr":"1+1"' > "$HIST"

# A restart restores the mode and the open sheet.
app_start "$WORK/app2.log"
eventually 15 "a restart opens in Notepad mode" grep -q 'started in Notepad' "$WORK/app2.log"
eventually 15 "the unreadable history was kept aside untouched" is_file "$HIST.corrupt" '[{"expr":"1+1"'
# The set-aside has happened, so a replacement would be on disk by now.
eventually 5 "no empty history replaced it" test ! -e "$HIST"
shot "$SHOT_DIR/set-aside-$THEME.png"
click $SHOW_FILE
eventually 5 "Show file opens the folder of the file kept aside" is_file "$HOME_DIR/opened.log" "$HOME_DIR/.local/share/cairn"
shot "$SHOT_DIR/notepad-restored-$THEME.png"
click 1040 75; sleep 0.5
eventually 5 "the restored sheet works out its lines again" is "$(clip)" "400"
click 31 23; click 60 93; sleep 1.5
check "File, Close window ends the app" bash -c "! kill -0 $APP_PID 2> /dev/null"
wait "$APP_PID"
check "and it ends without a crash" is "$?" 0

# Programmer, converter and the help drawers, from a fresh home.
home_init "$THEME"
mkdir -p "$HOME_DIR/.local/share/cairn"
printf "<?xml version='1.0'?><Envelope><Cube><Cube time='2026-12-18'><Cube currency='USD' rate='1.25'/></Cube></Cube></Envelope>" > "$HOME_DIR/.local/share/cairn/rates.xml"
app_start "$WORK/app3.log"
sleep 3
cfield() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["converter"][sys.argv[2]])' "$SET" "$1" 2> /dev/null; }
is_conv() { is "$(cfield "$1")" "$2"; }
is_clip() { is "$(clip)" "$1"; }

vi "chord ctrl+3"; settle
eventually 8 "Ctrl+3 opens Programmer mode" is_setting mode Programmer
typ "255"; settle; click 41 375; keys Return; settle
eventually 8 "clicking bit 31 flips it" is_last "2147483903=2147483903"
vi "chord ctrl+c"; sleep 0.5
eventually 5 "Ctrl+C copies the value" is_clip 2147483903
click 388 186; settle
eventually 8 "clicking the HEX row makes hex the input base" is_setting base Hex
vi "chord ctrl+c"; sleep 0.5
eventually 5 "a hex value is copied with its prefix" is_clip 0x800000FF
click $((127)) 467; click 611 682; settle
eventually 8 "the A key and = work in hex" is_last "0xA=0xA"
click 388 218; settle
click 47 64; settle
eventually 8 "the Byte button sets the word size" is_setting word Byte
click 649 521; typ "0"; keys Return; settle
eventually 8 "NOT 0 in a byte is 255" is_last "not 0=255"
click 477 64; settle
eventually 8 "the Signed button reads the top bit as a sign" is_setting signed True
typ "200"; keys Return; settle
eventually 8 "200 in a signed byte is -56" is_last "200=-56"
shot "$SHOT_DIR/programmer-$THEME.png"

vi "chord ctrl+5"; settle
eventually 8 "Ctrl+5 opens the converter" is_setting mode Converter
click 500 81; vi "chord ctrl+a"; typ "5 mi to km"; settle
eventually 8 "a typed line moves the cards" is_conv amount 5
vi "chord ctrl+c"; sleep 0.5
eventually 5 "Ctrl+C copies the converted value and unit" is_clip "8.04672 km"
click 648 214; settle
eventually 8 "the swap button swaps the units" is_conv line "5 km to mi"
click 116 123; settle
eventually 8 "picking Currency starts with dollars to euros" is_conv line "5 USD to EUR"
vi "chord ctrl+c"; sleep 0.5
eventually 5 "money converts on the saved rates" is_clip "4 EUR"
click 500 81; keys Return; settle
eventually 8 "Enter in the converter adds the line to the history" is_last "5 USD to EUR=4 EUR"
click 1008 327; settle
shot "$SHOT_DIR/converter-offline-$THEME.png"
keys Escape; settle
eventually 8 "Escape clears the amount" is_conv amount ""

vi "chord ctrl+shift+slash"; settle
shot "$SHOT_DIR/shortcuts-$THEME.png"
keys Escape; settle
click 130 23; click 163 383; settle
shot "$SHOT_DIR/about-$THEME.png"
check "the app runs with the About drawer open" app_alive
keys Escape; settle
app_stop

# A toast never lies on a key or on the line being typed. Each case is shot twice in the same state, with a toast (a
# graph file that cannot be read says so at start) and without, and the pixels that differ are the toast's.
# toast_shot FILE MODE HISTORY_OPEN HOW: HOW runs once the app is up.
toast_shot() {
    home_init "$THEME"
    mkdir -p "$HOME_DIR/.config/cairn" "$HOME_DIR/Documents/Calculator"
    echo "{\"mode\":\"$2\",\"history_open\":$3,\"sheet\":\"Long\"}" > "$SET"
    seq -f 'line %g' 60 > "$HOME_DIR/Documents/Calculator/Long.txt"
    [ "$1" = "$WORK/without.ppm" ] || printf '{bad' > "$GRAPH"
    app_start "$WORK/toast.log"; sleep 3
    $4
    shot_ppm "$1"
    app_stop
}
as_started() { :; }
open_history() { vdesk sh wtype -M ctrl h -m ctrl; sleep 1; }
to_the_end() { vdesk sh wtype -M ctrl -k End -m ctrl; sleep 1; }
# clear_of NAME MODE HISTORY_OPEN HOW RECT...: the toast is up and none of it is inside the rectangles.
clear_of() {
    local name=$1 mode=$2 history=$3 how=$4 inside=none all=0
    shift 4
    toast_shot "$WORK/with.ppm" "$mode" "$history" "$how"
    toast_shot "$WORK/without.ppm" "$mode" "$history" "$how"
    read -r inside all < <(python3 -I "$HERE/overlap.py" "$WORK/without.ppm" "$WORK/with.ppm" "$@")
    check "$name: a toast is up" test "$all" -gt 2000
    [ $# = 0 ] || check "$name: it covers none of them ($inside pixels)" test "$inside" = 0
    shot_copy="$SHOT_DIR/toast-${name// /-}-$THEME.ppm"
    cp "$WORK/with.ppm" "$shot_copy"
}

# Rectangles are x0,y0,x1,y1: the keypad, then the row of memory keys.
clear_of "Basic with history" Basic true as_started 17,280,417,704 100,216,402,249
clear_of "Basic without history" Basic false as_started 347,280,747,704 420,216,731,249
clear_of "Scientific with history" Scientific true as_started 17,328,761,704 440,264,745,297
clear_of "Scientific without history" Scientific false as_started 144,328,950,704 625,264,933,297
clear_of "Programmer with history" Programmer true as_started 96,446,682,704 33,361,744,391
clear_of "Programmer without history" Programmer false as_started 254,446,840,704 33,361,1026,391
# The last line of a long sheet, right of its text, where the cursor blinks.
clear_of "Notepad at the last line" Notepad false to_the_end 400,650,1050,668

vdesk stop > /dev/null 2>&1
vd_start 360x480
clear_of "small Basic" Basic false as_started 25,201,335,463 127,161,328,185
clear_of "small Scientific" Scientific false as_started 46,240,314,462 137,200,328,224
clear_of "small Programmer" Programmer false as_started 16,272,344,468
# The history is a drawer over the whole window here, keys and all: the toast is at its foot.
for m in Basic Scientific Programmer; do
    clear_of "small $m with history" $m true open_history
done

# Every key is there, inside the window, tall enough for its label, and nothing is drawn up to its edges.
# keys_of NAME MODE HISTORY_OPEN WORD COUNT
keys_of() {
    local name="$1 $2 history=$3 $4" found
    home_init "$THEME"
    mkdir -p "$HOME_DIR/.config/cairn"
    echo "{\"mode\":\"$2\",\"history_open\":$3,\"word\":\"$4\"}" > "$SET"
    app_start "$WORK/keys.log"; sleep 3
    shot_ppm "$WORK/keys.ppm"
    app_stop
    found=$(python3 -I "$HERE/keys.py" "$WORK/keys.ppm")
    check "$name: $5 keys, none short or cut off" is "$found" "$5 0 0"
}
# Width x height, then the keys of Basic, Scientific and Programmer: a window under 500 wide shows one half of the
# scientific keys, and a tall narrow one the six column programmer keypad.
for case in "360x480 24 22 39" "480x480 24 22 39" "600x500 24 52 39" "1100x720 24 52 39" "360x720 24 22 36"; do
    read -r size basic scientific programmer <<< "$case"
    vdesk stop > /dev/null 2>&1
    vd_start "$size"
    for history in true false; do
        keys_of "$size" Basic $history DWord "$basic"
        keys_of "$size" Scientific $history DWord "$scientific"
        keys_of "$size" Programmer $history DWord "$programmer"
    done
    keys_of "$size" Programmer false QWord "$programmer"
done

[ "$FAILS" = 0 ] && gsay "all $PASS checks passed" || { gsay "$FAILS failed, $PASS passed"; exit 1; }
