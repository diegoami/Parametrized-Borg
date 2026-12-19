## 2026-12-20: WSLg fonts registered by the Linux package; README and notes name them (#1800)

Follow-up to the WSLg font error reported on v0.1.0-alpha.2 (#1790): the
v0.1.0-alpha.3 Linux package shipped `prepare-wsl-fonts.sh` and documented
it in `PLAYING.txt`, but players still had to run it manually and the
shipped README only said to install `xfonts-base` (not enough under WSLg).

**Done.**
- `scripts/release/angband-linux.sh` is packaged as the Linux `angband`
  entry point; the game binary is shipped as `angband.bin`. When
  `/mnt/wslg` and `/mnt/wsl` exist, `DISPLAY` is set and
  `prepare-wsl-fonts.sh` is executable, the launcher runs that script
  (output quiet; failures ignored so the game still tries) and then `exec`s
  `angband.bin` with the original arguments. It is a plain `/bin/sh` script;
  normal Linux, non-X11 and scripted headless runs behave as before.
- `scripts/release/package.sh`: Linux packaging moves `angband` to
  `angband.bin`, copies the launcher, and points `BUILD_ID.angband` at
  `angband.bin`; `RELEASE.txt` notes the launcher. macOS/Windows packages
  are unchanged.
- `scripts/release/PLAYING.txt`: Needs lists `x11-xserver-utils` for WSLg;
  the WSLg section says `./angband` registers the fonts automatically and
  keeps the manual `./prepare-wsl-fonts.sh` and `-mx11` fallback;
  *What is where* lists `angband` (launcher), `angband.bin` and
  `angband-headless`.
- `scripts/release/README-borg.md` and repository `README.md`: WSLg
  instructions name `xfonts-base x11-xserver-utils` and
  `prepare-wsl-fonts.sh`, and say the package registers the fonts
  automatically.
- `scripts/release/notes.py`: generated release notes carry the WSLg
  package note. `docs/RELEASING.md` describes the Linux launcher.
- `scripts/tests/test_release.py`: checks the launcher, packaging, docs
  and notes mention the automatic WSLg registration.

**Checked.** `python3 -m unittest discover -s scripts/tests` (84 passed),
including `test_release.py`; `sh -n scripts/release/angband-linux.sh`;
a temporary launcher test showed the script runs `prepare-wsl-fonts.sh`
when `DISPLAY` is set, skips it without `DISPLAY`, and forwards arguments
to `angband.bin`. The release workflow's Linux, clean-package and Windows
jobs verify the assembled packages and their headless smoke games.

**Left.** Cut the follow-up release after this merges. It has no game or
binary change from v0.1.0-alpha.3 (the build inputs and game binary are
unchanged); the zoo measurement request is borg-zoo#1027 for the
v0.1.0-alpha.3 build.
