## 2026-12-02: No up staircase known on the level: every leash off (#1711)

P8, as a fix of the two Track P DL1 deaths of borg-zoo run 46960055294
(Elf Paladin 1194051723, Elf Druid 799968561). Owner, 2026-12-02; RULES 28.

## Done

- A third clause of `borg_leash::stranded` under the existing
  `explore_stair_exit_stranded` (#1533, shipped 1): in the dungeon, while no
  up staircase is known on the level (`st.stairs.less` empty), the Borg is
  stranded: breadth-first and mixed exploration plan nothing (C's methods
  explore), and the exploration, pick-up, kill, door-search, return and
  stair-scum leashes are off. It reads the staircase list live, so no new
  state.
- Owner decisions (2026-12-02, on the pseudocode): a known down staircase
  is no anchor; the town's up staircase on DL1 counts like any other; once
  an up staircase is known the leashes apply again (the #1533 "for as long
  as that holds"). A first version had a switch of its own
  (`explore_unleash_no_upstair`); the owner then asked that
  `explore_stair_exit_stranded` cover it ("should also cover the situation
  when the borg does not know where the up ladder is"), so it is gone. No
  setting restores the play before #1711 alone (0 also drops #1533's
  cases): the zoo compares against the specimen `ea2e855d`.
- The stranding notes now read "teleported, or no known up staircase
  reachable".
- `scripts/make-world.py` gains `trap_favour` / `trap_favour_weight`, and
  `harness/worlds/teleport-traps-x8.txt` makes the teleport rune 8 times as
  likely against every other generated trap (owner: "also in a world where
  teleport traps are more frequent"). Trap counts, depths and monsters are
  the game's own.

## Found

- With connected stairs a descent creates an up staircase underfoot
  (`cmd-cave.c:137`, `gen-util.c:433`), so a level reached going down starts
  leashed as before. The rule acts on levels reached going up (the arrival
  is a down staircase, as after a #1705 bounce), by a trap door or Recall,
  until an up staircase is seen.
- "No leash" includes C's leashes (owner, 2026-12-02: "make sure that no
  leash means also no C-leash"). Every C leash goes through `stranded`:
  `borg_get_leash` reads C's own unbounded 250 (exploration and pick-up
  distances, the vein and door searches), `borg_flow_far_from_stairs_dist`
  and `borg_leash::beyond` are never beyond (C's `borg_flow_cost_stair`
  test, also the take-nearness check), `far_while_near` answers "not far"
  and skips C's up-staircase filter (pick-up and kill), and
  `return_leash_with` gives none (C's "Return to Stair"). C's
  up-staircase filters need a known up staircase anyway. The unit tests
  read the legacy defaults (switch 0), so they test the verdict, not the
  wired switch; the smoke game below shows it acting.
- Smoke (rustc 1.100.1, the zoo's): 3/4 games identical to
  `smoke-borg-rs`. `smoke-mage-overexert-4` starts on DL2 with no staircase
  known, so the rule acts from turn 11. At turn 1,631 the unleashed Borg
  picks up copper one step away instead of leaving, and later dies to a
  cave spider at turn 2,596 (it was alive at the 6,001 cap). One game,
  re-recorded in this PR.

## Left, and for the owner

- Not measured (RULES 14). Zoo requests at the PR head `9348b112`:
  borg-zoo#944 (normal world pilot, and the two #1711 deaths from birth)
  and borg-zoo#945 (pilot in `teleport-traps-x8`), `off` against `ship`.
- The stair bounce (#1705) is unchanged: it still needs a known down
  staircase, and the Borg may now wander farther from it.
