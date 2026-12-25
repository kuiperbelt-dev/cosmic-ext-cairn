#!/bin/bash
# Starts the app in vdesk and takes one screenshot: try.sh THEME OUTPUT.png [WxH]; SETTINGS is the settings JSON, PROFILE a COSMIC theme folder
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export VDESK_NAME=${VDESK_NAME:-cairntry}
BIN=${BIN:-$(dirname "$HERE")/target/debug/cosmic-ext-cairn}
. "$HERE/gui-lib.sh"
gui_init
vd_start "${3:-1100x720}"
home_init "$1" "${PROFILE:-}"
[ -n "${SETTINGS:-}" ] && { mkdir -p "$HOME_DIR/.config/cairn"; echo "$SETTINGS" > "$HOME_DIR/.config/cairn/settings.json"; }
[ -n "${SHEET:-}" ] && { mkdir -p "$HOME_DIR/.local/share/cairn/sheets"; cp "$SHEET" "$HOME_DIR/.local/share/cairn/sheets/Notepad.txt"; }
app_start "$WORK/app.log"
sleep 4
shot "$2"
cat "$WORK/app.log" | tail -5
