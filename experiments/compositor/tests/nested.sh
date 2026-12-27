#!/bin/sh
# nested.sh <undora-compositor> [picture.png]: tries the experiment in a labwc without a screen. A terminal
# in it has to become red, green after a key and blue after a click.
# It needs labwc, foot, wtype, wlrctl, grim, and Mesa for OpenGL without a graphics card.
set -eu
program=$1
picture=${2:-}
here=$(cd "$(dirname "$0")" && pwd)
room=$(mktemp -d)
export XDG_RUNTIME_DIR="$room" XDG_CONFIG_HOME="$room" WLR_BACKENDS=headless WLR_RENDERER=pixman
export WLR_LIBINPUT_NO_DEVICES=1
unset DISPLAY WAYLAND_DISPLAY
outer= inner=
trap 'kill $inner $outer 2>/dev/null || :; wait; rm -r "$room"' EXIT

fail() {
    echo "FAILED: $1"
    cat "$room/inner.log" "$room/outer.log"
    exit 1
}

# Waits until the middle of the screen has a color, as three hexadecimal numbers.
expect() {
    for _ in $(seq 100); do
        color=$(grim -g '640,400 1x1' -t ppm - 2>/dev/null | tail -c 3 | od -An -tx1 | tr -d ' \n')
        [ "$color" != "$1" ] || { echo "ok: $2"; return; }
        sleep 0.1
    done
    fail "$2: the color is $color, not $1"
}

labwc >"$room/outer.log" 2>&1 &
outer=$!
for _ in $(seq 100); do [ -S "$room/wayland-0" ] && break; sleep 0.1; done
[ -S "$room/wayland-0" ] || fail "the outer session has not started"
export WAYLAND_DISPLAY=wayland-0

"$program" foot sh "$here/colors.sh" >"$room/inner.log" 2>&1 &
inner=$!
expect c80000 "the window of a program is on the screen"
[ -z "$picture" ] || grim "$picture"

# wtype numbers its keys in the order of the letters, from 1. Number 16 is Q on a real keyboard, and
# the experiment has the keymap of a real one.
wtype abcdefghijklmnop
expect 00a000 "a key has reached it"
wlrctl pointer move 640 400
wlrctl pointer click left
expect 0000c8 "a click has reached it"

wtype abcdefghijklmnop
for _ in $(seq 50); do kill -0 $inner 2>/dev/null || break; sleep 0.1; done
! kill -0 $inner 2>/dev/null || fail "the session has not ended with its program"
wait $inner || fail "the session has ended with an error"
inner=
echo "ok: the session has ended with its program"
