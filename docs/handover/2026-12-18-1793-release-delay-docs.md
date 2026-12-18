# #1793 — PBorg speed and configuration in release packages

The packaged README and PLAYING.txt explain how to set Angband's base
delay to zero before starting PBorg. The repository README uses the
same key sequence. At engine pin `57ec343de`, `option.c:options_init_defaults:205`
sets the initial delay to 40. `ui-game.c:195` maps `=` to the options
menu, and `ui-options.c:do_cmd_delay:1062–1084` and `ui-options.c:2051`
define the numeric prompt and the `d` shortcut.

The two package docs explain how to edit `lib/user/pborg.yaml` and give
examples for disabling stair scumming, adding PBorg's own delay, and
autosaving on depth changes. The full play guide also lists stair scumming
and autosave. The examples use the existing settings in `harness/pborg.yaml`.

The package script's document generators were exercised for Linux, macOS
and Windows. Formatting, Clippy, workspace tests and release-mode Borg
tests passed during the documentation work. The repository tests passed
again after the final edits. The release archives will pick up these files
when they are built from a commit containing this change.
