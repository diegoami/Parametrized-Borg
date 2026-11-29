## 2026-11-29: The ranked plan and the wear trial agree on a swap (#1505)

The recorded level 11 High-Elf Paladin `Borg261129160817` (Track P build
`213ba7a8`) wielded 976 times, alternating 'Narthanc' and a War Hammer
<+1 STR>, at full HP and zero danger. The canonical case is borg-cemetery
PR 177. The analysis is on the issue.

## Found

- The two weapon choosers weighed the swap differently, as the
  CALIBRATION.md section says. The routine trial (`borg_wear_stuff`) keeps
  the displaced weapon in the pack. The ranked plan (`gear_plan`) removes
  the candidate's pack copy and the displaced weapon from the load.
- The Borg's load, 1,324 to 1,329, was over the speed threshold of
  'Narthanc' (carry limit 2,200: 1,320) and under the hammer's (limit
  2,400, from +1 STR: 1,440). A -1 speed is worth about 57,500 power.
- 'Narthanc' to the hammer: the trial (2,647,280 against 2,700,607). The
  hammer to 'Narthanc': the plan, which saw no slowdown. The trace names
  both `borg_wear_stuff`.
- The recorded save does not hold the loop on reload: the Borg reads a
  Scroll of Detect Invisible, the load falls under 1,320 and the
  disagreement ends. In the live run the swaps ran first each think and the
  load never fell.
- The anti-loop guards did not engage. The artifact-worn tracking and its
  cooldown run only on the legacy path, and 'Narthanc' is worn by the plan.
  The cooldown test is `timer > 10`, the C Borg's (`borg-item-wear.c:811`),
  so it blocks only an artifact worn long ago. `wear_best_max_bounces`
  (1,300) was not reached by 976 wields.

## Done

- New flag `wear_ranked_power_check` (shipped 1). The plan's upgrade is
  declined while the whole-kit trial, now `trial_power` in
  `borg_item_wear.rs`, scores the swap below the power measured now. The
  ranged-coverage veto of `wear_trial` is not part of it. A combat weapon
  still replaces a worn digger (#1361).
- Native cases `weight-swap-loop` and `weight-upgrade`
  (`engine.rs:setup_test_weight_kit`, `borg_item_wear.rs:weight_fixture`,
  `WeightSwapLoopTest`, added to CI). The first fails at 0 with "2 weapon
  changes"; the second shows a genuine upgrade still worn at 0 and at 1.

- From the Codex (GPT-6) review of the PR: the ranged-coverage veto is
  measured while the candidate is worn again (`trial_power` returns it; my
  split had read it after the restore); a declined plan upgrade leaves its
  slot's candidates to the routine trial; the town organizer applies the same
  check. Native cases `weight-swap-ranged` and `weight-third-weapon` added.
  Both fail on the first version of the PR and pass now.

- From the Codex rereview of the PR: a plan-owned piece the routine trial
  tries after a veto keeps `allows_ranked_wear` for each target (the weapon
  slot, each finger), so a sticky ring is never scored as removable.

## Checked

- `cargo clippy`, `cargo fmt --check -p borg-reborn-rs`,
  `scripts/check-param-citations.py`.
- `engine/tests/test_stair_handoff.py` (the whole file, the stair-handoff
  test build): 48 tests pass, `DiggerSwapLoopTest` included.
- The smoke suite on the default core plays the same games as
  `harness/reference/smoke-borg-rs`: 4 of 4 runs identical, with the
  Cemetery tools at `death-tools-pin.txt`.
- The recorded checkpoint, reloaded with the instrumented build before the
  change, as described above.

## Not checked

- The town organizer's use of the check: by inspection only, no native town
  case. The review's direct native check of it is not in the repository.
- The sticky-ring guard of the fallback: a unit test of `allows_ranked_wear`
  only, no native ring case.

- The recorded 976-wield streak itself (the save does not hold it) and a
  zoo run. The effect of the flag on whole games is the smoke suite's, and
  the zoo's to measure.

## Left

- The wear cooldown: ranked wears are not recorded, and the test is
  inverted. The new check removes this loop; a loop between two other
  choosers would still run up to `wear_best_max_bounces`. For the owner to
  route.
- The Paladin carried 34 healing potions at its weight limit and ran at
  -1 speed with 'Narthanc'. Whether the potion count should account for
  weight is a separate question for the owner.
- The plan's weight model (`gear_plan` removes the candidate's copy and the
  displaced piece) is unchanged. Only the wear step checks the real load.
