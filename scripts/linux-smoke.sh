#!/bin/sh
# Start test for Linux: starts Manta in the container on a virtual screen
# (Xvfb), waits, takes a screenshot and checks whether the program is still
# running. None of it touches the real desktop.
#
#   scripts/linux-smoke.sh                 -> target/smoke/start.png, start.log
#   scripts/linux-smoke.sh name [folder]   -> target/smoke/name.png, name.log
#
# Environment variables:
#   SMOKE_WAIT   seconds until the screenshot (default 12)
#   SMOKE_BIN    program in the container (default /work/target/debug/manta)
#   SMOKE_LANG   language, e.g. de_DE.UTF-8 (default en_US.UTF-8)
#   SMOKE_SCREEN screen of the virtual X server (default 1400x900x24)
#   SMOKE_PRE    shell commands before the start (e.g. to put settings in place)
#   SMOKE_KEYS   shell commands after the start, before the screenshot (xdotool …)
#
# Exit 0: the program ran until the screenshot. Exit 1: it ended before (see the log).
set -eu
cd "$(dirname "$0")/.."
NAME=${1:-start}
DIR=${2:-/work/examples}
mkdir -p target/smoke
exec scripts/linux-docker.sh sh -c '
    export HOME=/tmp/smoke-home XDG_RUNTIME_DIR=/tmp/smoke-run
    mkdir -p "$HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
    export LANG="${SMOKE_LANG:-en_US.UTF-8}" LC_ALL="${SMOKE_LANG:-en_US.UTF-8}"
    Xvfb :99 -screen 0 "${SMOKE_SCREEN:-1400x900x24}" -nolisten tcp >/dev/null 2>&1 &
    sleep 2
    export DISPLAY=:99
    eval "${SMOKE_PRE:-:}"
    RUST_BACKTRACE=1 "${SMOKE_BIN:-/work/target/debug/manta}" "$2" >"/work/target/smoke/$1.log" 2>&1 &
    PID=$!
    sleep "${SMOKE_WAIT:-12}"
    eval "${SMOKE_KEYS:-:}"
    import -window root "/work/target/smoke/$1.png"
    if kill -0 $PID 2>/dev/null; then
        kill $PID 2>/dev/null || true
        echo "smoke $1: running, screenshot target/smoke/$1.png"
    else
        echo "smoke $1: the program has ended, see target/smoke/$1.log" >&2
        exit 1
    fi
' sh "$NAME" "$DIR"
