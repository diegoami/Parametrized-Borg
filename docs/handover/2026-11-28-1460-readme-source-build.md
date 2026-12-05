# Track P source builds and starting PBorg in Angband

The README shows how to clone the original Angband repository into
`engine/angband/` and use the commit in `engine/UPSTREAM` in Bash or
PowerShell. Track P already carries the same engine tree. The recipe uses
sparse checkout to make room for the clone and restores the full checkout
so later Track P updates keep the engine files.
The README walks through a Linux build with X11 and a Windows console build
using MSYS2 UCRT64 from PowerShell. It shows how to open Angband, enter the
game and start PBorg with Ctrl-Z and z. It links to the official Angband
manual and retains the named-save X11 launcher.

Verified that a fresh upstream clone checks out
`574b618c3bfec595f3503a58f8e488b1c4ae3a46` and matches the recorded tree.
All six engine-tree and patch tests passed. Built the Linux X11 target
against that revision. The PBorg startup instructions match the game
command prompt and the player guide. Native Windows verification is pending.

Rust formatting, Clippy, workspace tests and release-mode borg-core tests
passed. The PR targets `track-p` for owner review.
