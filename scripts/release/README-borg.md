
## The Borg in this package

This Angband comes with **[Parametrized-Borg](https://github.com/diegoami/Parametrized-Borg)**,
a configurable automatic player written in Rust. The
package also includes Angband's native CBorg. PBorg uses the **borg-rs
core**, a Rust translation of CBorg with this project's settings.

The Borg is still experimental. PLAYING.txt gives the package requirements
and controls.

### Letting the Borg play

1. Start the game from its unpacked folder. On Linux, run `./angband` for
   a window or `./angband -mgcu` for a terminal game. On Windows,
   double-click `angband.exe`.
2. Create a character, or load your save.
3. Press **Ctrl-Z**, dismiss the warnings, and answer **y** to "Are you sure
   you want to use the borg commands?".
4. At the PBorg prompt, press **z**: the Borg plays.
5. Press any key to stop it and take the controls back. Ctrl-Z and z start
   it again.

A game the Borg has played is marked as such, as with Angband's own Borg.

If the window fails with "Couldn't load the requested X11 font (10x20)",
install the legacy bitmap fonts (Ubuntu/Debian: `sudo apt-get install
xfonts-base`) or play in the terminal with `./angband -mgcu`. PLAYING.txt
lists the package's other needs.

On Windows, see PLAYING.txt for adding inventory and messages panes inside
the console.

PBorg is selected at launch. At the Ctrl-Z prompt, press **?** to see the
commands, including **B** to switch Borgs. CBorg settings live in
`lib/user/borg.txt`.

### Running at full speed

Stop the Borg, press **=** to open Angband's options, choose **d**
(**Set base delay factor**), and enter **0**. Press **Esc** to return to
the game. PBorg's own delay already ships at `borg_delay_factor: 0` in
`lib/user/pborg.yaml`. If you change that file, restart the game to apply it.

### Where things are

- Saves: `lib/save/`.
- The Borg's settings: `lib/user/pborg.yaml`. Every setting is commented; edit
  the file to change what the Borg does. `borg/` holds the shipped settings
  again, for reference.
- What the package was built from: `RELEASE.txt`. The licences of every
  part: `LICENSES/`.

The source of this release, and how the Borg is measured, are at
https://github.com/diegoami/Parametrized-Borg.
