## 2026-12-03: The up staircase underfoot, taken in the think that chose it; no mixed exploration under stair scum (#1732)

P8, as a fix of the death of Rogue 997402916 (Half-Troll), from borg-zoo run
47013395228, specimen `4.2.6-reborn-rust-trackp-d6a9412c`. Owner, 2026-12-03;
RULES 28. The up counterpart of #1174.

## Done

- `stairs_take_up_underfoot` (new, shipped 1). In `borg_leave_level`, once
  the bored code has decided to go up (`stair_less`) and the Recalls to town
  have had their turn, a Borg standing on an up staircase presses `<` in
  that think, after the leave-level prep spells (as #1174). The note is
  "# Taking the up stair underfoot (#1732)". The take is
  `borg_think_dungeon_util::take_up_underfoot`, the rule
  `borg_flow_stairs::up_underfoot_allowed`. It runs after the bored "Going
  up" decision and after the two upward fallbacks of a failed descent
  ("Down stairs out of reach", #1098; "No down stair to dive by", #1173). It
  does not apply:
  - under `OPT_birth_force_descend`;
  - while `recall_holds_up_stair` holds (the DL1 Recall hold), judged at
    caution's `caution_danger_horizon`;
  - when stair scum (#1061) takes the staircase itself
    (`borg_stair_scum::takes_up_underfoot`: the mode applies, the Borg is not
    stranded, has a route, and up staircases are usable; see *Found*).
- 0 is the earlier play, kept in `harness/pborg-legacy-defaults.yaml`.
- Tests: the rule's unit tests (`borg_flow_stairs::up_underfoot_tests`) and
  `engine/tests/test_up_stair_underfoot.py`, which plays the Rogue to game
  turn 11,500 at 1 (the note at 11,471, then "You enter a maze of up
  staircases.") and at 0 with #1725's `recall_stairs_first` 0 (no note,
  "Bored but unable to flow to up stairs.", then "Recalling (twitchy)");
  and a phase of the `leave-level-upstairs` fixture (`LeaveLevelUpstairsTest`):
  on an up staircase with no down stair, the #1173 fallback queues `<` at 1,
  and nothing at 0 (with `recall_stairs_first` 0).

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
  re-record (also after the review fixes and the merge of #1731). The
  mixed-exploration switch below changes three of them; see there.
- Replays with `harness/run.sh` (seed 997402916, race 7, class 6, 100,000
  turns, `exact,menu`):
  - At 0 the Rogue dies to the floating eye at 14,659 with 6,228 keys, as in
    the zoo.
  - At 1 it takes the up staircase at 11,471 instead of reading the twitch
    Recall, and lives to the cap at CL6, max DL1. The take runs three times
    in the game (11,471, 70,241, 73,633).
  - Named cases, not a measurement.
  - After merging `track-p` with #1731 (`52481052`): at 0 the Rogue now
    lives to the cap too (CL7, max DL2): #1725's take presses `<` at the end
    of the same think instead of the Recall. At 1 this take comes first, at
    the "Going up" decision, and the game is the one above (CL6, max DL1).
- CI's `test_stranded_no_upstair` (#1711) plays seed 325's Mage to 93,000
  turns at shipped settings and expects a bounce at 91,307. At 1 the Mage
  takes the up staircase underfoot at 59,591, so the game differs from
  there and that bounce never comes. The test now plays that seed with
  `stairs_take_up_underfoot` and `recall_stairs_first` both 0 (#1731 had
  set its own), the game it was recorded on.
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
- #1731 (#1725) is merged into `track-p` and into this branch. The two
  switches overlap on this Rogue: either takes the staircase at 11,471,
  this one earlier in the think.

## Review of #1735 (Codex, GPT-6, on `cddfc2ea`)

- P2, a stranded stair scum: fixed. The take now defers to stair scum only
  when `borg_stair_scum::leave` would take the staircase (not stranded, a
  route, up staircases usable), not whenever the mode is active.
- P2, the two upward fallbacks: fixed, with the fixture phase above.
- P3, the danger horizon for the Recall hold: fixed, caution's
  `caution_danger_horizon`.
- The Rogue test's switch-off case pins `recall_stairs_first` 0 and checks
  that the think reads Recall, as the review suggested.

## Re-review of #1735 (Codex, GPT-6, on `043cd0f6`)

- P3, the stair-scum probe ran before the switch: fixed. The switch, the
  decision to go up, the staircase underfoot and forced descent are checked
  first; the Recall hold's danger estimate and then the stair-scum probe
  only after. On the previous build the Rogue's game at 0 had the same keys
  but 446 thinks with one more preparedness check in `trace-core.jsonl`
  (the probe's map); now the switch at 0 reads nothing.
- Owner's decision: whether stair scum should also take the staircase in
  the same think. It would drop its same-turn hold, so it is not done here.

## No mixed exploration under stair scum (owner, 2026-12-03)

The owner kept the stair-scum check above as it is, and asked for the cause
of the early boredom to be fixed in this issue: "the issue is that we have
mixed exploration and stair scum active at the same time".

- What happened: a weak character (max HP below 28, no detection) arrives
  on DL1 with both modes on. Stair scum's safe area rejects every frontier
  grid the mixed walk (#1098) targets, so the walk finds nothing and marks
  the level done on the first think ("Mixed exploration: nothing reachable
  left ... (0 frontier grids known)"), and `borg_leave_level` leaves on its
  own path, not stair scum's. In the smoke games before this change the mage
  marked 511 levels so, the priest 222, the warrior 102.
- `explore_mixed_not_in_stair_scum` (new, shipped 1): `mixed_active` is false
  while `borg_stair_scum::active` holds. Ordinary exploration and stair
  scum's own rule then run, and the level is left by
  `borg_stair_scum::leave`, with its same-turn hold. 0 is the earlier play
  (`pborg-legacy-defaults.yaml`, and the test default).
- Smoke at 1: three of four games change (warrior 3,829 keys against 3,487,
  mage 6,575 against 6,598, priest 3,664 against 3,169); all three alive at
  the cap at CL3, DL1, as before; the overexert mage dies as before. The
  mixed walk's "nothing reachable left": mage 0, priest 0, warrior 13 (after
  stair scum ends). `smoke-borg-rs` is re-recorded in this PR. Named games,
  not a measurement (RULES 14).
- Tests: `engine/tests/test_mixed_stair_scum.py` plays smoke mage-2 (seed
  102) to turn 700: at 1 no "nothing reachable left" and stair scum's own
  "taking the stairs"; at 0 the walk marks a level done with 0 frontier
  grids. Unit test of the test default in `borg_flow_dark.rs`.
- Recorded games pinned to 0 because they were recorded with both modes on:
  `test_up_stair_underfoot.py` (the Rogue), `test_stranded_no_upstair.py`
  (seeds 321 and 325), `test_unknown_consumables.py`.
- After merging `track-p` with #1733 (#1728, the Rogue's pebbles kept and
  thrown) the Rogue plays another game; `test_up_stair_underfoot.py` also
  pins `junk_keep_unlaunched_ammo` and `attack_throw_unlaunched_ammo` to 0,
  the game it was recorded on. Smoke is unchanged by that merge.
- Left: the zoo should compare the switch at 0 and 1 on weak starts (time on
  DL1, town trips, deaths before CL5). Not measured.

## Re-review of #1735 (Codex, GPT-6, on `ca245a12` and `2a4cd111`)

- P3, a mixed route committed before stair scum began (max HP drained below
  its threshold mid-route) could still be continued by `borg_flow_old`:
  fixed. The mixed walk records the commit of its route
  (`FlowState::mixed_seq`), and `borg_flow_old` drops that route, and only
  that one, while stair scum holds the mixed walk
  (`borg_flow_dark::drops_mixed_route`; note "# Dropping the mixed
  exploration route: stair scum is active (#1732)"). Ordinary dark routes
  continue. Unit test `only_the_mixed_walks_own_route_is_dropped_under_stair_scum`.
- P3, the CALIBRATION.md row for `explore_mixed_not_in_stair_scum`: added.
- The PR body's generated-by footer (RULES 4): removed.
