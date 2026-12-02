## 2026-12-02: Dispel Life scores only monsters the engine can reach (#1706)

Track P bug fix. The incident packet is borg-cemetery PR #209.

## Found

- The CL30 Gnome Necromancer stood at (93,56) at the east end of a corridor.
  The detected small kobold at (74,55) was `visible: 1` in every frame.
  The native save gives the engine's cave and the player's known cave, decoded
  from the `dungeon` block (`wr_dungeon_aux`, src/save.c:775-850). In the
  engine's cave, the corridor ends in a closed door at (86,55) and a wall at
  (86,56). The engine's `SQUARE_VIEW` stops there. In the known cave both grids
  are `unknown grid`. Unlight maps terrain only within about 7 grids
  (src/cave-view.c:777-780), so the Necromancer never mapped them.
- `borg_update_view` treats unknown grids as see-through, as the C Borg does.
  Its `BORG_VIEW` therefore ran on to the kobold. `score_dispel_life` credited
  every living kill on a `BORG_VIEW` grid. Dispel Life's
  `PROJECT_LOS_AWARE` hits only `square_isview` grids
  (src/effect-handler-attack.c:1146-1149), so the kobold took no damage. The
  result was the cast/rest loop in the report: raw 12, mana 123 to 103, the
  kobold still at 8 HP.

## Done

- `dispel_life_reaches` (borg_fight_attack.rs) also requires an
  engine-style line on the known map (`borg_los_projectable`, which already
  serves the LOS light and arc footprints). Unknown grids block that line.
  Only the `attack_necromancer_spell_scoring` = 1 path changes. The parameter
  citations moved with the file (`check-param-citations.py --fix`).
- The `necromancer-attacks` engine test adds a living monster in
  `BORG_VIEW` behind an unknown grid. It adds no damage beside the three in
  view (135 stays), and on its own the cast scores no more than 0. This
  assertion fails on the old scorer. The #1515 check still holds: three
  living targets in view take damage from one unaimed cast, with only three
  queued keys.

## Left, and for the owner

- The fix is conservative. A living monster seen across a dark room the
  Necromancer has not mapped is no longer credited, though the engine would
  hit it. That costs some damage estimates; it does not cause a cast that
  does nothing. Not measured (RULES 14).
- The broader question remains: `BORG_VIEW` itself reaches past unmapped
  walls for any class in the dark, and more often for an unlit Necromancer.
  Other users of `BORG_VIEW` (danger, flow, the old `borg_launch_bolt`
  path) are not changed here. That needs its own issue and measurement before
  the shared view changes.
- No reload or replay of the incident save was run. The save restores engine
  state only, and the Borg would start with a fresh memory.
