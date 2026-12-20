<!-- Cemetery ownership: normal death dossiers now live in diegoami/borg-cemetery. -->

# Parametrized-Borg

Parametrized-Borg is a Rust automatic player for [Angband](https://github.com/angband/angband). The project makes
as many gameplay decisions configurable as possible. We test combinations
of thresholds, weights, and class-specific settings in repeatable runs to
find configurations that improve survivability and play across a full run. The engine revision is
recorded in [engine/UPSTREAM](engine/UPSTREAM).

**To play**, download a release package or build from source. See the
[play guide](docs/user/GUIDE.md) for commands, settings and saves.
**To contribute**, start with the [contributor guide](docs/contributing/README.md)
for the development setup, tests, and review process.
**To know what PBorg is**, how it differs from Angband's own C Borg and how
to start it, read [ABOUT.md](ABOUT.md).

## Get the game

### Start from a release package

Download and unpack the archive for your system from
[Releases](https://github.com/diegoami/Parametrized-Borg/releases). Start
the game from the unpacked folder.

- **Linux:** run `./angband` for a window, or `./angband -mgcu` for a
  terminal game. On WSLg, install `xfonts-base x11-xserver-utils`; the
  package registers the fonts automatically.
- **Windows:** double-click `angband.exe` to open the console game.

If `./angband` says it cannot load the X11 font `10x20`, install the legacy
bitmap fonts and WSLg font tools (Ubuntu/Debian: `sudo apt-get install
xfonts-base x11-xserver-utils`), then run `./prepare-wsl-fonts.sh` once or
play in the terminal with `./angband -mgcu`.

Create or load a character. For full speed, press **=** to open Angband's
options, then **d** (**Set base delay factor**). Type **0** to replace the
default **40**, press **Enter** to confirm, then press **Esc** to return to
the game. PBorg's own delay ships at `borg_delay_factor: 0` in
`lib/user/pborg.yaml`. If you change that file, restart the game to apply it.

Press **Ctrl+Z**, confirm with **y** if asked, then press **z** at the PBorg
prompt. Any key stops the Borg so you can take over. See `PLAYING.txt` for
package requirements.

### Clone the sources

The source build instructions below use `main`.

`main` carries a byte-for-byte copy of Angband at the commit recorded in
[engine/UPSTREAM](engine/UPSTREAM). For a regular source build, the following checkout includes the engine:

```sh
git clone --config core.autocrlf=false --branch main https://github.com/diegoami/Parametrized-Borg.git
cd Parametrized-Borg
```

Continue with the build steps for your platform. If you want an independent
upstream checkout at the pinned revision, use the alternative below.

<details>
<summary>Clone the engine directly from upstream</summary>

To get that source directly from upstream,
run these commands in Bash or PowerShell. The sparse checkout makes room
under `engine/angband/` for the upstream clone.

```sh
git clone --config core.autocrlf=false --sparse --branch main https://github.com/diegoami/Parametrized-Borg.git
cd Parametrized-Borg
git sparse-checkout set --no-cone '/*' '!/engine/angband/'
git clone --config core.autocrlf=false --no-checkout https://github.com/angband/angband.git engine/angband
```

From the repository root, check out the engine revision recorded in
`engine/UPSTREAM` before building.

**Bash**

```bash
git -C engine/angband checkout --detach "$(sed -n 's/^commit=//p' engine/UPSTREAM)"
```

**PowerShell**

```powershell
$engineCommit = ((Get-Content engine/UPSTREAM) -match '^commit=') -replace '^commit='
git -C engine/angband checkout --detach $engineCommit
```

Return to a full checkout so future Track P updates keep the engine files.

```sh
git sparse-checkout disable
```

</details>

The build applies the [Borg patches](engine/patches/) to a copy of
`engine/angband/` and links the Rust Borg into the game. See
[the engine integration guide](docs/ENGINE.md) for details.

### Build on Linux

On Ubuntu or Debian, install [Rust with rustup](https://rustup.rs/) and
the build tools below. Run the build from the repository root to enable
the X11 game window.

```bash
sudo apt-get install -y git python3 cmake build-essential patch libssl-dev libx11-dev xfonts-base
CC=gcc BORG_X11=ON bash harness/build.sh
mkdir -p build/rust/game/lib/{save,user,archive,panic,scores}
bash harness/prepare-pborg-config.sh build/rust/game/lib/user
```

On **Ubuntu under WSLg**, make the installed bitmap fonts available to
WSLg's X11 server before launching. This lets Angband use its default
`10x20` map font. Run these commands again if you restart WSL.

```bash
sudo apt-get install -y x11-xserver-utils
bash scripts/release/prepare-wsl-fonts.sh
```

To open Angband on an X11 display with the `10x20` map font, run this from
the repository root.

```bash
(cd build/rust/game && LANG=C.UTF-8 ANGBAND_X11_FONT_0=10x20 ./angband -mx11 \
    -duser=lib/user -dsave=lib/save -darchive=lib/archive -dpanic=lib/panic -dscores=lib/scores)
```

Use the X11 launcher to watch a named game and reopen the same save later.
It stores settings and saves in `.angband-reborn/`.

```bash
LANG=C.UTF-8 ./watch-borg.sh --name MyBorg
```

### Build on Windows from PowerShell

Install [Git for Windows](https://gitforwindows.org/) and
[MSYS2](https://www.msys2.org/). Update MSYS2 with `pacman -Syu` in its
UCRT64 terminal. If it asks you to close the terminal, reopen it and repeat
the update. The commands below assume MSYS2 is installed in `C:\msys64`.
From the repository root, use PowerShell to install the UCRT64 tools and
run the build in MSYS2 Bash.

```powershell
$bash = 'C:\msys64\usr\bin\bash.exe'
$env:MSYSTEM = 'UCRT64'
$env:CHERE_INVOKING = '1'
& $bash -lc 'pacman -S --needed git patch diffutils mingw-w64-ucrt-x86_64-{cmake,ninja,gcc,pkgconf,openssl,ncurses,rust,python}'
& $bash -lc 'CMAKE_GENERATOR=Ninja BORG_GCU=ON bash harness/build.sh'
& $bash -lc 'mkdir -p build/rust/game/lib/{save,user,archive,panic,scores} && bash harness/prepare-pborg-config.sh build/rust/game/lib/user'
```

To open the Angband game UI in the Windows console, run this from the
repository root.

```powershell
Push-Location .\build\rust\game
try {
    .\angband.exe -mgcu -duser=lib/user -dsave=lib/save -darchive=lib/archive -dpanic=lib/panic -dscores=lib/scores
} finally {
    Pop-Location
}
```

## Start PBorg in Angband

1. Open Angband using the launch command for your platform. In the game UI,
   create a character or load a saved game and enter the world.
2. Press **Ctrl-Z**. Dismiss the warnings with **Enter**, then press **y**
   when Angband asks whether to use the Borg commands.
3. At the `PBorg command` prompt, press **z** to let PBorg take over.
4. Press any key to take back control. To resume PBorg, press **Ctrl-Z**,
   then **z**.

At the prompt, **?** lists the Borg's commands and **B** switches between
two Borgs:
- **PBorg**: this project's Borg, the default.
- **CBorg**: Angband's own C Borg.

A game the Borg has played is marked as such, as with Angband's own Borg.

## Read next

| If you want to | Read |
| --- | --- |
| know what PBorg is, how it differs from the C Borg and how to start it | [ABOUT.md](ABOUT.md) |
| watch, change the Borg's settings, record a game, see how it dies and how it is measured | **[the play guide](docs/user/GUIDE.md)** |
| help: build and test, change how the Borg plays, investigate a game, measure with the zoo | **[the contributor guide](docs/contributing/README.md)** |
| understand how the Borg works: the original C Borg, the core we ship, the redesign | [docs/architecture/](docs/architecture/README.md) |
| learn the game itself, as the Borg sees it | [the Angband Strategy Manual](docs/strategy/README.md), and [the official Angband manual](engine/angband/docs/) |
| see every document | [docs/README.md](docs/README.md) |
| work on the repository as a session (the rules, the plan, the handover) | [AGENTS.md](AGENTS.md) |

How well the Borg plays is measured by
[borg-zoo](https://diegoami.github.io/borg-zoo/), and every recorded death is
kept in [borg-cemetery](https://github.com/diegoami/borg-cemetery). The
other related projects are listed in
[the contributor guide](docs/contributing/repositories.md).

## Licence

Licensed under GPLv2 (see `LICENSE`), like borg-rs. Angband itself is dual-licensed: GPLv2 or the
Angband licence. Files copied from other projects keep their headers and
their provenance is listed in [docs/PROVENANCE.md](docs/PROVENANCE.md).
