# 2026-12-03: The walk-away dead end: Phase Door, then Recall, melee last (#1727)

Track P, P8. From the Rogue death of borg-zoo run 47013395228 (#756, Track P
`d6a9412c`), cemetery case
`D-9f954f62c3a9d5dd1331868a16af05271419964adb8139cf7a3dd58a5342d9f8`.
Based on `track-p` at `d6a9412c`.

## Found

The Rogue arrived by Word of Recall at (93,18) on DL1. It was in a dead end
whose only way out, (94,18), was next to a floating eye. It had no ammunition,
no flask and no spare dagger. It died beside the eye 3,009 game turns later,
with a Phase Door scroll unread.

**Which flows bypassed the walk-away closure.** `caution_walk_away_immobile`
closes the eye's eight squares to the ordinary flows, but two paths stepped
the Rogue back into them:

1. `borg_flow_direct` (`borg_flow_dark.rs`; the dark flows' "dark-1"/"dark-2"
   direct walk to a nearby goal). It checks only icky and wall grids, not the
   walk-away reach. On arrival, the think after `boost_bravery_3` stepped east
   into the reach through it.
2. The stuck think's "No monsters here" reset (`borg_think_dungeon.rs`). It
   wiped every kill record, the eye's included. With the eye forgotten,
   `borg_twitchy` (`borg_flow_misc.rs`) stepped into its reach ('6'), and
   `walk_away_step` stepped back out ('4'), think after think.

The Phase rule (#584) refused every Phase Door there, with "no enemy on an
adjacent square". After the rule's first fix, the landing check still refused:
the sampler counts a draw that lands on no known floor as scary, and the Rogue
knew no grid around its dead end ("100 scary landing grids of 100, 100 of them
never seen", #1066's gate).

## Done

Two commits, each behind its own switch, shipped on (RULES 28), legacy 0.

1. `caution_walk_away_no_bypass` (the bypass, local to the flows above):
   - `borg_flow_direct` does not walk to, or through, a walk-away reach.
   - `borg_twitchy`'s random step skips such a grid; its all-walls scan counts
     it as a wall (with no other square it rests).
   - The stuck think's reset keeps the records of walk-away monsters
     (`stuck_reset_keeps`) and clears the rest.
2. `caution_walk_away_dead_end` (the owner's rule). It acts only when all
   three hold:
   - the grids the Borg reaches without entering a walk-away reach hold no
     staircase, never-seen grid, closed door or rubble (`dead_end_pocket`);
   - every way out passes a walk-away monster;
   - no attack results from where it stands (`borg_attack_estimate`). A
     ranged attack just used and not yet resolved (`successful_target < 0`)
     counts as an attack, so the rule does not read Phase Door in the round a
     miss skips (`missed_before`).

   It runs once the dungeon think's ordinary actions found nothing, before the
   bravery boosts and the twitchy step. Then, in order:
   - Phase Door, as its own site `walk-away dead end` (docs/PHASE-DOOR.md):
     neither #584's rule, nor a landing check, nor #1066's never-seen gate
     vetoes it, as in C's twitch phase. A landing back inside is tried again
     at the next think, while scrolls last.
   - Word of Recall, then Deep Descent.
   - Melee only as the last resort: no escape item left, HP falling (lower
     than at the last think in the same dead end, and below the maximum), and
     no other monster seen this think. It steps through the pocket to a way
     out next to the monster, then strikes ('+' and a direction). It is
     re-checked every think, and ends if another monster appears, an escape
     comes back, or the level changes. `walk_away_step` does not step away
     from that melee (`dead_end_melee_holds`).

## Checked

- Unit tests (`dead_end_tests`, borg_caution.rs): the Rogue's map is a dead
  end with one way out; a clean way out (staircase, never-seen grid, closed door, rubble) is
  none; a closed room and a Borg standing in the reach are none; a larger
  pocket counts every way out; with a missile the rule stays out; melee only
  as the last resort; the rule sits after the ordinary think and before the
  twitch. 1345 borg-core tests pass.
- Engine fixtures (`BORG_TEST_DEAD_END`, `engine/tests/test_dead_end.py`, in
  `test-engine.sh --fixtures`), on the shipped profile and the engine's own
  races and kinds:
  - `no-missile`: Phase Door is read.
  - `missile`: with a launcher and arrows the rule stays out, and the
    ordinary attack shoots at the eye from out of its reach. In the next
    think a miss is pending, and the rule still stays out.
  - `mobile-threat`: a hasted kobold in view, a threat by #736's test. The
    attack shoots the kobold first, acting every think. With the kobold dead,
    it shoots the eye.
  - `no-line-of-fire`: with arrows and the eye out of view, there is no
    attack, so condition 3 holds and Phase Door is read.
  - `clean-way`: a staircase in the pocket; nothing changes.
  - `melee`: with the HP holding, nothing. With the HP falling, a step to the
    way out, then a blow. A second monster ends the melee.
- PR #1167's eye fixtures of #1139/#1150 (unmerged), run locally on this
  branch on `pborg.yaml`, both switches on and off: all 8 cases pass in both
  arms. They are not committed here; they stay #1167's.
- Smoke (borg-rs core, shipped settings): 4/4 runs identical to
  `smoke-borg-rs`. No re-record.
- Replays (`rerun-death.py --any-build`; the local rustc gives another binary
  hash, but the original key stream reproduces):
  - Rogue 997402916: at turn 11,651, its first think in the dead end, it
    notes the case, reads its only Phase Door and leaves. It is alive at
    the 100,000-turn cap at CL6 (the recorded game died at CL3). With only
    the first commit, it is also alive at the cap, but at CL3, sitting at
    (93,18) for about 88,000 turns.
  - Necromancer 453254028 (#1125, cemetery
    `D-88768638033650b62916128147e2e9ee8ce6e53590c6d119d2d538df88f09e08`):
    alive at the case's stop (78,336 turns, CL6; the recorded game died to
    a floating eye at 77,923). The dead-end rule never fires. The key
    stream is identical with both switches set to 0, so this play is
    unchanged.

## Left, and for the owner

- **Not measured** (RULES 14). After the merge, a zoo comparison on eyes-x8,
  `caution_walk_away_dead_end` and `caution_walk_away_no_bypass` on against
  off. It does not gate; it is to be filed as a zoo request.
- Owner decisions taken here, to confirm:
  - The dead-end Phase Door has no landing check and no never-seen gate.
    With one, the Rogue's Phase was refused: it knew no grid around it.
  - "HP falling" is the HP lower than at the previous think in the same dead
    end. A paralysed Borg loses HP between its thinks, so the melee starts
    within one gaze cycle of the first blow taken.
  - Condition 3 asks what attack results from where the Borg stands. A
    firing grid more than two steps away is not looked for;
    `borg_flow_kill_aim` already moves up to two squares to line up a shot.
- `walk_away_step`'s cornered Phase site (#1147) keeps its landing check.
  Only the dead-end site drops it.
