# Default borg-rs full reference at c14fa18b

This reference contains the 45 games in `SUITE`, with five births in each of the nine classes and a 100,000-game-turn cap. It was recorded from Parametrized-Borg `5adfae90569b0194e9d7deb7383441fabf2bef6a`, the revision that supplied the downstream smoke corpus. The upstream engine is `c14fa18b0c94c29904ce834f243a5d2af1152935`. The default `borg-rs` core resolves from the build’s `pborg.yaml` and the vendored core pin is `62899a63b7e2588ed72ac835d601312f87028419`.

Each case contains xz-compressed key, message and state logs plus the original harness `summary.json`. The message stream includes Borg diagnostics. The case’s `game-options.json` lists all 45 named engine options. Its `REFERENCE` gives the SHA-256 of those exact UTF-8 bytes, along with the seed, birth identity, flags, engine, vendored core and binary provenance. The suite-level `REFERENCE` indexes the same option hashes and records the build and suite hashes.

The original frontend reports `game_options` at the stop in `summary.json`. A separate diagnostic build read the same option table before the first Borg key and ran each birth for 32 keys. For each case, the startup values matched the recorded run’s end values and the startup keys matched the prefix of the recorded key stream. The clean build produced the full corpus.

The cases are ordinary `menu` births at depth zero. The harness stops at the next key boundary at or after the turn cap, so the recorded terminal turns range from 100,000 to 101,161. For replay, use the terminal turn from the summary, the recorded key stream and the supplied options. The `angband-rs` C oracle’s `borg-init-draw true` setting reproduces the Borg’s startup RNG draw.
