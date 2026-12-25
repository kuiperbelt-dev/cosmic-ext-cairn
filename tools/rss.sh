#!/bin/bash
# Idle memory and CPU of the release build in each mode, read from /proc after the window has settled.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export VDESK_NAME=${VDESK_NAME:-cairnrss}
export BIN=${BIN:-$(dirname "$HERE")/target/release/cosmic-ext-cairn}
. "$HERE/gui-lib.sh"
gui_init
vd_start 1100x720
for mode in Basic Scientific Graphing Notepad; do
    home_init dark
    mkdir -p "$HOME_DIR/.config/cairn" "$HOME_DIR/Documents/Calculator"
    echo "{\"mode\":\"$mode\"}" > "$HOME_DIR/.config/cairn/settings.json"
    cp "$HERE/../docs/demo-sheet.txt" "$HOME_DIR/Documents/Calculator/Kitchen.txt"
    app_start "$WORK/app.log"
    sleep 8
    t0=$(awk '{print $14+$15}' /proc/$APP_PID/stat); sleep 20; t1=$(awk '{print $14+$15}' /proc/$APP_PID/stat)
    echo "$mode: $(grep VmRSS /proc/$APP_PID/status | tr -s ' ') ; cpu ticks in 20 s: $((t1 - t0)) (100 per second)"
    app_stop
done
