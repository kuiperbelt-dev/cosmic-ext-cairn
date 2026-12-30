#!/bin/bash
# Shared by the GUI scripts: a virtual desktop (vdesk), a scratch home, the app inside it and a virtual pointer.
# Nothing here touches the live desktop. Source it, call gui_init, then vd_start and app_start.
# Everything started is stopped by pid in gui_cleanup (an EXIT trap).

GUI_HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
GUI_REPO=$(dirname "$GUI_HERE")
BIN=${BIN:-$GUI_REPO/target/release/cosmic-ext-cairn}
export VDESK_NAME=${VDESK_NAME:-cairn}

gts() { date +%H:%M:%S.%3N; }
gsay() { echo "$(gts) $*" >&2; }
gdie() { gsay "FAIL: $*"; exit 1; }

GUI_PIDS=()
VD_UP=0

gui_init() {
    command -v vdesk > /dev/null || gdie "vdesk is not installed"
    [ -x "$BIN" ] || gdie "build first: cargo build --release ($BIN)"
    WORK=$(mktemp -d "${TMPDIR:-/tmp}/cairn-gui.XXXXXX")
    trap gui_cleanup EXIT
}

gui_cleanup() {
    local p
    for p in "${GUI_PIDS[@]}"; do kill "$p" 2> /dev/null || true; done
    for p in "${GUI_PIDS[@]}"; do
        for _ in $(seq 50); do kill -0 "$p" 2> /dev/null || break; sleep 0.1; done
        kill -9 "$p" 2> /dev/null || true
    done
    [ "$VD_UP" = 1 ] && vdesk stop > /dev/null 2>&1 || true
    [ -n "${WORK:-}" ] && rm -rf "$WORK"
}

# vd_start WxH [SCALE]
vd_start() {
    vdesk start "$1" > /dev/null 2>&1 || gdie "vdesk did not start"
    VD_UP=1
    if [ -n "${2:-}" ] && [ "$2" != 1 ]; then
        vdesk sh swaymsg output HEADLESS-1 scale "$2" > /dev/null || gdie "could not set the scale"
    fi
    local env=$XDG_RUNTIME_DIR/vdesk-$VDESK_NAME/env
    SOCK=$XDG_RUNTIME_DIR/$(sed -n 's/^WAYLAND_DISPLAY=//p' "$env")
    [ -S "$SOCK" ] || gdie "no Wayland socket at $SOCK"
}

# home_init [dark|light] [PROFILE_DIR]: a fresh home with the theme mode; a profile directory (COSMIC theme files
# for a theme audit) is copied into its config folder.
home_init() {
    HOME_DIR=$WORK/home
    rm -rf "$HOME_DIR"
    mkdir -p "$HOME_DIR/.config/cosmic/com.system76.CosmicTheme.Mode/v1" "$HOME_DIR/.local/share"
    [ -n "${2:-}" ] && cp -r "$2"/. "$HOME_DIR/.config/cosmic/"
    if [ "${1:-dark}" = dark ]; then printf true; else printf false; fi > "$HOME_DIR/.config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
}

# app_start LOGFILE: runs the app inside vdesk with the scratch home. Sets APP_PID.
app_start() {
    # Every folder the app reads or writes is the scratch home's, the runtime folder included: vdesk keeps the
    # desktop's own, where its services listen. xdg-open is a stub that notes what it was asked to open.
    mkdir -p "$HOME_DIR/bin" "$HOME_DIR/run"
    chmod 700 "$HOME_DIR/run"
    printf '#!/bin/sh\necho "$1" >> "%s"\n' "$HOME_DIR/opened.log" > "$HOME_DIR/bin/xdg-open"
    chmod +x "$HOME_DIR/bin/xdg-open"
    vdesk sh env HOME="$HOME_DIR" XDG_CONFIG_HOME="$HOME_DIR/.config" XDG_DATA_HOME="$HOME_DIR/.local/share" \
        XDG_STATE_HOME="$HOME_DIR/.local/state" XDG_CACHE_HOME="$HOME_DIR/.cache" \
        XDG_DOCUMENTS_DIR="$HOME_DIR/Documents" XDG_RUNTIME_DIR="$HOME_DIR/run" WAYLAND_DISPLAY="$SOCK" \
        PATH="$HOME_DIR/bin:$PATH" \
        CAIRN_OFFLINE=1 CAIRN_PERF=1 KUIPERBELT_LOG=stderr LANG=en_US.UTF-8 COSMIC_DISABLE_DIRECT_SCANOUT=1 "$BIN" > "$1" 2>&1 &
    APP_PID=$!
    GUI_PIDS+=("$APP_PID")
}

app_alive() { kill -0 "$APP_PID" 2> /dev/null; }

app_stop() {
    [ -n "${APP_PID:-}" ] && { kill "$APP_PID" 2> /dev/null; wait "$APP_PID" 2> /dev/null; }
    APP_PID=
}

# pointer_start W H: the virtual pointer; send commands with vi.
pointer_start() {
    mkfifo "$WORK/vi.in"
    python3 -I "$GUI_HERE/vinput.py" "$SOCK" "$1" "$2" < "$WORK/vi.in" > "$WORK/vi.out" 2>&1 &
    GUI_PIDS+=($!)
    exec 9> "$WORK/vi.in"
}
vi() { echo "$*" >&9; sleep 0.08; }
click() { # X Y [right]
    vi "move $(($1 - 6)) $2"; vi "move $1 $2"; sleep 0.25
    if [ "${3:-}" = right ]; then vi rightclick; else vi down; vi up; fi
    sleep 0.5
}
keys() { vdesk key "$@" > /dev/null; sleep 0.25; }
typ() { vdesk type "$1" > /dev/null; sleep 0.3; }
# The compositor hands over the newest frame, which the app draws a moment after a click.
shot() { sleep 1; vdesk shot "$1" > /dev/null; }
# The same as plain pixels, for checks that compare two shots.
shot_ppm() { sleep 1; vdesk sh grim -t ppm "$1" > /dev/null; }
clip() { WAYLAND_DISPLAY=$SOCK wl-paste --no-newline 2> /dev/null; }
