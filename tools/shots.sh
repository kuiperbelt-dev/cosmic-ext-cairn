#!/bin/bash
# Screenshots of every mode at several window sizes, dark and light.
#
#   tools/shots.sh OUTDIR [WxH...]     THEMES="dark light"  MODES="Basic ..."  PROFILE=DIR (COSMIC theme files)
#                                      HISTORY=false closes the History pane  WORD=QWord
#                                      SCALE=2 (WxH is then the picture in pixels)  CURVE="a*sin(x)" (first graph)
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export VDESK_NAME=${VDESK_NAME:-cairnshots}
export BIN=${BIN:-$(dirname "$HERE")/target/release/cosmic-ext-cairn}
. "$HERE/gui-lib.sh"
gui_init
OUT=$1; shift
mkdir -p "$OUT"
[ $# -gt 0 ] || set -- 1100x720
THEMES=${THEMES:-dark light}
MODES=${MODES:-Basic Scientific Programmer Graphing Converter Notepad}
NOW=$(date +%s)

# seed MODE: made-up saved state that opens the app in MODE.
seed() {
    mkdir -p "$HOME_DIR/Documents/Calculator" "$HOME_DIR/.config/cairn" "$HOME_DIR/.local/share/cairn"
    printf "<?xml version='1.0'?><Envelope><Cube><Cube time='2026-12-18'><Cube currency='USD' rate='1.25'/><Cube currency='GBP' rate='0.84'/><Cube currency='JPY' rate='160'/><Cube currency='CHF' rate='0.94'/><Cube currency='CAD' rate='1.5'/><Cube currency='AUD' rate='1.7'/></Cube></Cube></Envelope>" > "$HOME_DIR/.local/share/cairn/rates.xml"
    printf 'rent = 1200\nrent * 12\n\xe2\x82\xac1,200 in USD\n' > "$HOME_DIR/Documents/Calculator/Monthly budget.txt"
    printf 'flights 400' > "$HOME_DIR/Documents/Calculator/Lisbon trip.txt"
    printf 'lease 389 * 36' > "$HOME_DIR/Documents/Calculator/Car lease.txt"
    cp "$HERE/../docs/demo-sheet.txt" "$HOME_DIR/Documents/Calculator/Kitchen renovation.txt"
    cat > "$HOME_DIR/.config/cairn/graph.json" <<JSON
{"curves":[{"expr":"${CURVE:-2*sin(x)}","visible":true},{"expr":"x^2/4 - 3","visible":true},{"expr":"x/2 + 1","visible":true}],"view":{"cx":0,"cy":0,"ppu":50}}
JSON
    cat > "$HOME_DIR/.local/share/cairn/history.json" <<JSON
[{"expr":"250 USD to EUR","result":"200 EUR","copy":"200 EUR","at":$((NOW - 300))},
{"expr":"5 mi to km","result":"8.04672 km","copy":"8.04672 km","at":$((NOW - 240))},
{"expr":"15% of 84","result":"12.6","copy":"12.6","at":$((NOW - 120))},
{"expr":"sqrt(2) × 100","result":"141.4213562","copy":"141.4213562","at":$((NOW - 60))}]
JSON
    local conv='{"category":"currency","amount":"250","from":"USD","to":"EUR","line":"250 USD to EUR"}'
    local angle=Degrees
    [ "$1" != Graphing ] || angle=Radians
    echo "{\"mode\":\"$1\",\"history_open\":${HISTORY:-true},\"sheet\":\"Kitchen renovation\",\"pinned\":[\"Monthly budget\"],\"angle\":\"$angle\",\"word\":\"${WORD:-DWord}\",\"converter\":$conv}" > "$HOME_DIR/.config/cairn/settings.json"
}

for size in "$@"; do
    W=${size%x*}
    H=${size#*x}
    vd_start "$size" "${SCALE:-1}"
    pointer_start "$W" "$H"
    # Over nothing that lights up.
    vi "move $((W - 2)) $((H - 2))"
    for theme in $THEMES; do
        for mode in $MODES; do
            home_init "$theme" "${PROFILE:-}"
            seed "$mode"
            app_start "$WORK/app.log"
            sleep 3
            case $mode in
                Basic) typ "(1284.50-312)*1.0825" ;;
                Scientific) typ "sin(30)+sqrt(2)" ;;
                Programmer) typ "12599278" ;;
            esac
            shot "$OUT/$mode-$theme-$size.png"
            app_alive || gsay "app died in $mode at $size: $(cat "$WORK/app.log")"
            grep -i panic "$WORK/app.log" >&2
            app_stop
        done
    done
    exec 9>&-
    rm -f "$WORK/vi.in"
    vdesk stop > /dev/null 2>&1
    VD_UP=0
done
