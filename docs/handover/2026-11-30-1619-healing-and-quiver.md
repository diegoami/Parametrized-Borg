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
- **#1620 (A1·4, A1·5, A4·3).** The healing refill (`purchase_among`, the one
  entry point; the planner path and the shop-goal path of `borg_think_store`
  both call it) asks the planner first. It does nothing when the planner's own
  action already buys or withdraws a healing potion, and otherwise takes the
  cheapest offer among those the cure tier leaves
  (`borg_town_live::healing_tier_offers`: the planner's stock, the tier
  computed on it uncapped with the planner's weight policy, then the caps; a
  Home stack counts only while it is available: aware, not moved this visit,
  not refused, not retained gear, room). A Home potion is offered only when the ordinary Home move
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
  and `cargo test --release -p borg-core` (1275 tests, 5 new) pass.
- New unit tests: the tier's weight (a carried CLW goes for the CCW only where
  weight binds), two differently marked Home stacks taking a slot each, the
  quiver's slots by units (an ordinary and an enchanted arrow are one slot), a
  new ammunition kind inside a paid block, and the refill's choice among the
  tier's offers; the Home reserve's weight filter is asserted in the existing
  reserve test.
- Engine build and smoke on the shipped core: the four smoke runs are
  identical to `harness/reference/smoke-borg-rs` (no re-record needed).
- The native fixtures of CI's `engine` job on a test build
  (`test-engine.sh --fixtures`, including `HealingRestockTest`, which runs the
  refill through the native store with and without the planner) pass.

### Review of the PR (MCode, on #1642 at 15e715ae)

Fixed, after checking each against the code:

- Finding 1 (P2): `borg_think_store`'s shop goal called the refill with no tier;
  it now reads `healing_tier_offers` too.
- Finding 2 (P2): `borg_drop_slow` destroys one copy but asked the predicate
  about the whole stack (a #1593 line); it now asks about the one copy, and the
  predicate's doc comment says which scan removes what.
- Finding 3 (P2): `healing_tier_offers` takes the planner's weight policy
  (`shop_overloaded() || carry cost`, not `true`), computes the tier on the
  uncapped stock before the caps as the planner does, and counts a Home stack
  only while it is available (aware, not moved this visit, not refused, not
  retained gear, room).
- Re-review (P3, same commit's successor): the tier's weight policy is one
  named helper, `tier_weight_unlimited`, used by the planner and the refill;
  the summary above matches the tree.
- Finding 6 (P3), in part: a unit test of the refill's choice
  (`cheapest_offer`) and of the reserve weight filter (`reserve_too_heavy`).
  Still without a unit test: `BI_QUIVER_SLOTS = reserved(st)` and the tier's
  weight flag at `borg_town_shadow`, which need the engine; the native
  fixtures pass but do not reach them.

Not changed, with the reason:

- Finding 4 (P2), Home stacks that merge: two Home stacks of one kind and one
  note cannot both exist below the 40-unit stack limit (the store merges them),
  so a stack each is the pack's charge for full stacks too. A same-note pair
  appears only as two full stacks, which take two pack slots.
- Finding 5 (P3), `BUY_FOR_HOME`: a purchase for Home leaves the carried count
  unchanged, so it is no restock of the reserve; the refill may still replace
  it, now only with an offer the tier leaves. The Home purchase is deferred,
  not lost: the planner re-plans on the next turn, with the reserve met.
- Finding 7: the branch name is the one this session was given; the owner asked
  for one PR. The comparison the owner may want for #1620-#1622 is a build arm,
  not a `borg_param_*` arm: none of the three has a switch.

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
  (the live ware caps, the try-on slot costs, the unsuitable kinds).
- A3·11 does not model more than `quiver_size` entries (an eleventh stack goes
  to the pack); `Packing` has no field for the free entries, and adding one
  changes the recorded plan model.

### Left, and owner decisions

- Nothing new to file. Whether the `BI_QUIVER_SLOTS` meaning change wants a zoo
  run before P8's promotion is the owner's call.
