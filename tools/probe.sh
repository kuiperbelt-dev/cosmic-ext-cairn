#!/bin/bash
# Scratch driver: starts the app, runs click commands given as arguments (click X Y | key K | type T | shot F), exits.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export VDESK_NAME=${VDESK_NAME:-cairnprobe}
BIN=${BIN:-$(dirname "$HERE")/target/debug/cosmic-ext-cairn}
. "$HERE/gui-lib.sh"
gui_init
vd_start 1100x720
home_init "${THEME:-dark}"
[ -n "${SETTINGS:-}" ] && { mkdir -p "$HOME_DIR/.config/cairn"; echo "$SETTINGS" > "$HOME_DIR/.config/cairn/settings.json"; }
pointer_start 1100 720
app_start "$WORK/app.log"
sleep 3
while [ $# -gt 0 ]; do
    case $1 in
        click) click "$2" "$3"; shift 3 ;;
        key) keys "$2"; shift 2 ;;
        type) typ "$2"; shift 2 ;;
        shot) shot "$2"; shift 2 ;;
        wait) sleep "$2"; shift 2 ;;
        chord) vi "chord $2"; sleep 0.6; shift 2 ;;
    esac
done
echo "--- history"; cat "$HOME_DIR/.local/share/cairn/history.json" 2>/dev/null; echo
echo "--- settings"; cat "$HOME_DIR/.config/cairn/settings.json" 2>/dev/null; echo
echo "--- pad"; cat "$HOME_DIR/.local/share/cairn/sheets/Notepad.txt" 2>/dev/null; echo
echo "--- log"; cat "$WORK/app.log"
echo "--- clipboard: [$(clip)]"
