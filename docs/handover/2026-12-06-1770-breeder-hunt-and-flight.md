## 2026-12-06: breeder hunt, corridor stand and the unarmed flight (#1770)

Branch `task/P8.1770-breeder-hunt` from `c54682c7`. Gameplay evidence stays
with the issue (RULES 12); this note keeps the code facts. Four switches,
all shipped on (RULES 28); the 0 setting is the earlier play. None is
measured (RULES 14): the zoo has not played them.

1. `kill_flow_sleeping_close` (1): `borg_flow_kill` no longer skips a
   **sleeping** monster two grids away (C skips it so as not to give it a
   free hit; owner: that fear does not apply to a sleeper).
2. `caution_breeder_hunt_before_take` (1): a breeder in view is hunted
   before an item is picked up (C's order puts the item within 5 steps
   first; the repository never decided that).
3. `caution_breeder_choke*` (on, 1): in a room with breeders, fall back to a
   corridor grid, wait and strike, fall back again when breeders take over,
   give up when nothing comes (`borg_caution::breeder_choke`). Untested in a
   real game. It does nothing once the Borg is leaving or fleeing.
4. `caution_unarmed_leave` (1; owner: "danger high and no ranged attack, so
   back to the stairs, period"): any monster in view (not only breeders)
   whose danger at its grid is over `avoidance / 3` (the hunt's own refusal)
   with no ranged attack at all (`borg_ranged::carries_missile`) sets
   `goal.leaving` and `goal.fleeing`, latched for the level
   (`borg.unarmed_fled`), and no object is taken or scummed for
   (`borg_think_dungeon`, `borg_think_dungeon_util`).

A fifth change, reading breeder danger by hit points only in the flow, was
tried and rolled back at the owner's word (too dangerous).

### Replays (single starts, not comparisons)

Elf Priest 161940965, 100,000 turns, build with all four on: alive at the
end (CL6, `max_depth` 1; the stair-scum mode keeps a low-HP Borg near the
stairs, which is why). Switches off reproduces the zoo death (key-identical,
dead at 53,270). Rule 4 fired on 11 levels, all with no flask in the pack.

A first version judged "no ranged attack" per target
(`focused_ranged_attack`) and fired 28 times, 10 of them with 5 to 20
flasks in the pack: a target out of throwing range, or a monster behind
another in the line, gave "none" and the Borg threw a flask the next think
(Priest, game turn 16,356). The rule now asks `borg_ranged::carries_missile`
(the Borg's own means: launcher ammunition, a flask beyond the lantern's
reserve, throwable ammunition, a reliable attack wand/staff/rod, a ready
attack spell or activation), as the owner put it: "no ranged attack
whatsoever".

Why the Priest runs out of flasks (read from the replay log): gold comes in
13 piles (13 to 140) in 100,000 turns, and flasks are bought after a find;
20 flasks last about 8,000 turns of throwing at everything on DL1. Stair
scum (#1061) makes about 900 town visits per 18,000 turns, with or without
rule 4. The owner left both alone ("unarmed flight enough").

### CI findings on the first push (PR 1771)

- The compiled-defaults reference (`smoke-borg-rs-defaults`, played with
  `BORG_CORE_OVERRIDES=off`) is a second reference that a change of play
  re-records; the first re-record missed it. Re-recorded at `0257a8fe`.
- Three engine tests replay recorded games and pin later switches to their
  earlier values (`test_up_stair_underfoot`, `test_stranded_no_upstair`,
  `test_unknown_consumables`); the four switches of this task are now pinned
  to 0 there.
- In the defaults game the smoke Priest (seed 103) now dies at game turn
  7,581 to a crow on DL1 at CL2 (HP 5/14, no Phase Door left, studying a
  prayer with the crow adjacent); the old reference was alive there. Rule 4
  fired in that game from turn 4951, where it leaves the old reference. A
  single start proves nothing either way (RULES 14); it is one more reason
  for the zoo comparison. At the shipped settings (`smoke-borg-rs`) the same
  Priest is alive at 20,096 turns.

### Review of #1771 (Codex, head 799f6205)

- P2, loot during the flight: the guard sat on two call sites; the think
  has about ten take flows and several `borg_flow_old(GOAL_TAKE)`
  continuations (the brave branch, the stair-failure fallbacks).
  `borg_flow_take`, `borg_flow_take_scum` and `borg_flow_old(GOAL_TAKE)` now
  refuse while `unarmed_fled` is set, whichever branch asks.
- P2, corridor retreat: a stand begun on two adjacent breeders fell below
  both thresholds after the first step and the hunt walked back in.
  `borg.breeder_choke_on` keeps the stand going through the walk, the hold
  and its bounded wait; it ends on a give-up, no breeders engaged, other
  monsters near, low HP, a status effect, or no exit. Unit-tested on the
  decision (`a_retreat_under_way_goes_on_below_the_thresholds`); the walk
  itself is still not seen in a real game.
- P1, the defaults Priest: with the loot guard central, the smoke Priest
  (seed 103, defaults) is alive at 20,096 turns, CL3; the run now leaves the
  old reference at game turn 7,432. The earlier death at 7,581 is not
  explained, only no longer reached on this build. Both smoke references
  re-recorded again.
- Priest 161940965 replay on this build: alive at 100,000 turns, CL6, max
  depth 1; rule 4 fired on 11 levels. One start; not a comparison.

### Priest flasks (owner, after the review)

Owner: "increase both staple and knee for the priests". Chosen by me, not
given: `town_staple_oil__priest` 8 -> 12 (full-value flasks before the 80%
decay) and a new class value `town_oil_flasks__priest` 15 (the thrown-oil
curve's half-value point, 10 for every other class). Both in `pborg.yaml`
and in the compiled class defaults (`params.rs`); the nine-class test table
is updated. A hypothesis, not measured (RULES 14). The Priest's shipped
smoke run (seed 103) leaves the old reference at game turn 7,611 (a changed
purchase); the defaults game is unchanged. `smoke-borg-rs` re-recorded.
The town-loadout tests that play a Priest are skipped in this container
(they need another build) and were left to CI.

### Re-review of #1771 (Codex, head ca986a6c)

- P2: the corridor walk commits its destination as a flight (`GOAL_FLEE`);
  when the stand ended (or the unarmed flight took over) the route stayed
  committed and the flight resumed it before looking for stairs. The stand
  now remembers the flow's `commit_seq` (`borg.breeder_choke_route`);
  `choke_off` drops the route (`goal.type_0 = 0`) only while it is still the
  committed flow and a flight, and a stand whose route another flow has
  replaced ends at its next think. `unarmed_leave` ends the stand when it
  starts the flight.
- P3: `choke_off` now also resets the held count, so each new stand gets its
  full wait.
- Second re-review (head ab2e4706): a failed corridor replan discarded the
  route token and left the old committed flight in place. The walk now drops
  the route on a failed replan when it is the stand's (the old route, or the
  flow that attempt committed before its step failed), and leaves another
  flight alone (`choke_failed_route`, unit-tested).
- Unit test on the route decision (`choke_route_live`). The stand has still
  never fired in a real game: no smoke run triggers it, and constructed
  starts with white and green worm masses (several seeds and classes) gave
  the unarmed flight or no stand. Smoke references unchanged by this fix.

### For the owner

- Rule 4 on a monster that never moves (`RF_NEVER_MOVE`) leaves the level
  for a thing that cannot follow. Exclude them, or keep "period"?
- Rule 4 is broad (every early monster over the hunt's danger bar). It needs
  a zoo comparison before any claim (RULES 14, 20).
- The Necromancer 1595974567 replay diverged early and proves nothing.
