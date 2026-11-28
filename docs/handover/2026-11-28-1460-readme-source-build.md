# Track P source builds and unattended PBorg

The README now clones Angband from its original repository into
`engine/angband/`. The initial sparse checkout leaves that path available.
The README walks through a Linux build with X11 and a Windows console build
using MSYS2 UCRT64 from PowerShell. The headless examples start PBorg with a
new character and write a summary in a fresh run directory.

Built the Linux X11 target against a fresh upstream clone. Ran the README's
headless example twice, both to exactly 5,000 game turns. Parsed the
PowerShell snippets and ran the headless PowerShell example against the
Linux binary. Native Windows compilation and launch were not exercised.

Rust formatting, Clippy, workspace tests and release-mode borg-core tests
passed. The PR targets `track-p` for owner review.
