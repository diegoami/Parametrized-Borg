# The engine (`engine/`)

*docs/SPEC.md §3. Task TE.1 (#71) makes the tree and the patch series; the
frontend (TE.2), bindings (TE.3) and build (TE.4) follow.*

## The tree: `engine/angband/`

Upstream Angband at `df767401d73577d5164d635fe8203eb5c95d0470`,
**byte for byte** (`engine/UPSTREAM`). It was extracted from the upstream
repository (`git archive` of that commit), not from borg-rs. Its tree id,
`58afbda513d2ce3ee1128fbcba8efeb8617bef5a`, equals the commit's tree.
`engine/tests/test_engine.py` checks that at `HEAD` and refuses local
changes. The tree is never edited: changes are patches applied to a copy at
build time (`engine/apply-patches.sh DEST`).

Re-pinned from `f4f05914` to match the upstream base of
[OBorg’s Track O v19 patched build](https://github.com/diegoami/borg-rs/blob/572b0742ca3d24f81eafd347cac7d04bdbc9be54/docs/LINEAGE.md#one-source-two-builds).
The 16 upstream commits include UTF-8-aware `-more-` message wrapping
(`ui-input.c`), removal of the forced map redraw in `screen_save()`
(`ui-output.c`), and a preference for keeping the current weapon when it
ties as the best digger (`player-util.c`). The `pit.txt` delta is a comment.
No core source is added or removed. All ten PBorg patches still apply;
patch 09's hunk moves to offset -6 and patch 10 retains its existing fuzz.
The three upstream C Borg commits are listed in `engine/upstream-borg.txt`.

OBorg v19 (`borg-rs` at `572b0742`) builds from its own Angband tree
`c33dd9367f4682c0a7929151690bfc09626a2c75`. Its `lib/` tree matches
ours, including all 46 `lib/gamedata/` files. OBorg adds the optional
`store_buy_direct` interface setting (off by default), the wizard cure-all
correction used by cheat death, and its own recorder and frontend hooks.
Both carry the read-only exact sale and inventory-capacity queries and
seeded date hooks. PBorg adds its Borg selection and synthetic-start
hooks. Compare normal starts with the same seed, game options, key/turn
boundary, compiler argument order, date and locale.

The previous re-pin: re-pinned from `57ec343de` on 2026-12-19 (owner: pin upstream Angband
`master` for the next release): `f4f05914` is upstream `master` 31 commits
later (116 files changed, 2016 insertions and 674 deletions; one file added,
`src/tests/parse/pctrap.c`). The changes that touch the game, read from the
diff (whitespace and comments aside): monster lore and spell learning
(`mon-lore.c/.h`, `mon-move.c`, `mon-util.c`, `effect-handler-general.c`):
the cast-count regression fix, `RF_STUPID` in the spell-casting recall,
learning mind flags through `lore_learn_flags()`, `RF_SPIRIT` recall text
and detection effects learning attributes (detected and visible-but-not-
detected monsters), and wake/ignore/theft counts recorded in `mon-lore.c`;
curse timeouts are validated at parse time and rejected outside 0..65535
with warnings for meaningless combinations (`obj-init.c`, `curse.txt`),
decremented only when positive (`game-world.c`) and cleared on load if the
curse has no positive maximum timeout (`load.c`); chest-trap parsing handles
out-of-order lines and leaks (`obj-chest.c`); `character_dungeon` is
cleared just before the current cave is cleaned up (`generate.c`); the
parser leaks its line on a UTF-8 error (`parser.c`); and animation/idle
updates, cursor handling and the monster-recall redraw change with the UI,
SDL2 and macOS tile fixes (`ui-input.c`, `ui-term.c`, `ui-display.c`,
`game-world.c`, `sdl2/*`, `main-cocoa.m`). `ui-visuals.c/.h` are renamed
`visuals.c/.h` and the empty `ui_player_module`/`ui_equip_cmp_module`
entries are removed (`init.c`, `CMakeLists.txt`). The rest is doxygen,
CI, Windows and SDL2. Four commits are the C Borg's (`src/borg`: `eaf5912f`,
`84bf248d`, `2c9a07de`, `366c73d4`; listed in `engine/upstream-borg.txt`;
the two behaviour changes are not carried in `borg-core`). No core source
is added or removed; the one renamed core source is updated in
`engine/sources.cmake` (`src/ui-visuals.c` to `src/visuals.c`). The patch
series applies and no hunk fails; its offsets are 02: 1 line, 08: 18 lines,
09: -2 lines, and 10: fuzz 2 on `borg-commands.c` with hunks 3 to 5 at
offset 3 lines. The bindings regenerate unchanged apart from their header
comment (`generate.sh --check`, both targets).

The previous re-pin: re-pinned from `c14fa18b` on 2026-12-06 (owner: carry patched-borg-c v17 into
`borg-core/`, engine first, as for v16): `57ec343de` is upstream `master` 20
commits later, the engine borg-rs's `track-p` line (its v16 structure carrying
patched-borg-c v17) plays. The changes that touch the game, read from the diff
(whitespace and comments aside): monster regeneration is restructured with
overflow guards and the same arithmetic (`mon-move.c`, `regen_monster`), and
now also teaches the lore `RF_REGENERATE` by observation, and `RF_FRIGHTENED`
when a monster staggers (`mon-move.c`); the recall text says a monster that
always flees will "always attempt to flee" (`mon-lore.c`); an artifact's own
activation message is printed when its activation has none (`cmd-obj.c`);
`obj-randart.c` builds `tv_freq` as a running sum; `chest_trap.txt` loses its
`code:` lines and `struct chest_trap` its `code` field (`object.h`,
`obj-chest.c`). The rest is doxygen comments (`player*.h`, `project.h`,
`parser.h`, ...), Windows and SDL2. Seven commits are the C Borg's (`src/borg`:
`380ab30`, `9e4fdff`, `53a2faa`, `f514618`, `d6649b9`, `559d1c5`, `2512255`;
listed in `engine/upstream-borg.txt`). No file is added or removed, so the
core source list is unchanged. The patch series applies and no hunk fails;
the offsets are those of `c14fa18b` (02: 5 lines, 08: 18, 09: 2; 10's fuzz 2
on `borg-commands.c`) plus one new: 10's hunks 3 to 5, also in
`borg-commands.c`, now 3 lines down. The bindings regenerate unchanged apart
from their header comment (`angband_constants`, `game_event` and `EVENT_END`
do not move; `chest_trap` is not among the bound items). borg-rs's own engine
header mirror (`borg-core/src/headers/`) loses `chest_trap.code`; that comes
with the borg-core refresh, and no Rust code reads the field.

The previous re-pin: re-pinned from `574b618c` on 2026-11-30 (#1591, owner: "move the engine
first, and then take v16"): `c14fa18b` is upstream `master` 17 commits later,
and the engine borg-rs `4.2.6-impact-v16` plays (#1585 refreshes borg-core to
it). The changes that touch the game: the monster lore functions refactored
(`mon-lore.c` and its callers in `mon-attack.c`, `mon-blows.c`, `mon-move.c`,
`mon-timed.c`, `mon-util.c`, `project-mon.c`, `obj-slays.c`,
`effect-handler-general.c`, `cmd-cave.c`), with a new constant
`lore_cast_threshold` (`constants.txt`, `init.c/.h`); `lore.txt` and
`window.prf` (the death save, a `<player>` entry); and debugging commands
that use `wiz_hack_map()` keep to the UI boundary (a new `EVENT_HACK_MAP`,
`game-event.c/.h`). Three commits are the C Borg's (`src/borg`, listed in
`engine/upstream-borg.txt`); the rest are CI, Windows, SDL2 and doxygen.
No file is added or removed, so the core source list is unchanged. The patch
series applied unchanged (one more hunk at a new offset: 08, 18 lines; 10's
fuzz 2 on `borg-commands.c` predates this pin). The bindings gain one field,
`angband_constants::lore_cast_threshold`, in what was padding (offset 150):
no other offset or size moves. borg-core's own headers (borg-rs's, at
`borg-core/PIN`) lacked the field and `EVENT_HACK_MAP`. They read correctly
anyway: the field is in padding, the events borg-core uses keep their
values, and it reaches `game_event_data` only through a pointer. But
`EVENT_END` was 64, not 65, so `engine.rs`'s `N_GAME_EVENTS` guard was one
slot too permissive (review of #1595). `headers/game_event_h.rs` and
`init_h.rs` are now borg-rs v16's, declared hooked until #1585 moves `PIN`. Every game plays as before:
smoke-borg-rs 4/4, smoke-borg-rs-defaults 4/4, smoke-rust 4/4,
smoke-exact-rust 3/3, full-rust 45/45 identical, so no reference is
re-recorded (each `REFERENCE` still names the engine it was made on).

The previous re-pin: re-pinned from `42cd156ac` on 2026-11-20 (#724, owner: "update engine"):
`574b618c` is upstream `master` 10 commits later. The changes that touch the
game: trap display made consistent (`cave-map.c`, `ui-target.c`,
`ui-display.c`, `trap.c`, `trap.h`), two effect handlers
(`effect-handler-attack.c`, `effect-handler-general.c`), `datafile.c` and
`obj-init.c`. Three commits are the C Borg's (`src/borg`; the
fixes are carried into borg-core and listed in `engine/upstream-borg.txt`);
the rest are CI, Windows and SDL2. The patch series applied unchanged (two
hunks at new offsets: 02, 5 lines; 09, 2 lines), the core source list is
unchanged, and the bindings are unchanged (`trap.h` adds a function they do
not bind). Every game plays as before: smoke-borg-rs 3/3, smoke-rust 3/3,
smoke-exact-rust 3/3, full-rust 45/45 identical, so no reference is
re-recorded (each `REFERENCE` still names the engine it was made on).

The previous re-pin: re-pinned from `e473720` on 2026-11-14 (#215, owner: every Borg plays
upstream Angband): `42cd156ac` is upstream `master` 12 commits later, the
commit borg-rs v12 plays. The changes that touch play: timed effects with
`COMPLETE_REST` (`player_timed.txt`, `player-timed.c`) decide when a complete
rest ends; deep descent flushes the command queue; a rest's continuation is
a background command; `TERM_XTRA_CLEAR` is split from `total_erase`. The
patch series applied unchanged (two hunks at new offsets), the core source
list is unchanged, and one bindings constant moved (`TMD_FLAG_NONSTACKING`,
1 to 2, unused).

On the new engine our own Borg plays 44 of the full suite's 45 games as
before; smoke and smoke-exact are unchanged. The one that moves is the
druid of seed 1024 (`full-2-druid-4`): it splits after a rest at game turn
3,521, and where it died to a kobold at turn 41,864 it now lives to the
cap. The full reference is regenerated for it. borg-rs's core
(`BORG_CORE=borg-rs`, no errand) plays all 45 exactly as a fresh build of
borg-rs v12.

One file, `lib/user/save/Makefile`, is ignored by upstream's own
`.gitignore` but tracked upstream, so it is force-added here too.

borg-rs's tree (`angband/` at the root) was used until TE.4 switched the
build to `engine/`, and removed in TE.6.

## The patch series: `engine/patches/`

Each patch says why it exists, and each guard is `BORG_HARNESS` (the
harness hooks) or `USE_BORGH` (the frontend mode). With both undefined,
every patched file is upstream's code. There is one declared exception, and
the test checks the rest:

| Patch | Files | What |
| --- | --- | --- |
| `01-frontend-registration` | `main.c`, `main.h` | registers mode `borgh` in upstream's module table and declares `init_borgh`, `help_borgh` |
| `02-turn-callback` | `game-world.c` | `borgh_turn_hook()` after every game turn: the exact turn boundary |
| `03-seeding` | `z-rand.c` | `Rand_init()` seeds from `borgh_seed` when the harness sets one |
| `04-fixed-date` | `mon-make.c` | the time holiday monsters read is 0 when seeded |
| `05-message-log` | `message.c` | `borgh_message_hook()` sees every `message_add()`, repeats included |
| `06-key-log` | `ui-input.c` | `borgh_key_hook()` sees every key `inkey_hack` returns |
| `07-command-boundary` | `ui-game.c` | `borgh_command_hook()` at each game-command boundary |
| `08-town-queries` | `store.c/.h`, `obj-gear.c/.h` | M13 read-only exact-stack price and inventory-capacity queries, under `BORG_HARNESS` (#328) |
| `09-synthetic-start` | `game-world.c` | Harness-only wrapper around native leave/generate/arrival before synthetic Borg activation (#371); normal game loop and generation rules unchanged |
| `10-borg-selection` | `cmd-misc.c`, `borg/borg-commands.c` | Shared Ctrl-Z prompt, PBorg default, session Borg switching, and help for the fallback core (#1288, #1301) |

**The declared exception:** `04-fixed-date` splits
`struct tm *date = localtime(&cur_time);` into a declaration and an
assignment, so that the guarded line can go between them. With the guards
off, the code is the same.

The hook variables and the header the patches include (`main-borgh.h`)
belong to our frontend (TE.2). The hooks come from borg-rs's tree
(docs/PROVENANCE.md). Its other changes to the engine are not carried: the
recording hooks (`BORG_RECORDING` in 8 files), the wizard cure-all
correction (`cmd-wizard.c`, reachable only by cheat death, which D5
excludes), its CMake changes, its recording frontends, and its C Borg
carries in `src/borg/`.

## The frontend: `engine/frontend/`

`main-borgh.c` and `main-borgh.h`, mode `borgh` (docs/SPEC.md §3.5; task
TE.2). They are compiled with the patched tree; the hook variables of the
patch series are declared in `main-borgh.h`. The command line and the
`summary.json` fields are the zoo's contract, and
`engine/tests/test_frontend.py` checks them in the source, together with a
compile against the patched tree. TE.4 adds the same checks on the binary.
The options for borg-rs's recording, fixtures, rune stop and cheat_live are
not carried (docs/PROVENANCE.md).

## The bindings: `borg-reborn-rs/src/bindings.rs`

Generated by bindgen 0.73.2 from the pristine headers
(`engine/bindings/generate.sh`, `wrapper.h`; docs/SPEC.md §3.4). The
allowlist names the functions, globals and constants of
`docs/ENGINE-READS.md`, and bindgen adds the types they need. Its
compile-time layout assertions (66) check every struct's size and field
offsets against clang's view of the C headers. `generate.sh --check`
regenerates the file and compares; CI runs it. One symbol, `inkey_hack`, is
declared in no upstream header, so `engine.rs` declares it itself. The c2rust
headers copied from borg-rs are gone.

`engine/tests/test_reads.py` is the D3 audit:
- every symbol `engine.rs` uses is in `docs/ENGINE-READS.md`, and every
  listed one is used;
- only `engine.rs` touches the bindings.

## The build: `engine/CMakeLists.txt`

Our CMake project (docs/SPEC.md §3.6; task TE.4):
- it compiles a patched copy of the pristine tree (`build/<impl>/tree/`,
  remade by `engine/apply-patches.sh` whenever a patch changes), our
  frontend, and the Rust Borg's staticlib (`cargo build -p borg-reborn-rs
  --features borgh`), into `game/angband`, with the data in `game/lib`;
- it builds CBorg (`src/borg/`) alongside the Rust static library. The
  shared Ctrl-Z prompt defaults to PBorg and accepts `B` to switch Borgs;
- the source list in `engine/sources.cmake` copies all 209 upstream core
  sources. `engine/tests/test_build.py` checks that the lists match;
- the flags are upstream's: C99 with GNU extensions, `-O3` in Release, the
  warnings, `ALLOW_BORG`, the self-contained data paths `./lib/`, plus
  `BORG_HARNESS` and `USE_BORGH` for our hooks and frontend;
- the version is upstream's own: no `BUILD_ID` from our checkout's git state,
  so the binary does not depend on the checkout;
- `-DSUPPORT_X11=ON` also builds the X11 frontend (for the launcher, TE.6).

`harness/build.sh` (`BORG_IMPL=rust`, the zoo's entry point) runs it and
writes `build/rust/BUILD_ID`. The build inputs are the paths `harness/identity.sh` lists: `engine/`
(tests aside), `borg-reborn-rs/`, `borg-core/` (borg-rs's vendored core,
since #214), `Cargo.toml`, `Cargo.lock`, and the recorder's inputs
(`engine/recorder-hooks.patch`, `recorder-pin.json`,
`vendor/angband-recorder`, since #211).

**Reproduction (TE.4):** the Rust Borg built here plays byte-identical keys,
messages and states to its build on borg-rs's tree: smoke 3/3, full 45/45,
smoke-exact 3/3, and the hallucination test smoke 3/3.

borg-rs's tree (`angband/`), the `borg-rs/` shim crate and
`harness/measurement/` were kept until TE.6 for the copied death tooling,
and removed with it.

## Determinism

A run is fixed by four things (docs/SPEC.md §4):
- the seed;
- the fixed date;
- the environment. `harness/run.sh` runs the game with `TZ=UTC`,
  `LANG=C.UTF-8` and `LC_ALL=C.UTF-8`, because `localtime()` turns the
  fixed date into a calendar date in the run's time zone;
- the configuration below.

## The game options

The Rust Borg sets one game option when it starts (`GAME_OPTIONS` in
`borg.rs`), and an option the engine does not know stops it. The frontend
writes every option in force at the stop into `summary.json`
(`game_options`), so each run records them.

| Option | Rust Borg | C Borg (`borg_reinit_options`, `borg-init.c:403-444`) | Why we differ |
| --- | --- | --- | --- |
| `auto_more` | **on** | off | The C Borg turns `-more-` off to read each batch of messages behind it. The Rust Borg's executor (T3.1) keeps `auto_more` on: the prompt catcher answers a `-more-` should one appear, and the game never stalls on one, while the observation still reads the message line at each think. The cost, declared: a batch that scrolls by between thinks is not parsed from the screen (the harness's `messages.log` keeps every message for the dossier). T3.3 revisits this if the strategy needs the C Borg's full message stream. |
| `rogue_like_commands`, `pickup_always`, `pickup_inven`, `pickup_detail`, `use_old_target`, `show_piles`, `show_labels`, `show_flavors`, `hitpoint_warn` | not set (the game's defaults) | set | The Rust Borg's keys do not depend on them yet. The executor (T3.1) leaves each as the game's default; the pickup options belong to T3.4, when the Borg first picks things up, and the rest to the tasks that first use them. |

**Not options in 4.2.6:** `easy_alter` and `easy_open`. The Rust Borg set
`easy_alter` until TE.5, and the engine ignored it without a word
(`option_set` returns false). The C Borg's calls for both are leftovers too.
Walking into a closed door opens it in 4.2.6 anyway (`move_player` calls
`do_cmd_alter_aux`).

spec §1.2 warns that the options change the screen the Borg reads. Each
difference from the C set is declared here, with its reason.

## References

`harness/reference/smoke-rust/` and `full-rust/` hold the reborn core's
(`BORG_CORE=reborn`) smoke and full outputs (keys, messages and state,
xz-compressed, plus `summary.json`) at the commit recorded in each
`REFERENCE` file; `smoke-borg-rs/` holds the default (borg-rs) core's smoke
(#606). They are regression references, not oracles (docs/SPEC.md §4). CI
compares the reborn core's smoke with `smoke-rust` and the default core's
smoke with `smoke-borg-rs`. Full is compared locally, under the lock, when the Borg's code
changes.

TE.5 made them from the build on our own integration, after TE.4's
reproduction check: that build plays the same keys as the build on
borg-rs's tree, smoke and full.

**Regenerated after E's review** (finding 1): the full suite's lines had no
`menu` flag, so 20 of its 45 runs played another race or class than they
asked for. With the flag, those 20 runs play their requested characters,
and their keys, messages and states change; the other 25, smoke and
smoke-exact are unchanged. Each `REFERENCE` now takes its provenance from
the suite's manifest (finding 8).

P3 (#244) adds an optional diagnostic directory default in the borgh
frontend: when BORG_RUN_DIR is absent and -summary names a file, its parent
is used for parameter/decision artifacts. Explicit caller paths win. The
profile contract tests the pinned zoo adapter with no policy environment;
no game/RNG read or upstream engine edit is involved.
