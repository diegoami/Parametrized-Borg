## 2026-11-29: Arrival unload: the planner's disposals first, then the cheapest copies (#1473)

A CL13 Mage on Track P `f5db1d16` dropped 8 Word of Recall and 5 Cure
Critical Wounds on arriving in town, then sold spare books, a staff and a
potion (14.2 lb) and bought 8 Recall back. Evidence: borg-cemetery
`incidents/2026-11-29-mage-town-recall-churn` (trace and messages at
`a9e592bc`); analysis on
[#1473](https://github.com/diegoami/borg-reborn-rs/issues/1473#issuecomment-7249133908).

## Found

- The arrival unload (`unload_arrival_kit`) and the planner keep separate
  lists of what can go. The unload's list (`surplus_drop`) has harmful items,
  spare gear and supply surplus. Spare books, unknown items and devices are
  the planner's, and the planner ran only after the unload had finished.
- `surplus_drop` ranked supply copies by their fractional surplus over a
  fixed target, never by value: Recall (8 over `town_recall_reserve` 2) went
  first, while the purchase side values Recall on a curve
  (`town_recall_curve_scale_percent` 400) and bought it back.
- At `town_shop_overloaded` 2 the departure lighter swap
  (`borg_town_live.rs`, the LEAVE branch) is unreachable; the only lighter
  swap was proposed after every surplus copy had gone.
- On arrival the planner's first action is often an urgent purchase (a torch
  when the pack is under the burden limit but short of the departure room),
  so its first action alone does not show its disposals.

## Done

- `town_arrival_planned_disposals` (0 default, ships 1): before any supply
  drop the unload carries out the planner's first pack disposal (sale, drop
  or Home deposit), from the new `borg_town_shadow::live_disposal`, which
  takes `first_executable_action` with no urgent purchases from the same
  solve. While encumbered it tries `borg_town_loadout::propose` before a
  protected copy goes (`lighter_kit`).
- `junk_drop_by_value` (0 default, ships 1): `surplus_drop` takes the copy
  with the lowest `Model::removal_loss` per pound, protected copies
  (`Model::protected_supply`: Recall, Cure Critical Wounds, teleport and
  level escapes) last and only while encumbered. Also the slowed dungeon drop
  at `town_shop_overloaded` 2.
- `live_plan`'s post-processing of an action (copies, sale quote) became the
  closure `finish`, shared by the chosen action and the disposal.
- Test-only frontend hook `BORGH_TEST_STORE_WITHOUT=TVAL:SVAL`
  (`main-borgh.c`, test-junk-consumables builds) takes a kind out of every
  shop at the start.
- Tests: native `engine/tests/test_town_arrival_unload.py` (fixture
  `arrival-supply-surplus.build`, listed in `.github/scripts/test-engine.sh`):
  the old order reproduces the drop and rebuy; shipped, the planner's sale
  comes before any supply drop and no Recall or Cure Critical Wounds is
  dropped; encumbered (STR 5), the first drops are Phase Door or Cure Light
  Wounds; Cure Critical Wounds out of stock is still kept; no safe fit
  (STR 3) still departs without dropping Recall. Unit tests
  `removal_loss_and_protected_supplies`,
  `cheaper_copy_is_least_loss_per_pound_and_protected_last`.
- `docs/CALIBRATION.md`: new section, rows, and 11 citations moved by the
  inserted lines (`scripts/check-param-citations.py --fix`).

## Not checked

- The effect on play: no zoo comparison (RULES 14). Both switches at 0 keep
  #1256's order for one.
- The original Mage: no pre-arrival save exists, so the fix was exercised on
  the constructed Warrior fixture, not on the recorded character.

## For the owner

- Protected copies are never dropped only to make the departure room
  (`town_departure_free_weight`); they go only while the pack is encumbered.
  A Borg can therefore leave with less than the room when only Recall or
  Cure Critical Wounds is left to shed.
- In the fixture the planner itself sells 3 of 9 Cure Critical Wounds on
  arrival (6 kept, above `town_staple_ccw` 4 and the DL10 gate's 3). That is
  the planner's valuation, #1433's subject, not this change's.
- The Mage's planner sold an unidentified potion that was Constitution
  (+1 CON, 8,000 gold). Selling unknown potions to learn them is existing
  policy; no issue filed.

## Review of #1476 (Codex, `37508eee`)

- P1, the CCW depth floor: `surplus_drop` keeps the `ccw_gate_floor` copies
  whatever the prepared row does; `protected_supply` knows CCW by its kind.
  Native case: DL10 trip (`borg_town_target_depth` 10), CCW out of stock,
  STR 3, 4 CLW, 4 CSW and 6 Phase Door: 3 CCW leave, no shortage note.
- P2, the departure weight: `departure_trim` at the planner's LEAVE (mode 2)
  drops supply surplus by value, then deposits protected surplus at the Home
  (`protected_deposit`), a quiver trim and the lighter loadout first;
  `shopping_weight_capacity` is 0 while it runs, so nothing is bought back.
  The arrival also prefers an enchanted quiver trim to a protected copy.
- Found while fixing P2: the planner itself sold 6 of 9 CCW after the torch
  purchases (`You had N` under `birth_no_selling` names the copies sold,
  `store.c:store_sell`). With the switches on the live planner no longer
  sells or drops a protected copy (`protects_trip_supplies`), and the arrival
  pre-pass never takes one.
- P3, the visit: the test ends a visit at the first think below the town
  (`trace-core.jsonl` depth) and uses seed 105, where no town monster cuts
  the first visit (seed 101 fled from a leper); it checks the departure note's
  room, and the Recall and CCW carried, sold or dropped.
- Batching: `Model::removable_copies` lets the chosen stack go in one command,
  as many copies as its targets allow and the weight needs.
- The no-safe-fit case (STR 3) now drops Recall to the reserve (2) and CCW,
  last and while encumbered, since the planner no longer sheds CCW for it.
  The test checks they come after every other kind.

For the owner: the live planner (mode 2, switches on) can no longer sell or
drop Recall, CCW or a teleport escape at all; only the value rule and the
Home deposit move them.

## Re-review of #1476 (Codex, `3b0fed2e`)

- P1, a refused Home deposit: `protected_deposit` skips a stack the Home
  refused this visit (`sale_rejected` at the Home, recorded by
  `settle_sale`), one the native store would not take (`store_accepts_quantity`)
  or the Home budget's `deposit_fits` rejects, tries the next eligible stack,
  and otherwise lets the Borg leave; the quantity is the most copies the Home
  takes. The arrival pre-pass keeps a refused sale or deposit of the planner
  too (`disposal_refused`). Native case with the reviewer's setup (no staff,
  `town_home_reserve` 0, `town_store_keep_min` 99,
  `BORG_TEST_DROP_STORE_COMMAND=7`): 2 refusals, then the Borg leaves with no
  CCW lost (before: 565 retries and no departure).
- P2, the departure swap's acquisition: `preparing_loadout` counts a
  departure trim in progress, so a swap it starts is `loadout_pending` and
  `shopping_weight_capacity` gives it its temporary room. Unit test
  `a_departure_trim_prepares_the_loadout_for_its_visit_only`. Not covered
  natively: the departure swap runs only while still encumbered after the
  purchases with a protected copy next, after the arrival has already tried
  its lighter loadout on every slot it could, which no fixture here reaches.
- `inven_object` is called only for pack slots in the new refusal checks
  (the supply scan includes the quiver).

## Second re-review of #1476 (Codex, `a2c5f8bd`)

- P1, the regular shopping planner retried a refused Home deposit (560 CCW
  deposits, no departure, unmodified STR 5 kit with
  `BORG_TEST_DROP_STORE_COMMAND=7`): the refusal filter ran only on the arrival
  pre-pass's copy (`shedding`). It now edits the shared dispositions
  (`chosen_from`) that every live selector reads, with the switches on. Native
  case `test_the_shopping_planner_does_not_retry_a_refused_home_deposit`: 4
  refusals, then the Borg leaves (76 of 150 free) with all 9 CCW and 10 Recall.
- The departure swap is still exercised only by its unit test (as above).
