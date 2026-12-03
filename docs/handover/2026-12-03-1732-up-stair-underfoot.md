## 2026-12-03: The up staircase underfoot, taken in the think that chose it (#1732)

P8, as a fix of the death of Rogue 997402916 (Half-Troll), from borg-zoo run
47013395228, specimen `4.2.6-reborn-rust-trackp-d6a9412c`. Owner, 2026-12-03;
RULES 28. The up counterpart of #1174.

## Done

- `stairs_take_up_underfoot` (new, shipped 1). In `borg_leave_level`, once
  the bored code has decided to go up (`stair_less`) and the Recalls to town
  have had their turn, a Borg standing on an up staircase presses `<` in
  that think, after the leave-level prep spells (as #1174). The note is
  "# Taking the up stair underfoot (#1732)". The rule is
  `borg_flow_stairs::up_underfoot_allowed`. It does not apply:
  - under `OPT_birth_force_descend`;
  - while `recall_holds_up_stair` holds (the DL1 Recall hold);
  - while stair scum (#1061) is active (see *Found*).
- 0 is the earlier play, kept in `harness/pborg-legacy-defaults.yaml`.
- Tests: the rule's unit tests (`borg_flow_stairs::up_underfoot_tests`) and
  `engine/tests/test_up_stair_underfoot.py`, which plays the Rogue to game
  turn 11,500 at 1 (the note at 11,471, then "You enter a maze of up
  staircases.") and at 0 (no note, "Bored but unable to flow to up stairs.").

## Found

- **Stair scum is left alone, which the issue did not ask for.** The first
  version took the staircase whenever the rule's other guards passed. Three
  of the four smoke games then changed: stair scum's own take
  (`borg_stair_scum::leave`) runs later in the same think, and it holds a
  second same-turn return to town ("waiting before another same-turn return
  to town"). The early take skipped that hold and its bookkeeping. With
  stair scum active the staircase is now left to it, so the 432 thinks the
  issue counts under stair scum play as before, and the take covers the
  thinks nothing caught. Smoke: 4/4 identical to `smoke-borg-rs`, no
  re-record.
- Replays with `harness/run.sh` (seed 997402916, race 7, class 6, 100,000
  turns, `exact,menu`):
  - At 0 the Rogue dies to the floating eye at 14,659 with 6,228 keys, as in
    the zoo.
  - At 1 it takes the up staircase at 11,471 instead of reading the twitch
    Recall, and lives to the cap at CL6, max DL1. The take runs three times
    in the game (11,471, 70,241, 73,633).
  - Named cases, not a measurement.
- CI's `test_stranded_no_upstair` (#1711) plays seed 325's Mage to 93,000
  turns at shipped settings and expects a bounce at 91,307. At 1 the Mage
  takes the up staircase underfoot at 59,591, so the game differs from
  there and that bounce never comes. The test now plays that seed with
  `stairs_take_up_underfoot` 0, the game it was recorded on. #1731 changes
  the same line for its own switch (the same think, 59,591): whichever
  merges second sets both switches to 0 there.
- The note carries #1732. The issue's text gave "(#1725)", which is the
  number of the other issue; its PR (#1731) has its own note, "# Taking the
  up staircase underfoot instead of Recall (#1725)".

## Left, and for the owner

- Not measured (RULES 14). The zoo should count the takes at 0 and 1, and
  the town trips after them.
- At 1 this Rogue stays on DL1 to the cap. Town and DL1 alternate when
  "nothing reachable left within radius" sends it up on arrival. That
  alternation was there before (caution pressed `<` one think later); the
  take does not add or remove it. #604 is the nearest open issue.
- #1731 (#1725) touches the same files and the same game. The two are
  independent in code. With both merged, this take comes first at 11,471
  (the bored code runs before the twitch fallback), so #1731's replay of
  this Rogue at its switch on will show this note there, not its own.
- Owner's decision: whether stair scum should also take the staircase in
  the same think. It would drop its same-turn hold, so it is not done here.
