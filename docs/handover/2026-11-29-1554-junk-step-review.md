## 2026-11-29: The junk-drop step reads the real pack and waits out confusion (#1554)

Review of #1551 (merged at 54a873a, reviewed at 1ca9b01) found two faults in
the step `borg_drop_junk` takes to clear floor before it drops (#1548).

### What was done

- **P2, stale traits.** The junk scan restores each item it tries without a
  pack, but the traits (`BI_SPEED`, weight) stay those of the last simulated
  removal until `borg_notice` runs. #1551 called `step_to_drop_floor` first,
  and it weighs the danger of the grid it walks to by those traits
  (`borg_danger` reads `BI_SPEED`): a removal that crossed an encumbrance
  threshold made the Borg look faster than it is. The routine now examines the
  real pack before the call (once; the end-of-routine refresh for the no-junk
  path is unchanged).
- **P3, confused walk.** `step_to_drop_floor` returns `Some(false)` (do not
  drop now) while `BI_ISCONFUSED`, after the clear-floor test: a drop from
  clear floor is not held up. player-util.c:player_confuse_dir turns 75% of
  the directions into a random one (cmd-cave.c:do_cmd_walk), so the walk could
  enter a square the loop never checked or spend a turn without moving.

### What was found

The confusion guard is in the shared function, so its other callers wait out
confusion too instead of walking randomly: `drop_surplus` (#1397, the town
drops), `harmful_ignore_blocked` (#1481, off a shop entrance) and the town
loadout's own step (`borg_town_live`). They had the same hazard; the guard
changes their play only while confused.

### How it was checked

CI's `cargo` commands, `check-param-citations.py --fix` (one citation), and the
engine fixture modules CI runs (`test-engine.sh --fixtures`) on a local test
build.

Not checked: no fixture covers either case. A unit test would need the engine
(`step_to_drop_floor` reads the map and objects through it), the dungeon path
has no fixture for the reasons in the note of #1548 (an ego item, a level
below 10, a level-12 start), and a confused Borg on stairs has no fixture
either. The Cemetery save was not replayed.

### What is left

#1549 (the same step in `borg_drop_hole` and `borg_drop_slow`). Nothing new.
