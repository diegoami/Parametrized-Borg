## 2026-11-28: The Home gate reserve (#1417)

Stacked on #1435 (the supply group's 8 slots) and #1416 (the weapon cap that
frees slots), in that order, as the owner asked.

### What was done

`town_home_gate_reserve` (compiled default 0, shipped 0: it fixes no observed
defect, so the owner decides when it is on, RULES 28, PLAN P9),
`town_home_gate_min_depth` 5 (owner: hoarding starts at max depth 5) and
`town_home_gate_lookahead` 1. The routine is in the new
`borg_town_gate_reserve.rs`; the reading is in `docs/CALIBRATION.md` ("The
Home gate reserve").

- **Kinds**: the owner's list, as the supply capabilities of #1435 without
  the spare book: Teleportation (Staff of Teleportation charges counted),
  Teleport Level, Mass Banishment, Rune of Protection; Healing, *Healing*,
  Life, Speed, Restore Life Levels, Restore Mana (casters), Resist Poison; the
  stat-restoring mushrooms and potions; the six device kinds, one Home stack
  each. Not Clear Mind/Emergency/Terror, not CCW/CSW (#1433).
- **Targets** come from the gate parameters: `reserve_target_at` takes the count
  of the `town_home_gate_lookahead`-th gate past max depth (the deepest
  gate's when fewer lie ahead), at least the gate passed; a kind no gate
  names uses `town_home_reserve_target`.
- **Deposit.** `KitItem::gate_reserve` (new; `Some(keep)` on a carried
  reserve stack, bits 16-23 of the record's kit flags, so no schema change)
  is the copies the pack keeps: what the coming gate asks (descent target =
  max depth + 1) and every copy Home does not still want. The planner takes it
  as one more floor, lifts the one-Home-stack-per-kind rule (`spare_is_unique`)
  and the overweight-only/`loss <= cost` conditions for the copies past it,
  and stores them into the stack Home holds without a free slot.
- **Buy.** `home_value` offers a Home purchase of a kind below its target
  although the kit holds the kind (the old rule returned 0 once the kit had
  it). It takes the existing reserve purchase path: after the trip kit, within
  the gold reserve and `borg_black_market_max_percentage`, one copy a visit
  (`reserve_bought`).
- **Withdraw.** `withdraw` (called from `choose_plan` after the ranked gear
  step, outside urgent shopping) takes from Home what the pack lacks for the
  gate the descent target reaches, one copy a step, before Recall. The gates
  keep counting the pack only (owner). Loop guards: the reverse of a confirmed
  move is barred for the visit (`home_moves`), and a stack taken out is kept
  carried (`keep` returns the whole stack).
- Tests: `the_target_follows_the_next_gate`, `what_the_gates_ask_at_a_depth`,
  `the_pack_keeps_the_need_and_the_copies_home_no_longer_wants` and
  `the_withdrawal_brings_the_pack_up_to_the_gate` (the issue's case: Home 5,
  pack 3, the gate asks 8, the pack leaves with 8) in `borg_town_gate_reserve`;
  `a_reserve_kind_below_its_target_is_stored_into_the_stack_home_holds` in
  `borg_town_utility`: a full Home holding the kind takes two of three carried
  copies, none at the pack's keep or without the reserve.

### What was found

- `home_value` and `spare_is_unique` were the two places that kept a Home
  reserve at one stack per kind, as the issue said; the planner's floors
  (`reserve_keep`) do not know the gates, hence the per-stack `gate_reserve`
  keep rather than the model's.
- A reserve spread over several carried stacks of one capability (scrolls and
  a staff) is approximated: each stack keeps the capability's keep, a device
  is stored whole or not at all.

### How it was checked, and not

- `cargo fmt --check -p borg-reborn-rs`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test --release -p borg-core`,
  `cargo test --workspace --exclude borg-core`, `scripts/check-param-citations.py`,
  and the native `test_town_loadout` and `test_exploration_pack` on a
  `test-town-loadout` build.
- Off, the shipped value, the new code is read only through
  `town_home_gate_reserve` (`keep`, `wants_more` and `withdraw` return at
  once). Smoke at the shipped settings of all three tasks (#1416 on at 2,
  #1435 and this one off) equals `smoke-borg-rs`: 4/4 runs identical, at
  `af0c0162c29f`, so no re-record. Those games stay on DL1-2 and hold no
  spare weapons or Home stock, so this checks only that nothing else moved.
- Not checked: the issue's native town cases (a Home with 5 Teleportation and
  3 carried, the Recall depth at DL26's gate, the Borg leaving with 8; and a
  case where the gate is not reached and Home stock is untouched). The unit
  tests cover the arithmetic and the planner; the walk to the Home, the
  `TAKE_HOME` action in a shop and the Black Market top-up were not run in a
  game, and nothing is measured (RULES 14). The zoo request (alive at the cap
  and the first failed gate per trip, with the Home's gate stock from
  `BORG_TOWN_DUMP`) has not been made.

### What is left, and owner decisions

- One top-up copy a visit (the existing `reserve_bought` limit) fills the
  target slowly; a quantity for the purchase needs a change to the reserve
  purchase.
- `town_home_reserve_target` (5 copies) is a stand-in for "one stack" for
  the kinds no gate names (see #1435).
- Withdraw takes one copy per step and re-solves; a stack of eight is eight
  town steps.
- The Alchemist's Restore Life Levels top-up works through the same offer as
  every other ware, only if `restore_life_keep`'s model does not already cover
  it.
- The deposit leaves the Teleportation scrolls of a Borg below DL10 in the
  pack (the first gate asks nothing before DL10); say if the reserve should
  hold the DL10 count from DL5 (`town_home_gate_lookahead` 1 already sets the
  target to 3, but the pack's keep is 0 until the descent reaches the gate).

### Review of the design (Codex, GPT-6, issue comment 7245378019)

Fixed:
- Withdrawal and deposit use the real departure: the Recall destination at
  `town_recall_prepared_depth_percent` as `leave_town` checks it, else max
  depth + 1 (`departure_depth`), and the deficit comes from the traits the gates
  read (`deficit`): teleports `BI_ATELEPORT + BI_AESCAPE` so a spell or any
  other escape counts; Healing `BI_AHEAL` unless enough *Healing*
  (`BI_AEZHEAL`) stands in; *Healing* only while the Healing count is short
  too. The DL100 stock rows are no longer gates (`requirement` leaves them
  out); they stay hoarding targets.
- A due withdrawal wins over banking the same kind (`keep` keeps the whole
  stack while a deficit stands).
- Devices move in whole items by the engine's split, `floor(charges x taken /
  items)` (`device_items_for`: three staves with five charges, a lack of 4
  takes all three); only reliable devices count and are taken; a withdrawal is
  limited to what Home can hand over (`carry_capacity`) and `buy_rejected`
  holds a refused request.
- The withdrawal quantity is the whole shortfall in one action, not one copy.

Not fixed: a native game of the DL26 departure with a shallower saved Recall
target; Rods (the split is by timeout); a test where a merged purchase is
followed by a partial deposit; an explicit Home target distinct from the
pack floor for kinds whose first gate is far (the target is the lookahead-th
gate's count, 5 for kinds no gate names).

### Rereview of ca413fb (Codex, GPT-6, issue comment 7246055946)

- P1, the floor: `gate_reserve` now sets a floor for every reserve stack, not
  only one qualifying for banking, and a stack at the floor is skipped by every
  disposition (`gate_floor`; the partial-drop check counts it). `keep` returns
  `None` when Home is at its target, so such a stack is ordinary.
- P1, what a withdrawal adds: a Potion of Life is skipped for the *Healing*
  gate (it adds `BI_ALIFE`, not `BI_AEZHEAL`), and a device pick is skipped
  when the engine's split hands over no charge after the capacity clamp.
- Not fixed (filed): the departure depth assumes Recall is available (the
  driver takes the stairs with fewer than three recalls, and restock
  predicates differ), and a top-up that merges into a pack stack misses the
  deposit.

### Follow-ups #1445, #1446 and #1448

- #1445: `departure_depth` is the Recall check depth `leave_town` uses
  (`borg_think_dungeon_util::recall_check_depth`: deep enough to Recall, three
  Recalls, a destination, the prepared-depth percent), else DL1, where the
  town stairs lead and no gate asks for anything. The teleport requirement adds
  `borg_restock`'s DL10 and DL20 escape rows, and the deficit its DL36 row
  (`BI_ATELEPORT + BI_ATELEPORTLVL`). Not shared: `borg_restock(100)`'s refusal
  of a DL100 Recall (it needs `&mut`; a crawl leaves Home stock withdrawn for
  nothing), and the DL10 aggregate that credits empty staves (#1438/#1440
  decide it). Unit test of the departure choice; no native departure to DL26.
- #1446: the follow-up stores the copies a Home purchase added, in whatever stack
  they merged into (`stash_qty`), not only a one-item stack, and a gate reserve
  may buy more than one top-up copy a visit (`home_buy_available`). No native
  case of a merge into a pack stack followed by a deposit.
- #1448: a Home spare leaves for a shop only if the shop has room
  (`StoreObject::store_accepts_quantity`, store_check_num); else it is dropped as
  before. This applies to every ranked Home release.

### Follow-up #1447 (second pass)

- A capability carried in several stacks (scrolls and a staff, two scroll stacks)
  shares one keep in slot order (`share_keep`); before, each stack kept the whole
  count.
- Still open: native cases (the DL26 departure with a saved shallower Recall
  target, the proportional device split in a game, a depleted device, a partial
  fit), rods (split by timeout), and an explicit Home stocking target apart from
  the pack floor.

### Review of PR #1459 (Codex, GPT-6, comment 7247060759)

- P2, readiness counts: the teleport deficit uses `teleport_uses`, the count the
  prepared gates read after #1440 (charged staves only, none under a teleport
  block); a Scroll of Teleport Level is a withdrawal candidate when the DL36 row is
  short (`LevelEscape`, `dl36_lacks`).
- P2, the purchase follow-up: it stores the purchased copies only above the
  per-stack floor `keep` and not after a withdrawal this visit, and not once the
  visit's Home budget is spent.

### Rereview of PR #1459 at e0f8549f (Codex, GPT-6, comment 7247761597)

- P2, DL36: the `Teleport` deficit is the aggregate readiness counts only; the DL36
  row is the `LevelEscape` deficit, and its candidates are Teleport Level scrolls and
  Scrolls of Teleportation, never a staff (the DL36 count excludes charges). A scroll
  of teleportation is kept carried while that row is short.
- P2, a purchase meeting the floor: `keep` returns the whole stack when the gate
  needs every copy (`need >= pack`), so the purchase follow-up stores none of it; a
  Home already at its target still returns `None` (an ordinary stack).

### Rereview of PR #1459 at 3813b83a (Codex, GPT-6, comment 7247912172)

- P2, the DL36 floor: `LevelEscape` has the DL36 band (`requirement`), and a Scroll of
  Teleportation keeps the larger of its own floor and the DL36 count, so a deposit
  cannot break the DL36 row once it is met. The floor is the whole DL36 count, not net
  of the other provider (it over-keeps).

### Shipped on (owner, 2026-11-29)

`town_home_slot_groups` and `town_home_gate_reserve` are 1 in `harness/pborg.yaml`
at the owner's word ("we ship with settings on, after review"), after the Codex
rereview of #1459 at `d989b748` found no blocker for the shipped settings. Not
measured (RULES 14); 0 restores the earlier play for a zoo comparison (RULES 20).
The two last findings of that rereview are fixed in the same PR: no staged loadout
starts once the visit's Home budget is spent, and a device leaves only if the pack
still meets the need without it. Checks with the settings on: the native town and
exploration tests (they read the shipped file) and smoke, 4/4 identical to
`smoke-borg-rs`, so no re-record.
