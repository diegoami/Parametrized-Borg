## 2026-11-30: Granite digging loops, a stale target and an endless vault dig (#1587)

Two recorded games dug granite for thousands of turns (the issue's cases A
and B; the evidence is in borg-cemetery PR 186 and 189, not copied here).

## Found

- **Case A**: the "You chip away futilely" handler
  (`borg_messages.rs`) forgot the monster record at `goal.g` only for
  `GOAL_KILL`. A stair flight (`GOAL_FLEE`) stepped `+9` into a remembered
  kobold in granite 577 times. The Borg's map marks a grid with a monster
  record as floor (`mark_monster_terrain`), so the flow kept routing through
  it. The engine attacks a monster in the grid before it digs
  (`cmd-cave.c` `do_cmd_alter_aux`), so a zero-chance dig message proves no
  monster is there.
- **Case B**: `borg_play_step` digs with `T` and the direction, and the engine
  repeats up to 99 turns inside one command (`cmd-core.c:84`). Nothing bounded
  the commands spent on one wall. A nonzero but small chance (granite is
  `skill - 40` per 1600 per turn) kept the dig going: 35 commands, 3,467 digs.

## Done

- `futile_dig_forgets_target` (shipped 1): the handler forgets the record at
  the grid acted on whatever the goal, and ends the goal so the flow replans.
- `vault_dig_max_commands` (shipped 10, 0 = no budget): `GOAL_VAULT` counts `T`
  commands per wall grid per level; at the budget `borg_play_step` ends the
  goal and `borg_flow_vault` skips the grid. Stone to Mud is tried first and
  not counted. Other digging goals are untouched.
- Native cases `GraniteDigLoopTest` (four, on and off for each case), wired into
  `.github/scripts/test-engine.sh`; a unit test for the per-grid, per-level
  count (`borg_flow_misc.rs`). `engine::set_test_terrain` also sets granite.
- `docs/CALIBRATION.md` section with both parameters.

## Not done, for the owner

- **10 is a hypothesis.** No measurement chose it; the zoo can compare other
  budgets. It is about 1,000 digs, 90% for a granite chance of 4 in 1600 and
  26% for a chance of 1, so a wall that needs a very low chance is given up.
- "Use a better available way to open or reach it" is only Stone to Mud, which
  was already tried first. Another route to a vault is not planned: the vault
  flow takes another wall or ends.
- The recorded saves of both cases were not replayed here; the fixtures use
  constructed grids with the engine's real terrain and messages for case A and
  the Borg's own flow for case B. The "off" case A fixture checks only that the
  record stays after the message: a second think of that weak fixture
  character reads an escape scroll rather than repeating `+4`.
- Smoke (`smoke-borg-rs`) was not re-recorded here; see the PR for the check.
