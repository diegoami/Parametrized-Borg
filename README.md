<!-- Cemetery ownership: normal death dossiers now live in diegoami/borg-cemetery. -->

# borg-reborn-rs

[Angband](https://github.com/angband/angband) 4.2.6 with a **Borg**: a
computer player that plays the game for you while you watch. The Borg is
written in Rust. The game is upstream Angband, unchanged.

There are two ways to get it: download a ready package, or build it from
this repository.

## Option 1: download a package

On the [Releases page](https://github.com/diegoami/borg-reborn-rs/releases),
pick the package for your system:

| System | Package | To start |
| --- | --- | --- |
| Linux x86_64 | `borg-reborn-rs-VERSION-linux-x86_64.tar.gz` | `tar -xzf` it, `cd` into the folder, `./angband` |
| Windows 10/11 | `borg-reborn-rs-VERSION-windows-x86_64.zip` | *Extract all*, then double-click `angband.exe` |

Also download `SHA256SUMS.txt` and check the package before you unpack it.
On Linux:

```bash
sha256sum -c --ignore-missing SHA256SUMS.txt
```

On Windows, in PowerShell, compare the hash it prints with the package's
line in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\borg-reborn-rs-VERSION-windows-x86_64.zip -Algorithm SHA256
```

Nothing is installed. Saves go to `lib/save/` inside the folder. The
package's `PLAYING.txt` says what each system needs. No release has been
published yet, so for now use option 2.
[docs/RELEASING.md](docs/RELEASING.md) lists what a package contains.

## Option 2: build from source

### Clone the sources

Track P carries a byte-for-byte copy of Angband at the commit recorded in
[engine/UPSTREAM](engine/UPSTREAM). To get that source directly from upstream,
run these commands in Bash or PowerShell. The sparse checkout makes room
under `engine/angband/` for the upstream clone.

```sh
git clone --config core.autocrlf=false --sparse --branch track-p https://github.com/diegoami/borg-reborn-rs.git
cd borg-reborn-rs
git sparse-checkout set --no-cone '/*' '!/engine/angband/'
git clone --config core.autocrlf=false --no-checkout https://github.com/angband/angband.git engine/angband
```

From the repository root, check out the pinned engine before building.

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

The build applies the [Borg patches](engine/patches/) to a copy of
`engine/angband/` and links the Rust Borg into the game. See
[the engine integration guide](docs/ENGINE.md) for details.

### Build on Linux

On Ubuntu or Debian, install [Rust with rustup](https://rustup.rs/) and
the build tools below. Run the build from the repository root. It enables
the X11 window and includes the headless frontend.

```bash
sudo apt-get install -y git python3 cmake build-essential patch libssl-dev libx11-dev xfonts-base
CC=gcc BORG_X11=ON bash harness/build.sh
mkdir -p build/rust/game/lib/{save,user,archive,panic,scores}
bash harness/prepare-pborg-config.sh build/rust/game/lib/user
```

To open a window on an X11 display, run this from the repository root.

```bash
(cd build/rust/game && LANG=C.UTF-8 ./angband -mx11 \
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

To play in the Windows console, run this from the repository root.

```powershell
Push-Location .\build\rust\game
try {
    .\angband.exe -mgcu -duser=lib/user -dsave=lib/save -darchive=lib/archive -dpanic=lib/panic -dscores=lib/scores
} finally {
    Pop-Location
}
```

### Start PBorg automatically

Run a headless game from the repository root after building. Each command
starts a new Human Warrior with seed 101 and gives the run its own directory
under `build/rust/game/`. PBorg plays without keyboard input until it dies
or reaches 5,000 game turns. Check `summary.json` in the printed directory
for the result.

**Linux**

```bash
(
    cd build/rust/game || exit
    run=$(mktemp -d "$PWD/pborg-run.XXXXXXXX")
    mkdir -p "$run"/{user,save,archive,panic,scores}
    cp lib/user/{pborg.yaml,scary_monsters.txt} "$run/user/"
    LANG=C.UTF-8 ./angband -mborgh -n \
        "-duser=$run/user" "-dsave=$run/save" "-darchive=$run/archive" \
        "-dpanic=$run/panic" "-dscores=$run/scores" -uBorg -- \
        -seed 101 -race 0 -class 0 -turns 5000 -exact-turns -menu-letters \
        -summary "$run/summary.json" && printf '%s\n' "$run/summary.json"
)
```

**Windows PowerShell**

```powershell
Push-Location .\build\rust\game
try {
    $run = (New-Item -ItemType Directory -Path "pborg-run-$([Guid]::NewGuid())").FullName
    foreach ($dir in 'user', 'save', 'archive', 'panic', 'scores') {
        New-Item -ItemType Directory -Path (Join-Path $run $dir) | Out-Null
    }
    Copy-Item .\lib\user\pborg.yaml, .\lib\user\scary_monsters.txt (Join-Path $run 'user')
    $gameDir = $run.Replace('\', '/')
    $gameArgs = @(
        '-mborgh', '-n', "-duser=$gameDir/user", "-dsave=$gameDir/save", "-darchive=$gameDir/archive",
        "-dpanic=$gameDir/panic", "-dscores=$gameDir/scores", '-uBorg', '--',
        '-seed', '101', '-race', '0', '-class', '0', '-turns', '5000',
        '-exact-turns', '-menu-letters', '-summary', "$gameDir/summary.json"
    )
    .\angband.exe @gameArgs
    if ($LASTEXITCODE -eq 0) { Join-Path $run 'summary.json' }
} finally {
    Pop-Location
}
```

## Let the Borg play

1. Create a character or load a save in the interactive game.
2. Press **Ctrl-Z**. Dismiss the warnings with Enter, then answer **y** to
   "Are you sure you want to use the borg commands?".
3. At the `PBorg command` prompt, press **z**. The Borg plays.
4. Press any key to stop it and take the controls back. Ctrl-Z, z starts it
   again.

At the prompt, **?** lists the Borg's commands and **B** switches between
two Borgs:
- **PBorg**: this project's Borg, the default.
- **CBorg**: Angband's own C Borg.

A game the Borg has played is marked as such, as with Angband's own Borg.

## Read next

| If you want to | Read |
| --- | --- |
| watch, change the Borg's settings, record a game, see how it dies and how it is measured | **[the play guide](docs/user/GUIDE.md)** |
| help: build and test, change how the Borg plays, investigate a game, measure with the zoo | **[the contributor guide](docs/contributing/README.md)** |
| understand how the Borg works: the original C Borg, the core we ship, the redesign | [docs/architecture/](docs/architecture/README.md) |
| learn the game itself, as the Borg sees it | [the Angband Strategy Manual](docs/strategy/README.md), and [the official manual for the pinned Angband version](engine/angband/docs/) |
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
