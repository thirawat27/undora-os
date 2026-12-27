#!/bin/sh
# Runs in a terminal: red, green after the key Q, blue after a click. So one point of a picture of the
# screen says what has arrived here.
paint() { printf '\033[48;2;%sm\033[2J' "$1"; }
until_byte() { while [ "$(dd bs=1 count=1 2>/dev/null)" != "$1" ]; do :; done; }

stty -echo -icanon
paint '200;0;0'
until_byte q
paint '0;160;0'
# The terminal tells about clicks from now on, as ESC [ < 0 ; column ; line M.
printf '\033[?1000h\033[?1006h'
until_byte M
paint '0;0;200'
until_byte q
