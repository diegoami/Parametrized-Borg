## 2026-11-29: The last four ignore-and-drop sites step to clear floor (#1549)

#1562 gave `borg_drop_hole` and `borg_drop_slow` the clear-floor step and left
four more callers of `drop_ignored_pack_stack` unchanged, as the review did not
name them (its handover note says so, under *What is left*; this note replaces
that paragraph). The owner asked for them.

### What was done

The step (`step_to_drop_floor`, #1397) now comes before the note and the keys
of each:

- `borg_dispose_cursed_spare` (#1231): after the refuel attempt. Its caller
  (`borg_think_dungeon`) reads `Some(Drop)` as an action taken, so a queued step
  returns `Some(Drop)` and a deferred one (confused, no clear grid) returns
  `None`, and the think goes on to its other actions.
- `borg_drop_inferior_spare`: the empty lantern shell, the ranked spare
  (a partial stack goes through `drop_surplus`, which steps already) and the
  last inferior spare. A queued or deferred step returns the routine's bool
  (acted or not).

Each routine returns early off `FEAT_FLOOR` (`off_floor`), so stairs and shop
entrances never reached them; a trap, a glyph or a pile did, and scattered the
drop (obj-pile.c:drop_find_grid), which `pickup_always` then took back.

Review of #1570 (P3): the three `borg_drop_inferior_spare` drops require zero
danger where the Borg stands (`safe_to_drop`), but the step took the first
clear grid with danger up to `BI_CURHP / 20`; if that danger persisted the
routine declined the drop after a turn spent walking into it.
`step_to_drop_floor_within(st, max_danger)` takes the destination's limit
(`step_to_drop_floor` keeps `BI_CURHP / 20`); the inferior-spare calls pass 0,
so a positive-danger neighbour is skipped and the routine defers when none is
safe. The cursed spare keeps `BI_CURHP / 20`: its own gate is `BI_CURHP / 10`.
The partial-stack branch of the ranked spare goes through `drop_surplus`, whose
own step takes `BI_CURHP / 20`; the re-review of #1570 found it, so the routine
now makes its zero-danger step before it hands the drop to `drop_surplus` (on
clear floor `drop_surplus`'s step does nothing). `drop_surplus`'s other callers
(the town drops, `borg_think_store`) have no zero-danger gate of their own.
The other routines' gates are not stricter than the step's limit
(`borg_drop_slow` and the early `borg_drop_hole` drops use `BI_CURHP / 20`).

With these, every caller of `drop_ignored_pack_stack` and every ignore-and-drop
site in `borg_junk.rs` makes the check; `step_to_drop_floor` waits out
confusion (#1554).

### How it was checked

CI's `cargo` commands, `check-param-citations.py --fix` (two citations), and
the engine fixture modules CI runs on a local test build.

Not checked: no fixture was written, and none of the four routines was reached
on a trap, a glyph or a pile (the review suggested one for the danger limit: a
positive-danger neighbour skipped, a deferral when no safe one exists); no game
was replayed (as #1548, #1562).

### What is left

Nothing new.
