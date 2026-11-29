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
