## 2026-12-01: The arrival unload does not shed what the visit buys back (#1668)

Step 2b of the plan on #1663
([comment](https://github.com/diegoami/borg-reborn-rs/issues/1663#issuecomment-7295645575)).
After #1669 (#1664) and #1670 (#1663).

## Found

- The arrival unload (`unload_arrival_kit`, `town_shop_overloaded = 2`) sheds
  before the visit shops: first the planner's own first disposal
  (`planned_disposal`, the live solve's first sale, drop or Home deposit),
  then supply surplus (`borg_junk::surplus_drop`). Both price the load the
  Borg arrives with. The purchase solve after it prices the lighter pack. The
  speed cost is a step per band, and gold is worth nothing to the planner
  (`borg_town_w_gold` 0), so a copy shed to regain a point can come straight
  back at no cost. That is the Priest's handbook (borg-cemetery#196), from
  reading the code: no save from before turn 180,287 exists, so the exact
  state was not replayed, and whether the sale was `planned_disposal` or
  `home_followup` stays open, as the issue says.
- The saved departure price (#1664) is not the right price here: in town the
  arrival and the purchases are priced at this visit's live price, so they
  agree on it already. What differs is the load, not the price.
- The town's supply drop still priced a batch as one copy's loss times the
  copies, and oil at its average fuel share; #1670 fixed both in the dungeon
  only.

## Done

- `town_arrival_no_buyback` (compiled 0, shipped 1, RULES 28): `shed_action`
  remembers the kind of each sale, drop or Home deposit the arrival unload
  queues (`LiveState::shed_kinds`, one visit); `buy_rejected` then refuses it
  for the visit, shops and Home alike, as the quiver trim's kinds.
- `junk_town_exact_loss` (compiled 0, shipped 1): the town's carry-priced
  supply drop uses the dungeon's rule: `Model::removed_loss` for the loss and
  the stack order, whatever `junk_drop_by_value`, and the exploration reserve
  per cut (`removed_breaks_exploration`), oil's throwing bottles first over
  every carried oil stack.
- `scripts/borg-core-vendor.py` declares `borg_town_packing.rs` hooked
  (#1652's change; the check reported it), a commit of its own.
- Review of #1672 at `f1b762ac`:
  - P2-1: a kind joins `shed_kinds` only once the refreshed inventory carries
    fewer of it (`pending_shed`, settled in `settle_sale`, as the quiver
    trim's kinds): a refused sale or a step to clear floor blocks nothing.
  - P2-2: the priced cuts (dungeon and, with `junk_town_exact_loss`, town)
    try every allowed stack in the pick's order until one's batch pays
    (`Supply::Cuts`); before, a first stack whose batch did not pay ended
    the search though a heavier one later in the order would have.
- Unit test `a_shed_kind_lasts_the_visit`.
- Replay after the review fixes (same save and stretch): the dungeon now
  tries the next stack (10 slowed drops against 5), the Borg reaches town
  lighter, and the arrival unload sheds nothing, so the two switches change
  nothing there (14 visits either way). 3 same-visit buy-backs remain (2
  Cure Light Wounds, 1 oil), made by the ordinary planner during the visit
  (its own sale, then a re-solve that buys the kind again), not by the
  arrival. An experiment (not committed) applying the same guard to every
  sale, drop and Home deposit of the visit: 0 buy-backs, 20 visits, gold at
  the end 0 against 185. For the owner: extend the guard to every disposal
  of the visit, or leave that family (#1654, #1655) to its own issue.
- Replay of the #1663 save (turn 532,580 to 622,580, shipped settings, the
  two switches both 0, then both 1): at 0 it reproduces the round trip (15
  town visits, 9 same-visit buy-backs: 4 Novice's Handbook, 3 oil, 1
  Cleansing Power, 1 Cure Serious Wounds); at 1, 19 visits and none. Spare
  books are still given away (8 copies against 9); Novice's Handbook copies
  bought fall from 10 to 4; gold at the end 653 against 296. Smoke 4/4
  identical on both references (no smoke game arrives overweight). The trial
  is Cemetery evidence: borg-cemetery#196.

## Left, and for the owner

- Not measured (RULES 14); #1665 ships the carry pair, #1666 measures.
- **A cycle across visits remains**: the book is still given away on an
  overloaded arrival and bought on a later, lighter visit (4 copies bought in
  the replay). The guard stops the same-visit round trip only. The fix for
  that is to price the arrival's disposals against the load the visit will
  leave with, which needs the purchase solve first: a follow-up issue.
- The guard is a rule, not a price: a kind the visit really needs again
  (consumed between the drop and the purchase) waits for the next visit. The
  cleaner fix, pricing the arrival's shedding against the load the visit will
  leave with, needs the purchase solve to run first; not done.
- `borg_town_w_gold` 0 makes any positive value a purchase; left as is.
