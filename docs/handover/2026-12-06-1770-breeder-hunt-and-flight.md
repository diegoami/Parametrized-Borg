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
   with no ranged attack that can hit it (`focused_ranged_attack`) sets
   `goal.leaving` and `goal.fleeing`, latched for the level
   (`borg.unarmed_fled`), and no object is taken or scummed for
   (`borg_think_dungeon`, `borg_think_dungeon_util`).

A fifth change, reading breeder danger by hit points only in the flow, was
tried and rolled back at the owner's word (too dangerous).

### Replays (single starts, not comparisons)

Elf Priest 161940965, 100,000 turns, build with all four on: alive at the
end (CL5, 40 HP), `max_depth` 2 (first at turn 84,017). Switches off
reproduces the zoo death (key-identical, dead at 53,270). The rule 4 fired on
28 levels, on 15 kinds of monster, many of them **stationary** (floating eye
5, grey mold, white jelly, grey mushroom patch) and on ordinary early
monsters (wild dog, centipedes, ants, mice). The Priest was alive, but also
slow to descend; nothing here says which is the rule's doing.

### For the owner

- Rule 4 on a monster that never moves (`RF_NEVER_MOVE`) leaves the level
  for a thing that cannot follow. Exclude them, or keep "period"?
- Rule 4 is broad (every early monster over the hunt's danger bar). It needs
  a zoo comparison before any claim (RULES 14, 20).
- The Necromancer 1595974567 replay diverged early and proves nothing.
