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

- Two engine tests broke on CI and are fixed here:
  `test_attack_wares` (wand aimed and its menu answered) and `test_idle_use`
  (combat before idle use). Both start on a synthetic level with no
  staircase known, so the rule acted at once and the Borg explored away
  (the wand test ran out of its 60 keys before the wand result was printed).
  They test ware and idle use, not exploration, so both now pin
  `explore_stair_exit_stranded: 0`, the pre-#1711 play for such a start.
  All 37 plain engine modules pass locally.

- Review of #1715 (relayed on the PR), fixed:
  1. Being leashed again did not drop the flow planned while stranded:
     `borg_flow_old(GOAL_DARK)` (`borg_think_dungeon.rs`, "Continue
     flowing") followed it on. #1098's `replan_on_new_stair` already drops
     it when the new staircase starts breadth-first or mixed exploration,
     but not past their range, nor when #1533's route to an up staircase
     comes back. `borg_leash::stranding_change` now reports both
     transitions; on `Ended` the think drops a `GOAL_DARK` flow. Each
     transition leaves a note with its reason and the known staircases:
     "# Stranded (<reason>; up staircases known U, down D): ..." and
     "# Leashed again (up staircases known U, down D): ...".
  2. `engine/tests/test_stranded_no_upstair.py`, at shipped settings: seed
     325's Human Mage bounces (#1705) at game turn 91,307, is stranded with
     a down staircase known and no up one, explores C's way, is leashed
     again when it sees the up staircase (92,607), drops the stranded flow
     and plans mixed exploration on the same think. Without the drop it
     steps on and plans it at 92,617: the test fails (checked). About 40 s;
     a long seeded game, so a new rustc can change it (borg-zoo#942).
  3. The trap weights are integer: 100 / rarity, so x8 makes the teleport
     rune about 8.3 times as likely (100 -> 12, 50 -> 6); the docs say so.
- Re-review of #1715 (ChatGPT, at `ddaf57ce`, before the fixes above):
  finding 1 narrowed to a route coming back to a known up staircase with
  no new staircase; `Stranding::Ended` covers it (any change of the
  predicate, and only `GOAL_DARK` is dropped). Finding 2 also asked for that
  case and a legacy-off check: the test file adds seed 321's Human Rogue
  (a Phase Door at game turn 48,183 strands it with an up staircase known
  and no route; leashed again at 48,438 with no new staircase) and a
  synthetic DL2 start stranded at the shipped setting and never at 0.
- Merged `track-p` `ed809f47`; smoke re-recorded: only
  `smoke-mage-overexert-4`'s notes change (the new stranding note), keys
  and outcome unchanged. All 38 plain engine modules pass locally.

## Left, and for the owner

- Not measured (RULES 14). Zoo requests, `9c0a3865` against `ea2e855d` at
  shipped settings: borg-zoo#944 (normal world pilot, and the two #1711
  deaths from birth) and borg-zoo#945 (pilot in `teleport-traps-x8`).
  `ea2e855d`'s `make-world.py` has no `trap_favour`, so the control's world
  must be generated by the new script (the data only; the engine is the
  same); #945 asks the zoo to do that or say it cannot.
- The stair bounce (#1705) is unchanged: it still needs a known down
  staircase, and the Borg may now wander farther from it.
