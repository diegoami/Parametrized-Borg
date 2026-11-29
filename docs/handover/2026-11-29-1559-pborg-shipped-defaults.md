## 2026-11-29 — Use the shipped PBorg settings when pborg.yaml is missing (#1559)

The Rust binary embeds `harness/pborg.yaml` at build time. The loader uses
it when the user file is absent and parses it through the same settings
loader as the on-disk profile. The build identity includes the embedded
profile.

A native regression compared resolved settings, keystrokes, messages, and
game state with and without the YAML file, keeping the shipped scary list
in the user directory for both runs. The Linux release workflow repeats
this comparison before packaging. Both smoke suites matched all four of
their saved runs. Rust formatting, Clippy, and the workspace and core
tests passed.
