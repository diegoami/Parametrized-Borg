## 2026-11-30: The healing bottles, the cure tier and the quiver slots (#1619, #1620, #1621, #1622)

Four P8 bug issues from Astra's audits (triage ledger on #1609), done in one
PR into `track-p` at the owner's word. Each finding was a hypothesis from
reading; the fixes follow the issues' own fix directions.

### What was done

- **#1619 (A1·1, A1·3).** One predicate, `borg_junk::keeps_restock_copies`
  (the `junk_keep_restock_potions` switch and
  `borg_healing_restock::keeps_for_restock`), now guards every dungeon removal:
  the full-pack scan and the make-way candidates (as before), `borg_drop_slow`'s
  scan (as before), and two that had none: the surplus picker
  (`supply_surplus`, in the dungeon, with the quantity it proposes, one copy,
  before ranking, so the pick goes on to another stack) and the ordinary junk
  scan `borg_drop_junk` (one copy). No new setting: the guard is the one
  `junk_keep_restock_potions` already switches.
- **#1620 (A1·4, A1·5, A4·3).** The healing refill (`purchase`, now
  `purchase_among`) asks the planner first. It does nothing when the planner's
  own action already buys or withdraws a healing potion, and otherwise takes
  the cheapest offer among those the cure tier leaves
  (`borg_town_live::healing_tier_offers`: the planner's stock with the caps and
  the tier applied). A Home potion is offered only when the ordinary Home move
  checks allow it: not the stack this visit stored (`home_moved`), not one the
  Home budget put outside, and no withdrawal once the visit's moves are spent.
  The same filter applies to the offers `observe_town` records, so a stack
  stored this visit is no free supply for a later return.
- **#1621 (A4·1, A4·22, A4·23).** The tier is given the weight policy of the
  solve (`borg_town_shadow`: unlimited with overloaded shopping *or* the carry
  cost), so shipped mode 2 no longer sells a carried cure for the `carry / 2`
  allowance it removed. The Home reserve selector (`reserve_purchase`) drops its
  weight filter under the same carry policy. `acquirable` opens a slot once per
  stack class (`Candidate::class`), not once per kind: two Home stacks of one
  kind that do not stack (their notes differ) take two slots.
- **#1622 (A3·1, A3·11).** `BI_QUIVER_SLOTS` is the game's quiver charge,
  `ceil(units / quiver_slot_size)` (`borg_town_packing::reserved`, the
  function the town budget already used), set once after the quiver scan, not
  one per occupied entry. Every `pack_size - BI_QUIVER_SLOTS` reader (the
  inventory scan, loot flows, shop try-ons) follows. In the town packing model
  a new ammunition kind with no stack to join takes an empty quiver entry and
  costs a slot only where the aggregate units pass a block boundary
  (`Packing::slots`), not an ordinary slot of its own.
- `scripts/check-param-citations.py --fix` refreshed 14 rows (my edits moved
  lines in two files).

### How it was checked

- `cargo fmt --check -p borg-reborn-rs`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test --workspace --exclude borg-core`
  and `cargo test --release -p borg-core` (1274 tests, 4 new) pass.
- New unit tests: the tier's weight (a carried CLW goes for the CCW only where
  weight binds), two differently marked Home stacks taking a slot each, the
  quiver's slots by units (an ordinary and an enchanted arrow are one slot) and
  a new ammunition kind inside a paid block.
- Engine build and smoke on the shipped core: the four smoke runs are
  identical to `harness/reference/smoke-borg-rs` (no re-record needed).
- The native fixtures of CI's `engine` job on a test build
  (`test-engine.sh --fixtures`, including `HealingRestockTest`, which runs the
  refill through the native store with and without the planner) pass.

### What was not checked

- None of the four issues' traced states was reproduced natively (they remain
  hypotheses in the issues' own words): the smoke games never leave DL1, and
  the fixtures cover the refill's ordinary path. The `BI_QUIVER_SLOTS` change
  moves the quiver-slot terms of `borg_power` (a penalty per slot past a
  threshold) from entries to slots, so a Ranger with several ammunition kinds
  is penalized less; smoke has no such character. A zoo comparison would be
  needed to say what it does to play (RULES 14, 20).
- `healing_tier_offers` is the planner's stock rebuilt, not the planner's own
  (`LivePlan` does not expose its tier), so it can differ from it in details
  (the Black Market budget, the torch caps).
- A3·11 does not model more than `quiver_size` entries (an eleventh stack goes
  to the pack); `Packing` has no field for the free entries, and adding one
  changes the recorded plan model.

### Left, and owner decisions

- Nothing new to file. Whether the `BI_QUIVER_SLOTS` meaning change wants a zoo
  run before P8's promotion is the owner's call.
