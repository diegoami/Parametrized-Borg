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

With these, every caller of `drop_ignored_pack_stack` and every ignore-and-drop
site in `borg_junk.rs` makes the check; `step_to_drop_floor` waits out
confusion (#1554).

### How it was checked

CI's `cargo` commands, `check-param-citations.py --fix` (two citations), and
the engine fixture modules CI runs on a local test build.

Not checked: no fixture was written, and none of the four routines was reached
on a trap, a glyph or a pile; no game was replayed (as #1548, #1562).

### What is left

Nothing new.
