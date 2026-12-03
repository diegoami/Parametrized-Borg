# 2026-12-03: How a level is lost to breeders: by count, by power, or never (#1740)

Track P, P8. From Gnome Paladin 1285833235, who died in all six breeders-x8
arms of borg-zoo run 47159371704 (`reborn-p8-6bac5b6f-breeder-poison-pilot`,
borg-zoo#756). Based on `track-p` at `da1e83a1`. Taken over by this session
on the owner's word ("Take over 1740"); no earlier branch or PR existed.

## Done

- `caution_breeder_lost_mode` (new, mode 0..2, compiled 0, **shipped 0**). The
  owner asked, during the work, for "a setting to turn the level lost branch
  completely off", so the issue's flag became a mode:
  - **0:** the play before #1740. More breeders known than
    `caution_breeder_hunt_max_count` lose the level at once (policy 3 or more),
    and so does the rate test.
  - **1:** by the Borg's power. The count loses nothing by itself. On a judged
    think the level fails when the rate test fails, or when the fight's cost is
    at or above the HP plus the healing carried. The cost is the damage-only
    danger where the Borg stands, times known / (kills − weighted births),
    times `caution_breeder_lost_cost_percent`. Lost after
    `caution_breeder_stoppable_confirm` failed thinks in a row. The note names
    the test ("Breeders cannot be stopped" or "Breeders cost more than the
    Borg can pay") with its numbers.
  - **2:** never lost to breeders. `breeders_in_danger`, the one-think stand
    pause, still applies.
  - In every mode the count still limits the hunt below CL10.
- `caution_breeder_lost_cost_percent` (new, 100): the cost's weight in mode 1.
- Code: `note_breeders_stoppable` and the helpers `clear_turns`,
  `breeder_fight_cost`, `breeder_fight_affordable`, `carried_healing`
  (`borg_caution.rs`). Healing doses at their HEAL_HP minimum (object.txt; the
  same table as `borg_blind::heal_dice`), at most the max HP. A spell's 1000
  counts as 100 doses.
- Unit tests in `borg_caution::breeder_policy_tests`: the issue's two Paladins
  (8 mice, paid by HP 29 and five Cure Light Wounds, not by HP 10 and none),
  the edges, and the healing count.
- CALIBRATION.md section, pborg.yaml, and pborg-legacy-defaults.yaml (0). The
  citation fixer moved the citations below the change to their new lines.

## Checks

- CI's four commands pass: fmt, clippy, and the workspace and release
  borg-core tests.
- Smoke on the default core at shipped settings (mode 0): 4/4 identical to
  `smoke-borg-rs`, so no re-record.
- Replay of Paladin 1285833235 (race 4, class 5, breeders-x8, 100,000 turns,
  `exact,menu`, `PBORG_SET=borg_param_caution_breeder_lost_mode=N`):

  | mode | result | mice slain | level lost |
  |---|---|---:|---|
  | 0 | dead at 33,497, CL4 (as the zoo) | 14 | 32,876, by count (8 known) |
  | 1 | alive at the cap, CL6, max DL2 | 35 | 33,006, by rate: 15 known, 0.59 births, 1.00 kills a turn; Recall at 33,514, out at 33,790 |
  | 2 | alive at the cap, CL6, max DL1 | 68 | never |

  These are named games, not a measurement (RULES 14). In this game the cost
  test never fired, so its threshold is untested in play.

## Left, and for the owner

- **Which mode ships.** RULES 28 ships a fix on. The issue asks for the
  setting off by default and a zoo pilot of shipped against the new setting.
  This PR follows the issue and ships 0. Turning it on is a one-line change in
  `harness/pborg.yaml` plus a `smoke-borg-rs` re-record.
- A zoo pilot (normal world and breeders-x8) of modes 0, 1 and 2. Mode 2
  removes the lost-level flight entirely, so it needs the normal world too.
- `caution_breeder_lost_cost_percent` is a hypothesis.
