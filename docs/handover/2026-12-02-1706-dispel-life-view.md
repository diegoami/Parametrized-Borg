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

- `dispel_life_reaches` (borg_fight_attack.rs) counts a living monster in
  either of two cases:
  - **Seen now:** it was observed this think on a grid the current map scan
    sees (`map_info.in_view`, `square_isseen`, src/cave-map.c:118-139). The
    engine's view holds such a grid, however much floor between is unmapped.
  - **Otherwise** (detected, remembered): it needs `BORG_VIEW` and a line on
    observed terrain (`borg_los_observed`, borg_projection.rs). Unknown grids
    block that line, and so does floor inferred under a monster.
- New grid marks in borg_update.rs:
  - `BORG_SEEN_NOW`: set by the map scan, cleared on every grid before each
    scan, because the scan covers only the panel.
  - `BORG_FLOOR_INFERRED`: set when `mark_monster_terrain` turns a non-floor
    grid into floor under a monster. Cleared when the screen gives the grid's
    feature again. Such floor may be passable rubble, which holds a monster and
    blocks `los()` (lib/gamedata/terrain.txt:346-354).
- Only Dispel Life's `attack_necromancer_spell_scoring` = 1 path reads them.
  The parameter citations moved with the files
  (`check-param-citations.py --fix`), and the declared-file notes in
  `scripts/borg-core-vendor.py` say #1706.
- The `necromancer-attacks` engine test, on a constructed map:
  - **Unknown grid between:** a living monster in `BORG_VIEW` behind an
    unknown grid adds no damage (135 stays). On its own, the cast scores no
    more than 0.
  - **Seen now:** the same monster seen now counts across the unknown grid
    (180). A stale record on a seen grid does not.
  - **Inferred floor:** floor inferred from occupancy blocks (135). Observed
    floor does not (180).
  - **Each assertion bites:** each fails when its part of the fix is removed.
  - **#1515 checks:** still hold. Three living targets in view take damage
    from one unaimed cast, with only three queued keys.
- Review of PR #1707 at `14ccdcd` (two P2 findings) is fixed here. The
  reviewer also wrote a fix in their local checkout. The owner chose this
  session's implementation; that copy is not used.

## Left, and for the owner

- Still conservative for monsters not seen now. A detected monster across
  unmapped floor is not credited, though the engine may hit it. Not
  measured (RULES 14).
- The broader question remains: `BORG_VIEW` itself reaches past unmapped
  walls for any class in the dark, and more often for an unlit Necromancer.
  Other users of `BORG_VIEW` (danger, flow, the old `borg_launch_bolt`
  path) are not changed here. That needs its own issue and measurement before
  the shared view changes.
- No reload or replay of the incident save was run. The save restores engine
  state only, and the Borg would start with a fresh memory.
