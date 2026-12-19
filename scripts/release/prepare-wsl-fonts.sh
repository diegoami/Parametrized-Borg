#!/usr/bin/env bash
# Register Ubuntu's bitmap fonts with the WSLg X11 server for this session.
set -euo pipefail

if [[ ! -d /mnt/wslg || ! -d /mnt/wsl ]]; then
    echo "Run this script in Ubuntu under WSLg." >&2
    exit 1
fi

font_source=/usr/share/fonts/X11/misc
if [[ ! -r "$font_source/fonts.dir" || ! -r "$font_source/10x20.pcf.gz" ]] ||
    ! command -v xset >/dev/null; then
    echo "Install the X11 font tools: sudo apt-get install xfonts-base x11-xserver-utils" >&2
    exit 1
fi

# The WSLg server can read /mnt/wsl from its own distribution.
font_dir="/mnt/wsl/pborg-x11-fonts-$UID"
install -d -m 755 "$font_dir"
cp -r "$font_source/." "$font_dir/"
xset -fp "$font_dir" 2>/dev/null || true
xset +fp "$font_dir"
