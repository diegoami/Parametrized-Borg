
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
3. For full speed, press **=** to open Angband's options, then **d**
   (**Set base delay factor**). Type **0** to replace the default **40**,
   press **Enter** to confirm, then press **Esc** to return to the game.
4. Press **Ctrl-Z**, dismiss the warnings, and answer **y** to "Are you sure
   you want to use the borg commands?".
5. At the PBorg prompt, press **z**: the Borg plays.
6. Press any key to stop it and take the controls back. Ctrl-Z and z start
   it again.

A game the Borg has played is marked as such, as with Angband's own Borg.

If the window fails with "Couldn't load the requested X11 font (10x20)",
install the legacy bitmap fonts (Ubuntu/Debian: `sudo apt-get install
xfonts-base x11-xserver-utils`). On Ubuntu under WSLg, `./angband` registers
the installed fonts with WSLg automatically; if the error remains, run
`./prepare-wsl-fonts.sh` once, or play in the terminal with
`./angband -mgcu`. PLAYING.txt has the details and other package needs.

On Windows, see PLAYING.txt for adding inventory and messages panes inside
the console.

PBorg is selected at launch. At the Ctrl-Z prompt, press **?** to see the
commands, including **B** to switch Borgs. CBorg settings live in
`lib/user/borg.txt`.

### Change how PBorg plays

Open `lib/user/pborg.yaml` in a plain-text editor. The comments describe
the settings. Edit the existing line for a setting, save the file, and
restart Angband to apply your changes. `borg/pborg.yaml` is a reference
copy of the shipped settings.

PBorg ships with stair scumming enabled. In this early-game
mode it explores close to stairs and may change dungeon levels once it
runs out of nearby places to explore. To turn the mode off, change the
existing `borg_param_stair_scum` value from `1` to `0`.

```yaml
borg_param_stair_scum: 0
```

You can try each of these settings on its own.

- `borg_delay_factor: 5` adds a short PBorg-only pause so you can follow its
  actions. You can leave Angband's base delay at `0`.
- `borg_autosave: true` saves when PBorg enters a different dungeon depth.

For more examples, see section 4 of `docs/GUIDE.md`.

### Where things are

- Saves: `lib/save/`.
- What the package was built from: `RELEASE.txt`. The licences of every
  part: `LICENSES/`.

The source of this release, and how the Borg is measured, are at
https://github.com/diegoami/Parametrized-Borg.
