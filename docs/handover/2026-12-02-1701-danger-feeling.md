## 2026-12-02: Flee a level announced as dangerous (#1701)

P8, as a fix of the death D-0b646648 (owner, 2026-12-02; RULES 28).

## Done

- `borg_level_feeling` (new, ours): from the first think on a level whose
  danger feeling is 1 to `level_feeling_leave_max`, the Borg sets
  `goal.fleeing` (the core's own "next staircase, up or down"), with the note
  `# Fleeing (level feeling N: name)`. Not at or above
  `level_feeling_leave_max_clevel`, on DL100 or when ready for Morgoth.
- Hooks: `feeling_danger_time` in `ThinkDungeonState`, stamped where
  `borg_update` parses the feeling, so the feeling counts only on the level
  that announced it; the call in `borg_think_dungeon` after the boredom check,
  before the caution.
- Owner's values: `level_feeling_leave_max` 3 (Omens of death, murderous,
  terribly dangerous), `level_feeling_leave_max_clevel` 51 (always). Compiled
  and shipped at those values. The earlier play is
  `level_feeling_leave_max = 0` in `harness/pborg-legacy-defaults.yaml`.
- Details: docs/CALIBRATION.md, "Flee a level announced as dangerous".

## Found

- The C Borg and borg-rs parse the feeling and never read it
  (borg-update.c:1682).
- `feeling_danger` is never cleared on a new level (only `feeling_stuff` is),
  hence the time stamp.

## Left, and for the owner

- Not measured (RULES 14). The zoo should compare 0, 1, 2 and 3, and lower
  `level_feeling_leave_max_clevel` caps. Index 3 is the widest choice: deep
  levels announce "terribly dangerous" often, so the Borg may stair-scum and
  gain less there.
- The flight takes either staircase, so a fled level can lead one deeper.
  When no staircase is known, the flight's own rules may read Recall.
- One counterfactual rerun of the D-0b646648 game (`9f319641` plus this
  change, the dossier's settings, `rerun-death.py --any-build`). It plays the
  same until the Omens-of-death arrival at turn 426371, then goes back up the
  stairs on its first turn there. The game then lives to the 3,000,000-turn
  limit (CL28, max DL22) and flees 43 levels for their feeling. One game, not
  a measurement; the case evidence belongs in borg-cemetery.
