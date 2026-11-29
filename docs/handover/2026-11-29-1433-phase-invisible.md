## 2026-11-29: a little less Phase Door and Detect Invisible (#1433)

The owner, watching the Borg's purchases: "we still seem to have too many phase
doors and detect invisible compared to other objects, can we calibrate it a
little". Asked how, the owner chose: Phase Door, both knobs half as much each;
Detect Invisible, keep its four copies and drop its tail.

**Done.** In `harness/pborg.yaml`:
- Phase Door's staple knee (the copies before a spare loses 80 percent of its
  value) 12 to 10 and the curve scale 175 to 155, and each class's by the same
  ratio: knee Warrior 16 to 13, Paladin 14 to 12, Rogue 16 to 13, Ranger 20 to
  17, Blackguard 16 to 13; scale Warrior 75 to 66, Priest 125 to 111, Paladin 100
  to 89, Rogue 125 to 111, Ranger 150 to 133, Blackguard 50 to 44. The reserve of
  6 (value 150 percent), and its per-class values, are unchanged: the cut is on
  the spares.
- Detect Invisible: the prepared row stays at four copies and no longer takes the
  shared tail of #1474 (`prepared_tail_percent` and `tools/shopping-audit.py`
  both leave it out). The second source, the invisible-detection curve
  (`town_invisible_count` 2, `town_invisible_percent` 20), is unchanged.
- The stair-handoff fixtures pin the old Phase Door values for the Warrior and
  the global ones; `params.rs`'s table of the nine classes' shipped values has the
  new numbers.

**Not changed.** Plans recorded since #1474 scored a Detect Invisible spare with
the shared tail, and replay it without; nobody has recorded a game that bought
one for that reason (it shipped the same day).

**Checked.** See the PR. No game measured the cut: the smoke games are
identical to the reference and never get deep enough. A hypothesis until borg-zoo
measures it (#839 does not yet have arms for these two).

**Left.** The larger question, the value of objects overall, is #810 (see
`2026-11-29-810-value-of-objects.md` for the briefing). Add `town_staple_phase`
and `town_prepared_invisible` arms to the zoo request if the first run shows
Phase Door or Detect Invisible still over-bought.

### Later the same day: cut both further, and keep them there

The owner: "make phase door and detect invisible worth less overall, cut both a
little more aggressively, but it must be there" (and "drop its tail is always
BS": the tail wording confused; what it did is above). Done in the same PR:
- Phase Door: the knee 10 to 8 and the scale 155 to 125 (so 12 to 8 and 175 to
  125 in all), by class: knee Warrior 10, Paladin 10, Rogue 10, Ranger 14,
  Blackguard 10; scale Warrior 53, Priest 89, Paladin 71, Rogue 89, Ranger 106,
  Blackguard 35. The reserve of 6, at 150 percent, is unchanged: that is what
  keeps it there.
- Detect Invisible: the prepared copies 4 to 3 (its minimum, still a
  requirement), and its read curve 20/10/3 to 15/8/2 percent
  (`town_invisible_percent`, `_evil_percent`, `_spell_percent`).
The first paragraph's Detect Invisible figures (four copies, 20 percent) are
the values before this cut. A hypothesis until borg-zoo measures it.

### Review of #1485 (two findings, both real)

- **P2, an older plan's Detect Invisible values changed on replay.** The tail
  exclusion was in the code, so a plan recorded after #1474 and before this PR
  (which scored the fifth scroll with the shared tail) replayed with none. The
  policy row now carries the choice: a plan scored from now on adds
  `INVISIBLE_UNTAILED` (1 << 40) to the row's demand, and a row without it
  (every older record) gives Detect Invisible the shared tail, as then.
  `Model::tails()` returns a fourth percent for it, the audit tool decodes the
  same flag (`tails_of`), and `ccw_hard_cap` reads the demand modulo the flag.
  Test: `an_older_plan_keeps_its_detect_invisible_tail`.
- **P3, the audit valued a spare Phase Door without the staple knee.** The live
  planner (`Model::value`) sees Phase Door, oil, food and light through their
  knee rows; `tools/shopping-audit.py` used the plain curve. It now applies the
  same `decayed` (`value`, `STAPLES`). Test: `StapleKneeTest`.
