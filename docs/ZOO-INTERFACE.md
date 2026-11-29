# The zoo contract

Combined Borg builds identify themselves with `pborg_config=yaml` in
`BUILD_ID`. Apply profiles to the legacy settings template as before,
then pass the configured text to the specimen's
`python3 harness/pborg-config.py -` and stage its output at
`user/pborg.yaml` before launch. Pin the converter with the build. Keep
the legacy configuration hash for existing encounter records and also
record the hash of the YAML consumed by the game. CBorg uses
`user/borg.txt`, so a live PBorg cell stages only `user/pborg.yaml`.

*docs/SPEC.md §4, §6; task TE.7 (#77). borg-zoo measures our Borg, and
every comparison is the zoo's. This is the interface the zoo's adapter
(`zoo/borgrs.py`, kind `borg-rs`, read at our borg-zoo pin `7b373a70`)
calls. Our harness may change freely everywhere else; what is below may
change only by agreement with the zoo (RULES 7: an issue there).
`harness/zoo-check.py` runs that adapter against this checkout, and CI
runs `engine/tests/test_zoo_contract.py`.*

## Build

| What the zoo does | What we guarantee |
| --- | --- |
| checks out the specimen's `ref`, a full commit (tag `e` or later; never a branch head) and requires `git rev-parse HEAD` to equal it | every merged commit builds |
| runs `harness/build.sh` in the checkout, with `BORG_IMPL=<impl>` | `BORG_IMPL=rust` selects the combined build. Measured runs default to PBorg. Other values exit with status 2. |
| copies `build/<impl>/game/` | `game/angband` and its data `game/lib/`, self-contained (the game finds `./lib/` from its working directory) |
| reads `build/<impl>/BUILD_ID` (`key=value` lines) | at least `binary_sha256` (equal to the copied binary's SHA-256) and `rustc`; `arg_order` (#855) is `rtl` for a build that plays the references' games (`ltr`: another compiler's order, other games from the same seed; `harness/build.sh` builds one only with `BORG_ALLOW_OTHER_GAMES=1`) |
| copies `harness/pborg.yaml`, applies its profile's settings directly, and writes the result to the run's `user/pborg.yaml` | the template exists. It derives from borg-rs's settings, turns off stair and town scumming, and adds the PBorg key `borg_reborn_core` (#207: `borg-rs`/`1`, the shipped value since #479, or `reborn`/`0`); a zoo profile selects the core by setting it. The errand keys `borg_reborn_errand` and `borg_reborn_stopscared` were retired with the errands (#1339, 2026-11-27): written off (`none`, `off`) they are ignored with a warning, at any other value the run exits 2 before play. Since #479 (owner, 2026-11-17) the shipped file also sets the borg-zoo#170 speed30 bundle without its plan: `borg_town_plan = 1`, `borg_trip_policy = 1` with `borg_trip_unknown_stacks = 5` (2 since `fba1c6e0`, owner) and `borg_trip_pack_slack = 1` (-1 since #1385, owner, 2026-11-28: the pack never asks to go back), and 18 `borg_param_*` lines (outmatched healing, speed 30, 16 class attack preferences). Since #485 it sets `attack_arrow_point_blank_divisor = 5` (the general divisor, borg-rs's), `attack_arrow_point_blank_divisor_ranger = 2` and `attack_arrow_point_blank_divisor_rogue = 3` (per-class overrides; 0 = the general divisor); since #491 three more set `town_heal_reserve_hp_percent = 400`, `town_heal_curve_scale_percent = 100` (now 100 and 125, each overridden by a value for every class in the class files, #520) and `town_heal_speed_percent = 66`. Since #493 it also sets `borg_town_w_gold = 0` and `borg_param_town_gold_reserve = 0`, `borg_param_town_gold_reserve_percent = 0` (the explicit gold reserve, off). Since #519 the shipped file has no formula section (Power, Depth, Restock): it was unused with the shipped `borg_uses_dynamic_calcs = FALSE`. A profile that names a key rewrites its line; one that omits it now gets the bundle's value, not borg-core's compiled default. This repository's own core reads nothing else of the file: its parameters come from its profile (`BORG_PROFILE`), with the defaults when none is given |
| (until #1339) copied `harness/plans/NAME` into the run's `user/` directory when a profile set `borg_plan = NAME` | the plans were retired on 2026-11-27 (#1339): the directory is gone, and a `borg_plan` other than `none` (or `BORG_ERRANDS_PLAN`) makes the borg-rs core exit 2 before play, so a plan arm on a later specimen is a `config_error`, never an unplanned game. Earlier specimens keep their plans at their own refs ([archive/GAME-PLAN-LANGUAGE.md](archive/GAME-PLAN-LANGUAGE.md)) |
| generates a **world** (#704) when a profile sets `borg_world = NAME` (borg-zoo PR #486, `dd25ff61`, for borg-zoo#482): it runs the specimen's `scripts/make-world.py` on `harness/worlds/NAME.txt` into the cell, passes `-dgamedata`, `-dpref`, `-dhelp` and `-dscreens` from it, and keeps the key from the Borg, as `harness/run.sh` does. `none` (shipped) = the game's own data. **A loud guard:** a `borg_world` other than `none` that reaches the Borg unconsumed stops the game with exit 2 before play (`config_file::check_world`, review of #740), so a cell can never play the game's own data under a world's name | the cell records `borg_world`, its config hash and the generated `gamedata/` hash; with `harness/run.sh`, `config.txt` has `borg_world`, `borg_world_sha256` and `borg_world_data_sha256`, and the run's `pborg.yaml` carries both hashes in a comment, so the world is part of `pborg_yaml_sha256`. A world's games compare only with games of the same world. Ships: `breeders-x4`, `breeders-x8` |

## Plan specimens (borg-zoo#123; retired with the plans, #1339)

For specimens before #1339:

- A specimen pins every plan it ships in the catalogue, `"plans": {NAME:
  sha256}`. The zoo build refuses a `harness/plans/NAME` whose SHA-256
  differs, and gives a profile with `borg_plan = NAME` that file as the
  cell's `user/NAME`.
- An invalid, missing or misconfigured plan exits with status 2 before
  play and writes no `summary.json`. The zoo records such a cell as
  `config_error`, never as a game.
- `borg_stopped` (the Borg gave control back and the game waits for a
  real key: `engine/frontend/main-borgh.c`) is its own outcome for plan
  specimens, not a death or a turn-cap stop.
- The zoo clears **every inherited `BORG_*` variable** for borg-rs cells
  (borg-zoo PR #127), so a cell's arm comes from its `borg.txt` and plan
  file alone. The plan variable the core reads is `BORG_ERRANDS_PLAN`
  (`harness/run.sh`); `BORG_PLAN`, listed here before, is read by nothing
  in this tree.
- **The loaded-plan copy is guaranteed output** (#414, borg-zoo#123). When
  the core loads a plan it writes the bytes it parsed, unchanged, to
  `BORG_RUN_DIR/errands_plan.txt` before play (`errands_plan.rs`, plan
  load); without `BORG_RUN_DIR` the frontend sets it to the parent of
  `-summary` (`main-borgh.c`), so the copy is `OUT/errands_plan.txt` next
  to `summary.json`. Its SHA-256 equals the requested plan's whenever a
  summary is written, and in a no-plan arm the file is absent. The core
  refuses a plan read from that same path (exit 2), and a failed write
  exits 2 before play. The zoo treats a missing or different copy as
  `config_error`, so renaming or moving it would turn every plan cell into
  one: a change to it is a contract change.
- The plans' bytes are not build inputs: `harness/identity.sh source-hash
  rust` does not change with them. A plan arm is told apart by the plan's
  SHA-256 and the `borg.txt` the zoo writes.

## Run

The zoo runs, in the copied `game/` directory, with `TZ=UTC`,
`LANG=C.UTF-8` and `LC_ALL=C.UTF-8`:

```
./angband -mborgh -n -uBorg -duser=OUT/user -dsave=OUT/save -darchive=OUT/archive -dpanic=OUT/panic -dscores=OUT/scores \
    -- -seed N -race I -class J -turns CAP -keylog OUT/keys.log -summary OUT/summary.json -menu-letters \
    [-exact-turns] [-statelog OUT/state.log]
```

Our frontend (`engine/frontend/main-borgh.c`, docs/SPEC.md §3.5) answers
every one of these flags. It refuses an unknown one, so a contract change
cannot pass unnoticed.

| Output | Fields or format the zoo reads |
| --- | --- |
| `summary.json` | `dead`, `stop_reason`, `race`, `class`, `death_cause`, `game_turns`, `depth`, `max_depth`, `clevel`, `keys` |
| `town-departure-fuel.jsonl` | First dungeon scan after each town departure. Written beside the town plan record when `BORG_TOWN_PLAN_RECORD` is set. Each row gives equipped light, pack light and oil, light radius, depth, turn, and gold. |
| `keys.log` | one line per key: `<game turn> <event type> <key code hex> <mods hex>`; the zoo hashes it as the cell's play |
| `state.log` (with `-statelog`) | one line per key, starting `<game turn> <x>,<y> d<depth>/<max depth>`; the zoo derives `first_turn_at_depth` and its milestones from it |

**The frozen-turn loop flag** (borg-zoo#123, PR #127): a cell with 1,000
or more keys at a single game turn is recorded as `stalled`, stall kind
`frozen_turn_loop`, with its observed outcome kept. It was made for
borg-rs#90's oil store/take loop (4,315–5,141 keys a burst, against at most
383 in normal play). The core's guard against that loop is `home_moved`
(`borg_town_live.rs`): a Home move is not offered again within a visit. No
known legitimate behaviour spends 1,000 keys at one game turn; a change
that could (a long shopping visit, a key-heavy menu) must say so on
borg-zoo#123.

**`stop_reason`** is one of `turns`, `death`, `clevel`, `depth`, `keys`,
`stalled`, `borg_stopped` or `blocked`. The zoo maps `turns`, `death`,
`clevel`, `depth`, `borg_stopped` and `blocked` (`STOP` in its adapter;
`clevel` since borg-zoo `2416bb9`, borg-zoo#48, which keeps `clev` for
older builds). The zoo never passes `-clev`, so no cell stops that way.

Further fields of `summary.json` (`game_options`, `exact_turns`, `loaded`,
the RNG states, …) are ours. The zoo may read them, but doesn't depend on
them. `exact_turns` and `loaded` are in every summary, `true` or `false`
(since the E review).

## Specimens

- `4.2.6-reborn-rust`: `impl` `rust`, `exact_turns` and `depth_stream` on,
  at `fab71554` (tag `m1`, built on borg-rs's tree). Since then the zoo adds
  a specimen per measured commit of this repository, each at its exact
  `ref`: `4.2.6-reborn-rust-e` and `-e-reviewed` (milestone E, borg-zoo#48),
  `4.2.6-reborn-core-pilot` (the repivot's pilot), and the
  `4.2.6-reborn-rust-*` specimens since (for example
  `4.2.6-reborn-rust-main-<sha>`). The list is the zoo's catalogue
  (`reference/zoo/catalogue/specimens.json`, copied at the zoo pin).
- `4.2.6-reborn-c-pristine` and `4.2.6-reborn-c-bbc-m7` were built by this
  repository at `fab71554`. Their refs and retirement stay under Zoo
  control. The combined release includes upstream CBorg as an interactive
  option and keeps PBorg as the headless default (#1288).

## Core calibration profiles (track P3, #244)

The pinned adapter serializes integer and boolean settings. Set
`borg_reborn_core: 1` to select borg-rs, or `0` for the original reborn
core. Native callers may use the text aliases `borg-rs` and `reborn`.
An absent selector defaults to reborn. Every other value (including a
boolean written as `TRUE`, an empty string, or integer 2) fails with exit
status 2 and source/value diagnostics. `BORG_CORE` takes precedence over
the file; clear it for profile-only measurement. The errand settings
(`borg_reborn_errand`, `borg_reborn_stopscared`, `borg_plan` and their
environment variables) were retired (#1339): off they are ignored, on they
exit with status 2.

**The scary list (#518).** The shipped `harness/pborg.yaml` sets
`borg_scary_list: scary_monsters.txt`: the borg-rs core reads the named
scary monsters from `user/scary_monsters.txt` (docs/CALIBRATION.md) and stops
before play with exit 2 when the file is missing or invalid. The adapter
copies the file named by the arm's profile or, without one, by the written
`pborg.yaml`, from the specimen's `harness/`; pins its hash in the specimen
(`"scary_lists"`); appends an arm's `borg_scary_list_lines`; and records the
written file's hash with the cell (borg-zoo#228, #230). An arm returns to the
compiled C list with `borg_scary_list = none`, which has no ignore lines.
A line is a scare, or with the flag `ignore` (#621) an ignore line: up to
its level the Borg neither targets nor hunts the monster, whatever
`caution_scary_named_monsters` says. A monster can have one of each. A later
line for the same monster and kind replaces the earlier one of that kind:
`monster | none` removes the scare, `monster | none | | ignore` the ignore
line. A later `fragility:` value replaces the earlier one.

A profile's
`borg_param_<name>` integer sets any of the 2269 entries in
[CALIBRATION.md](CALIBRATION.md). For example, a profile definition in
the zoo's `catalogue/profiles.json` is:

```json
{
  "description": "Exploratory recovery arm; no improvement claim",
  "settings": {
    "borg_reborn_core": 1,
    "borg_munchkin_start": false,
    "borg_munchkin_by_class": false,
    "borg_self_lunal": false,
    "borg_lunal_mode": false,
    "borg_param_recover_rest_sp_tenths": 8
  }
}
```

A matched control uses the same explicit mode settings and omits the
parameter override (default6). (Specimens before #1339 also set
`borg_reborn_errand = none`; the errands are retired since.) Clear ambient
`BORG_CORE`, `BORG_PARAM_*` and
other policy overrides in the runner: environment values take precedence
over the file. Freeze specimen, profile definitions and their hashes for
each experiment. Parameter ranges are input bounds, not recommendations.

The adapter writes settings into `user/borg.txt` unchanged and hashes that
file. Core initialization rejects an unknown, duplicate or out-of-range
parameter with exit2, instead of silently falling back. The existing zoo
record classifies this as `harness_failure`; it is never a valid default
cell or survival. No adapter/catalogue code or pin was changed here.

For direct adapter calls without `BORG_RUN_DIR`, our borgh frontend derives
the diagnostic directory from the parent of its existing `-summary FILE`.
An explicitly set BORG_RUN_DIR retains precedence. Without either, no
automatic directory is selected. This makes `params-core.json` and
`trace-core.jsonl` accompany the native zoo summary too, without a new
command-line option or an environment policy override. Numeric key logs,
summary fields and game behavior retain their existing contracts.

`engine/tests/test_core_profile_contract.py` archives the exact zoo pin,
imports only that source and runs the actual `run_cell` serializer/adapter
with no BORG_* environment. It checks numeric core selection, two parsed
values with borg.txt origins, file/profile/binary hashes, trace output,
invalid-value rejection, and the original-core selector0. CI requires this
contract rather than silently skipping an absent pinned checkout.

The pinned adapter's cell record still says `config_checked: written file`
and does not add a params-core hash itself. Preserve the new native output
files and hash them alongside its config/profile/binary identities when
analyzing calibration runs. A trace names a root check, not every nested
scoring term; use the parameter snapshot and first key/state divergence as
well. The sweep handoff specifies the evidence and endpoints separately.

Ready-to-copy catalogue entries (control and rest-SP7/8) are in
[core-calibration-profiles.json](examples/core-calibration-profiles.json).
They explicitly disable dynamic valuation as well as special modes. The
`power_*` parameters govern the static power implementation; choosing
`borg_uses_dynamic_calcs = TRUE` delegates valuation to the existing
borg.txt formula subsystem and does not apply those static weights.

The owner-run sweep handoff is [CORE-SWEEP.md](CORE-SWEEP.md). It pins the
validated specimen and supplies fresh-suite/candidate-selection/confirmation
rules; it does not launch a population experiment.

## Class values (#520)

Any `borg_param_<name>` can have a value for one class:

- in `borg.txt` as `borg_param_<name>__<class> = <value>` or, the same,
  `borg_param_<name>@<class> = <value>` (class names of `class.txt`: warrior,
  mage, druid, priest, necromancer, paladin, rogue, ranger, blackguard). The
  `__<class>` form (#696) is in the characters a profile can write, so a zoo
  arm can name any class value in `PBORG_SET`; the shipped class lines are
  folded in that form. No parameter or setting name has `__`;
- in the environment as `BORG_PARAM_<NAME>__<CLASS>`, upper case as every
  `BORG_PARAM_*` name (shells cannot export a name with `@`);
- through the pre-#520 per-class names of the folded families
  (`attack_preference_<class>_<family>_permille`,
  `attack_arrow_point_blank_divisor_<class>`,
  `town_heal_curve_scale_percent_<class>`, `town_heal_reserve_hp_percent_<class>`),
  kept as aliases. At their old "use the general value" sentinel (0, 0, -1)
  they set no class value.

Precedence: compiled default < `borg.txt` < a `borg.txt` class line <
`BORG_PARAM_<NAME>` < `BORG_PARAM_<NAME>__<CLASS>`. The character's class picks
its values (also after a reincarnation into another class).

**Race values (#1061).** A `borg_param_<name>` can also have a value for one
race, written the same way: `borg_param_<name>__<race> = <value>` (or
`@<race>`) in `borg.txt`, `BORG_PARAM_<NAME>__<RACE>` in the environment. The
race names are `p_race.txt`'s in lower case with `-` as `_`: human, half_elf,
elf, hobbit, gnome, dwarf, half_orc, half_troll, dunadan, high_elf, kobold. No
race name is a class name (a unit test checks it). A class value comes first,
then the race's, then the common one; the race applies at birth and at every
reincarnation, as the class does. The first parameter read per race is
`stair_scum_max_hp_race_delta` (`borg_param_stair_scum_max_hp_race_delta__hobbit = 3`).
`params-core.json` gives them as `race_values`, only where some are set. The
core's own `borg_*` settings have no race values.

Since #520's second half, the core's own `borg.txt` settings (`borg_*`,
`BORG_SETTINGS` in `borg-core/src/borg_init.rs`, e.g. the shopping weights
`borg_town_w_*`) have class values too, as `borg_<name>__<class> = <value>`
(or `borg_<name>@<class>`) lines. The character's class applies at birth and at every reincarnation; a
setting with no line for that class keeps its common value. A class line is
strict: its value must be exactly an integer, or TRUE/FALSE/YES/NO/T/F/Y/N/1/0
for a true/false setting. A line with an unknown class or setting, a retired
or `borg_respawn_*` setting, or a bad value is refused with a Borg warning. A
class value goes through the same range checks and configuration checks as
the common line, on top of the common values (each line, then each class's
lines together); one they would change or reject is refused and the Borg does
not start, as with an invalid common line. The keys our configuration
readers take (`borg_reborn_core`, `borg_scary_list`, and the retired
`borg_reborn_errand`, `borg_reborn_stopscared` and `borg_plan`) have no
class value either,
and there is no environment form for these settings. A zoo profile writes a
class value with the `__<class>` name (`PBORG_SET` names are
`[A-Za-z0-9_.-]`, so not with `@`). Which names can be written depends on the
writer:
- the zoo's adapter rewrites a name the shipped file carries and appends one
  it doesn't, so a profile can set any class value;
- With the shipped borg-rs template, `harness/run.sh` also appends absent
  `borg_param_*` keys from `PBORG_SET`. The borg-rs parser validates the
  names and values. Other keys must already appear in the template.

The class name's case follows the form: in a `borg_param_*` name it is exact
(`__mage`, not `__MAGE`), in a `borg_*` setting's name it is case-insensitive
(`__RANGER` works), as with `@`. Rewriting the common line does not change a
class that has its own line: that class line still wins for its class.

The common and class-specific settings live together in `harness/pborg.yaml`.
The Zoo keeps the effective YAML and records its SHA-256 in new death bundles.
It still reads legacy settings at pins that predate the YAML template.

`params-core.json` keeps one row per parameter (now 2,116) and adds
`class_values: {"<class>": {"value", "origin"}}` where a class has its own.
The core trace's `parameter_name` for an attack candidate is the family's
parameter (`attack_preference_spell_permille`); the row's `class_name` gives the
class.

### Resolved settings at birth (#798)

The vendored core writes `settings-resolved.json` beside `params-core.json`
when it first attaches to a character. It uses the run directory described
above. The receipt is also refreshed on reincarnation. A standard zoo cell
plays one character.

```json
{
  "schema": "borg-settings-resolved@1",
  "class_index": 7,
  "class_name": "ranger",
  "effective_settings": {"town_phase_reserve": 2}
}
```

The example shows one entry. The map includes every registered parameter
whose live value differs from its compiled default for that class, with
canonical names and integer values. It accounts for file and environment
precedence, class overrides, and policy-derived values such as breeder
switches. An explicit setting equal to its compiled class default is
omitted, so an empty map can come from a populated `borg.txt`. A missing
file means no receipt is available.

Preserve the canonical map, class identity, schema and SHA-256 of the
original file with the Zoo cell. For comparisons using written names,
match each applicable `borg_param_*` name to its canonical registry name
using the played class and the core's alias rules. For example,
`borg_param_town_phase_reserve__ranger` maps to `town_phase_reserve`
for a Ranger. If projecting into the existing Zoo `effective_settings`
field, keep the written keys its consumers expect. An omitted parameter
needs independent default information before it can be verified against a
specific value. Native `summary.json` keeps its existing format.

## Phase Door observations (#797)

The vendored core writes `phase-observations.jsonl` alongside the native
summary when a run directory is present. Each line has
`schema: "borg-phase-observations@1"`, `game_turn` and `type`.

- `town_stock` has `shops`, Phase Door stock counts indexed by retail shop
  (indices 0–6). The first town observation on each arrival and a change
  in noticed stock emit a snapshot, even for unvisited shops. This cache
  reflects the latest inventory scan and can lag shelf changes between
  scans. A return to town can emit the same counts again.
- `shop_visit` has the entered `shop` and its `phase_scrolls` stock before
  the Borg's first action on that visit. Zero is an observed count.
- `first_monster_contact` has `depth` and `phase_scrolls` in the pack at
  the first think that saw a tracked monster. Town and dungeon each emit
  at most one such row per character. Counts include physical scrolls
  even if their flavor is unidentified. The receipt uses the inventory
  cache and does not feed the decision.

Keep the stream alongside the Zoo's `town-transactions.jsonl` (the latter
comes from native purchase receipts). The contact count can include scrolls
picked up since departure. Missing contact is an unobserved endpoint.
For `borg-zoo#536`, use retained cell evidence in both arms.

## Preparedness trace (#795)

The vendored core adds optional fields to `trace-core.jsonl` with
`core-trace@2`. On a think that checked preparedness from a live dive,
stair or trip caller, `prepared` holds the checks in call order.
Each has `current_depth`, `proposed_depth`, `source` (call site), and
`requirement`. A null requirement means prepared. A failure has a stable
`name`, integer `actual` and `required`, the pass `relation`, and the
original `message`. Formula failures report a false predicate (0 vs 1).
Alternative healing types are compared in their equivalent minimum units.

`trip_id` is local to the cell. It starts at 0 and advances on each
observed town-to-dungeon transition. A subsequent think carries
`previous_prepared_outcome` with the checked `think`, the observed
`depth`, and an `action` of `descended`, `ascended`,
`returned_to_town` or `stayed`. The latest checked think can lack an
outcome if the cell ends before another observation. The outcome describes
the next observation even when a later check on that think selected the
action.

Run `python3 scripts/summarize-prepared.py RETAINED_CELL_ROOT...` on the
selected Zoo arms. The report counts the first observed failure for each
(cell, trip, proposed depth) and uses only one-level descent proposals.
Repeated checks and speculative farther depths do not multiply counts.
For historical cells, `--legacy` extracts only the explicit
“bored and unable to dive” note and joins it to the state log by turn.
Historical counts cover this one path.

## Class/family preference profiles (#403)

Since #520 there is one preference per family, `borg_param_attack_preference_<family>_permille`,
and a class's own value is a class value of it. The 54 per-class names
`borg_param_attack_preference_<class>_<family>_permille` are still accepted, as
aliases of the class values, so existing profiles work unchanged. All default to
1000; bounds are 500..2000. See [ATTACK-PREFERENCES.md](ATTACK-PREFERENCES.md) for family semantics,
floor rounding, precedence and provenance. For example a profile can set
`borg_param_attack_preference_mage_spell_permille` to 1600. The registry default is 1000; since #479
the shipped `harness/pborg.yaml` sets 16 of them (the borg-zoo#170 speed30 bundle). Core trace output is now core-trace@2, retaining
the old fields and adding per-invocation candidate/winner data. Historical @1 data
and zoo profile/adapter formats remain unchanged. Freeze effective settings and
hashes and clear ambient BORG_PARAM_* overrides in profile-only comparisons.
