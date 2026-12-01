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

- Two carry prices in `LiveState`: `town_carry`, the whole `Carry` (unit,
  growth, pivot, unloaded speed, Strength) the planner prices the load at,
  saved at each town think (`choose_plan`, after `visit_gate`); and
  `trip_carry`, the departure's. On each level change `new_level` (the
  rebuild `settle_sale` runs, extracted with the same kept fields) moves the
  visit's `town_carry` to `trip_carry`. So the dungeon and the next town's
  arrival cleanup (`unload_arrival_kit`, the #1668 caller) read the
  departure's price, and the next visit's own pricing replaces it only on
  leaving again. While `LiveState` still belongs to an earlier level (no
  `settle_sale` on this one yet) the reader takes its town price, which is
  then the departure's (`trip_carry`, `departure_carry`).
- `borg_town_carry::trip_kit`: the live weight and weight limit priced at
  the departure's whole `Carry`; `live` when none was saved (a game loaded in
  the dungeon). The unloaded speed is the departure's too (review of #1669,
  P2-1): at pivot 110 and growth 200 a speed item found below ground would
  otherwise halve the reward for shedding the first point. A Strength drain
  still counts, through the live limit. Unread until #1663; marked
  `expect(dead_code)`, which removes itself.
- Unit tests `the_trip_price_is_the_departures` and
  `the_departure_carry_lasts_until_the_next_departure` (the arrival cleanup
  keeps the previous departure's price, review of #1669, P2-2).
- No change to play: the values are only written. Parameter citations moved
  by the new lines refreshed (`check-param-citations.py --fix`).

## Left, and for the owner

- #1663 reads `trip_kit` in the dungeon (`best_cut`, `junk_slow_shed_percent`).
- The prices are not in the save file: after a reload the live price
  stands until the Borg next leaves town.
- A speed item found in the dungeon does not change the price until the
  next departure; that is the point of the snapshot, but it means a Borg
  that became faster below ground sheds at its slower departure's price.
