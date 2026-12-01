## 2026-12-01: The dungeon's carry price is the one saved at departure (#1664)

Step 1 of the plan on #1663
([comment](https://github.com/diegoami/borg-reborn-rs/issues/1663#issuecomment-7295645575)).

## Found

- `borg_town_carry::live` prices a speed point at `town_carry_speed_percent`
  of `borg_town_w_trip` × `Journey::of(st).exposure()`. Below ground the
  journey is not the one the town priced (depth, forecast), so a dungeon
  check reading `live` would weigh weight at another price than the one the
  purchases paid. Today no dungeon check reads it: `supply_surplus` filters
  the kit to town (`borg_junk.rs:978`), which is #1663.
- `LiveState` is rebuilt on every level change (`settle_sale`), so a value
  saved there must be carried across explicitly, as the retained gear is.

## Done

- `LiveState::trip_carry_unit`: the speed point's value (`Carry::unit`) the
  planner priced the load at, saved at each town think (`choose_plan`, after
  `visit_gate`); the last one before departure is the trip's. Kept across
  levels by `new_level`, the rebuild `settle_sale` now calls (same fields as
  before, plus this one).
- `borg_town_carry::trip_kit`: the live kit (weight, limit, unloaded speed,
  Strength stay live, so a Strength drain or a speed item counts) priced at
  the saved unit; `live` when nothing was saved (a game loaded in the
  dungeon). Unread until #1663; marked `expect(dead_code)`, which removes
  itself.
- Unit tests `the_trip_price_is_the_departures` and
  `the_trip_carry_price_survives_a_new_level`.
- No change to play: the value is only written. Parameter citations moved
  by the new lines refreshed (`check-param-citations.py --fix`).

## Left, and for the owner

- #1663 reads `trip_kit` in the dungeon (`best_cut`, `junk_slow_shed_percent`).
- The unit is not in the save file: after a reload in the dungeon the live
  price stands until the next town visit.
- Only the unit is saved. `growth` and `pivot` are settings, the same in
  town and dungeon.
