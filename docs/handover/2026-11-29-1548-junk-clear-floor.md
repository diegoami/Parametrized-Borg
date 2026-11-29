## 2026-11-29: The dungeon junk drop steps to clear floor first (#1548)

Review of #1542 (P2): replaying the Necromancer save on `track-p` at 62f6f36,
the first dungeon drop of the Lantern of Brightness scattered it onto an
adjacent square, `pickup_always` took it back on the next move and the Borg
dropped it again. The town drop unloaded it on the first try.

### What was done

`borg_drop_junk` (the dungeon junk routine) now calls `step_to_drop_floor`
before its note and keys, as `drop_surplus` does (#1397). Off plain floor (a
staircase, a trap, a glyph, a pile) the engine scatters a drop
(obj-pile.c:drop_find_grid), so it is never under the Borg and `borg_destroy_floor`
cannot ignore it. The routine steps to an adjacent clear grid and plans the
drop again from there; with none it does not drop now. The what-if scan left
the pack's traits without the item, so the inventory is examined again before
the early return.

### What was found

#1542 gave a Necromancer's light-only lantern the value 0, so it reaches this
routine at any depth. The routine itself dropped with no floor check since
the port, for every class and item. Two other ported routines have the same
shape, `borg_drop_hole` and `borg_drop_slow`; they are not part of the
finding and are unchanged: #1549.

### How it was checked

CI's `cargo` commands and `check-param-citations.py --fix`; the engine fixture
modules CI runs (`test-engine.sh --fixtures`) on a local test build.

Not checked: an engine fixture for the dungeon path. The start-build format
cannot make an ego item, a character below level 10 keeps valued items from
this routine (`BI_MAXCLEVEL < 10`), and a level-12 start fails the build's
hit-point check, so no fixture starts a Necromancer on stairs with a junk
lantern. Nor was the Cemetery save replayed here: the reproduction is the
owner's, and the owner's replay of this fix is the check.

### What is left

#1549: the same check in `borg_drop_hole` and `borg_drop_slow`, and whether
`do_crush_junk` should clear when no clear grid exists (the scan repeats each
think meanwhile).
