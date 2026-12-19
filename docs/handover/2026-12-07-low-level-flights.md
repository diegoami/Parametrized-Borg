# 2026-12-07: low-level flights and stair scum (small kobold, up staircase first, down anchor)

Owner request after the deaths on main `76da49c5` in borg-zoo#1010 (T1 run
47803109295: Gnome Ranger 1517990203, Elf Rogue 842608791).

**What was found.** Both Borgs fled a small kobold on DL1 at CL3, 25/25 HP.
`small kobold | 5-8` (C's list) made the level scary; `choose_stairs` sets
`stair_more` for any fleeing or scary Borg and the stair-taking step presses
`>` on a down staircase underfoot, so each took a down staircase that lay under
or beside the first steps of the flight to the up staircase (screens in the
published viewer, "The small kobold: Ranger and Rogue fled down a staircase").
On DL2 the Borg climbed back ("Needing to get back on correct depth"), arrived
on a down staircase with no up staircase known, and #1711's no-up clause
stranded it: no leash, C's exploration. Both died on a later DL1 level, far
from the arrival. Their stair scum had ended earlier at the 24 HP cutoff (25
and 26 max HP) although `stair_scum_max_level` 4 would have kept it.

**What was done** (owner's words, 2026-12-07):
- `scary_monsters.txt`: `small kobold | 2-4`. Ranger and Rogue are scared to
  level 3, so these two characters (CL3 then) would still flee: the setting
  alone does not change their case. The "tough class" check of the C-list
  test skips the small kobold.
- `stair_scum_max_hp` 1000 (compiled and shipped, per-class Druid value
  gone) and `stair_scum_max_level` 4 with a Warrior class value 3: stair scum
  for every class until level 5, a Warrior until level 4.
- `caution_flee_up_first` (compiled and shipped 1): the #557 hold
  (`rising_holds_flee_descent`, same exceptions) applies in any flight or with
  a scary monster in view, at any stage, while a free up staircase is known,
  not lost (`up_lost`, needs `explore_stair_exit_stranded` on) and the descent
  is not forced: the up staircase has priority; unreachable = give up.
- `explore_stranded_down_anchor` (compiled and shipped 1): a known down
  staircase anchors #1711's no-up clause, so a level reached going up keeps
  the mixed exploration and the leashes.
- docs/CALIBRATION.md has the sections; `harness/reference/smoke-borg-rs` is
  re-recorded in its own commit (the shipped stair-scum and scary-list values
  change how the default core plays).

**What was not done.** No zoo measurement: both flags ship at 1 on the
owner's word ("they would have made it to the up stairs as well") and are
hypotheses; a pilot with the four changes as arms (and the old values as the
control) is the next step. The down anchor matters most for stair scum: a
Borg stranded on arrival had no safe area (`Map::of` is off while stranded),
so the bounce also ended the mode. #1711's rule stays on at its shipped value
for a Borg that knows no staircase at all.

**For the owner to decide.** Whether to
raise the small kobold's range so that CL3 characters stop fleeing it (it is
`2-4`, per the owner's number); whether worm masses' `15-18` (breeders only,
at least as many known breeders as the character's level) is too high.

**Also in this change (owner, 2026-12-07: "reduce that too").** The breeder
trail ships smaller: `caution_breeder_trail_turns` 20, `_radius` 4, `_steps`
15 (were 60, 8, 40), the middle of the two settings of the trail-size pilot
(borg-zoo#1010, run 47895478632). No measured difference at 18 starts; the
choice of 20/4/15 over 8/3/6 is the session's, to be confirmed.

**Review of #1781 (Codex, GPT-6; two P2).** (1) `flee_up_first` took "free"
from `nearest_free_stair` and "reachable" from `up_lost`, so an occupied
connected staircase plus an empty cut-off one blocked a usable descent; now one
step map from the free up staircases (`borg_leash::reaches_any`), independent of
`explore_stair_exit_stranded`. (2) Carry 0151's guard (no long Recall rest
while poisoned or cut) now also covers the light-emergency wait and the late
dungeon wait: one turn (`,`) at a time, so the Borg reassesses
(`recall_wait_afflicted`). Not parameters, as the carry's guard.

**Re-reviews of #1781 (Codex, GPT-6).** At `c36769c7e`: the reachability
finding is closed; the Recall-wait finding was partly fixed, and
`caution_recall_wait_no_explore` (off by default) still queued its rest while
afflicted (now `recall_wait_rests`: one turn instead). At `0dffb17f0` (#1783):
returning false from the light-emergency wait was worse than the old wait,
because `borg_lightless` navigates (climbs, moves, opens a door) on a false
return and the thinker can continue to other flows before the late wait. So
while poisoned or cut the light wait and the late wait now make one
survival-only decision with no ordinary movement or stair navigation
(`recall_wait_afflicted`: a carried poison cure, a heal, #567's hold, else
one turn `,`). The one movement it may make is `borg_heal`'s blind emergency
teleport (`blind_heal_rounds`, a Staff of Teleportation or an activation), kept
as a survival action. The #567 watch is refreshed before the cure, so a monster
seen on a cure turn is recorded (re-review at `5acf1f2b5`). No caller-level
engine regression exists for the lightless or ordinary modes (no scenario with
a poisoned Borg, no light and Recall pending); the decision itself cannot be a unit test (it reads the engine's grids
through `borg_danger`, which the unit-test build does not link), and the smoke
suites do not reach it. The reachability
test's limit (explicit source lists, not the occupancy filter) stands.

**Decision: stair scum stays (owner, 2026-12-10).** The stair scum to level 5
for every class (Warrior 4; `stair_scum_max_hp` 1000, the Druid's override
removed) stays as shipped on `main` `edf654a36`; no cap is restored. The
zoo pilots had shown the cost: CL5 by 100,000 turns on 15 of 18 starts on `main`
00962922 against 17 of 18 on 76da49c5 (run 48245843352; the Ranger
`226104090` and the Mage `801785300` stayed at CL4 on DL1), and 36 of 45 against
41 of 45 in the autopilot pilot. Descriptive counts of small samples (RULES 14),
not a claim of harm. The question is closed for this work; reopen it only on a
new owner request.
