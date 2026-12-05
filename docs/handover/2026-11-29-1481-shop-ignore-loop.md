## 2026-11-29: A harmful stack is ignored only where it leaves the pack (#1481)

A Human Priest (CL2, Track P `8fb22590`, borg-rs core) toggled Ignore on 5
Potions of Slowness 1,167 times at game turn 39,331 while it stood on the
Alchemy shop's entrance. Evidence: borg-cemetery
`incidents/2026-11-29-priest-shop-slowness-39331` (save, map, trace and
messages at `974a4f4d`).

## Found

- Replaying the save at `8fb22590` (`-keep-load-rng`) gives the case's own
  messages and RNG state byte for byte.
- The keys come from the arrival unload: gdb puts `drop_surplus` under
  `execute_outside` (`DROP_SURPLUS`), which `unload_arrival_kit` queued from
  `surplus_drop`, harmful stacks first. `execute_outside` returns without a
  trace label, so the trace says `unclassified`.
- `drop_surplus`'s harmful branch (#1256) sends the ignore menu's first entry
  (`retain_for_throwing`). It never looked at the square or at the stack's
  own ignore mark. On a shop square obj-ignore.c:ignore_drop keeps the
  ignored stack, and the menu's first entry is then "Unignore this item".
  `borg_discard_town_consumable` already refuses both cases; the unload did
  not go through it.
- The loop is not endless: from the save it ends after 1,349 thinks at the
  town visit's bounce limit (`antibounce_count > 1350`, `choose_plan`), and
  the Borg then drops the stack on the first floor grid. The original run was
  stopped by hand before that.

## Done

- `junk_harmful_ignore_off_shop` (compiled 0, ships 1, RULES 28):
  `harmful_ignore_blocked` in `borg_junk.rs`. On a shop square the Borg steps
  to clear floor first (`step_to_drop_floor`), or leaves the turn to other
  checks when no safe grid is next to it. A stack already marked ignored is
  only inscribed: the inscription sets `PN_IGNORE`, and Angband drops it.
- Test-only frontend hooks (`main-borgh.c`, test-junk-consumables builds):
  `BORGH_TEST_SHOP_ENTRANCE=N` starts the town fixture on store N's
  entrance; `BORGH_TEST_MARK_IGNORED=TVAL:SVAL` marks that kind's carried
  stacks ignored, as on the Cemetery save, and
  `BORGH_TEST_MARK_INSCRIPTION=TEXT` inscribes them.
- Native regression `test_harmful_stack_on_a_shop_entrance_is_dropped_off_it`
  in `engine/tests/test_junk_consumables.py`: from the Alchemist's entrance
  the shipped settings step off and drop the stack, and later game turns
  follow; at 0 the game turn never moves and Ignore toggles every think.
  `test_a_stack_marked_on_a_shop_entrance_goes_alone`: a marked stack
  followed by Cure Light Wounds and Phase Door; only the marked stack leaves
  the pack. It fails on `a7036811` (8 Phase Door dropped).
  `test_a_marked_stack_inscribed_no_drop_stays`: the marked stack inscribed
  with 60 letters, then `!d` or `!*`, is neither re-inscribed nor dropped;
  it fails with `d0b925fe`'s guard.
- The Cemetery save with the switch on steps off, drops only the marked
  stack, keeps its 8 Phase Door, shops, and goes down (CL3 on DL1 at turn
  46,303 after 3,000 keys). With the switch at 0 it still loops.
- Smoke (`BORG_CORE` default, borg-rs): 4/4 identical to `smoke-borg-rs`, no
  re-record.

## Review of #1482 (Codex, `a7036811`)

- P1: the already-ignored branch inscribed the stack and queued `d` with its
  letter. The inscription had already made Angband drop the stack, so the
  `d` dropped the next one (8 Phase Door on the Cemetery save). Fixed: the
  inscription alone, and the regression above.

## Re-review of #1482 (Codex, `d0b925fe`)

- P1 verified fixed on the Cemetery save.
- P2: the `!d`/`!*` guard read `item_note`, cut to the 80-byte description,
  so a long inscription hid the marker and the Borg overwrote it and dropped
  the stack. Fixed: `CarriedObject::note` (`engine.rs`) returns the whole
  native inscription, which the guard searches as
  obj-util.c:check_for_inscrip does.
- Not changed: `borg_discard_town_consumable` (#1253) reads `item_note` the
  same way before its `k a`. There a hidden `!d` only marks the stack (no
  drop, no loss), and the next think skips the marked stack.

## Not checked

- The effect on play: no zoo comparison (RULES 14).
- The no-safe-grid case (`Some(false)`: monsters or danger on every grid next
  to the entrance) has no test. The planner then picks the same drop each
  think and gets `false`, and the other checks act.

## For the owner

- Nothing to decide. The town planner's `execute_outside` path still returns
  `true` without a trace label (`unclassified`); naming it would make the
  next such trace easier to read. No issue filed.
