# #1586: spares stay at Home until displaced

Branch `claude/fervent-sagan-mvxijj` (from `track-p` 933bf822, after PR #1578),
Track P, P8.

## What was done

Owner rule (2026-11-30): spares go to Home until something more important
displaces them; with no room, the first to go are pieces of a slot that
already has a spare, worn gear apart. On the melee cap: "the rule replaces the
cap, just do not make me carry redundant".

- `harness/pborg.yaml`: `town_home_melee_spares` 0 (was 2). A spare melee
  weapon, an artifact included, now goes to Home with the other spares
  (`town_unload_spares`, #1573); nothing redundant stays carried.
- New setting `town_home_spare_displacement` (default 0, shipped 1).
  `borg_town_live::displace_for` runs where the unload would drop an
  identified spare because Home has no room, in the unload's loop and in the
  ranked cleanup's release (`pack_gear_disposal`). When the spare's slot has
  no spare at Home (fewer than two for rings) and another slot has more, the
  least valuable piece of that slot (an artifact last) is withdrawn and sold
  or dropped (`release_home_stack`); the spare is stored on the next decision.
  A staged Home loadout and a piece Home refused to give back are never
  chosen. A piece taken from Home this visit is not stored again.
- New setting `town_home_spares_per_slot` (default 1, shipped 1, owner's
  word): the spares a slot may hold at Home before its extras give way,
  twice that for the ring fingers.
- `test_town_loadout`'s #1448 case now sets the cap of two itself (the
  fixture asserted the shipped value).

## Checked

- Unit test `borg_town_live::tests::a_second_spare_gives_way_to_an_empty_slot`
  (the slot rule, rings, artifacts last, pinned pieces).
- Native `test_town_unload_spares.py`: with a Home gear group of two filled by
  a Robe and a Soft Leather Armour [8,-2], the spare Wicker Shield [2,+2]
  displaces the armour (withdrawn, dropped) and is stored; with the setting at
  0 it is dropped.
- `test-engine.sh --fixtures` on CI's test feature set: all pass.
- CI's cargo commands, `check-param-citations.py`.
- Smoke, borg-rs core, shipped settings: 4/4 identical to `smoke-borg-rs`.

## Not checked

- A Home full from earlier visits (the town fixture starts with an empty
  Home; the case fills a two-slot gear group in one visit).
- No zoo measurement (RULES 14).

## For the owner

- With the cap gone, the #1310/#1316 rules decide which melee spares the
  gear plan keeps; the rest go to Home or the floor like other gear.
- "More important" is read as: a spare for a slot with no spare at Home
  beats a second spare of another slot. When no slot has a second spare,
  the incoming spare is dropped as in #1573 (the #1435 ranking still decides
  everything else at Home).
