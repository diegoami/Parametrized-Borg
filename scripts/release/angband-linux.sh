#!/bin/sh
# Parametrized-Borg Linux package entry point (#1800).
# Under Ubuntu WSLg the X server only reads fonts under /mnt/wsl, so register
# the installed legacy X11 bitmap fonts before opening the game window.
# angband.bin is the game executable; other platforms ship it directly.
set -e
here=$(CDPATH= cd "$(dirname "$0")" && pwd)
if [ -d /mnt/wslg ] && [ -d /mnt/wsl ] && [ -n "${DISPLAY:-}" ] && [ -x "$here/prepare-wsl-fonts.sh" ]; then
    "$here/prepare-wsl-fonts.sh" >/dev/null || true
fi
exec "$here/angband.bin" "$@"
