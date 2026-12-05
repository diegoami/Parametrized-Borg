## 2026-11-30: The quiver dump and the make-way drop step to clear floor first (#1626)

Findings A1·6 and A1·7 of Astra's audit 1 (#1603). Related: #1571.

## Found

- `borg_dump_quiver` and the covered-stack drop of `borg_drop_hole` (#1556)
  queue an ignore-inscription and a drop on plain floor without
  `step_to_drop_floor`; a trap, glyph or pile underfoot scatters the stack
  (`obj-pile.c:drop_find_grid`), it is not ignored there, and `pickup_always`
  takes it back on the next crossing. Every other ignored drop already steps
  first (#1397, #1549, #1562).
- The recorded mage's dump landed (clear floor); the glyph variant is traced,
  not recorded.

## Done

- `junk_clear_floor_quiver_makeway` (shipped 1, RULES 28): both branches call
  `clear_floor_before_drop` (`step_to_drop_floor` when on). A queued step is an
  action; with no clear grid the drop waits.
- Native fixture `quiver-dump-floor` (clear floor, glyph with a clear grid,
  glyph with none, on and off) in `test_cursed_spares.py`.

## Left, and for the owner

- No native case for the make-way branch: it shares the helper, but its
  candidate needs a full pack, a Rod and a Staff of Curing and a missing
  fundamental. Worth a fixture if the owner wants A1·7 itself pinned.
