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
  `trip_carry`, the departure's. Only leaving town moves the first to the
  second: each `borg_update` reports the depth to
  `borg_town_live::observe_depth` (a declared hook in `borg_update.rs`),
  which departs when the depth it last saw was 0 and the new one is deeper.
  It keeps its own depth, because `status.old_depth` can hold a map-reset
  sentinel (126 for the stuck-in-town reset, before a Teleport Level; 128)
  that would hide the departure (review of #1669 at `de841a4c`). The
  `LiveState` rebuild on a new level clock (`new_level` in
  `borg_town_live.rs`, extracted from `settle_sale` with the same kept
  fields) carries both prices and that depth unchanged, because the level
  clock also resets within town (`borg_money_scum`, review at `926c7d7d`).
  Reincarnation clears all three (`forget_carry`, a declared hook in
  `borg_reincarnate.rs`). So the dungeon and the next town's arrival cleanup
  (`unload_arrival_kit`, the
  #1668 caller) read the departure's price.
- `borg_town_carry::trip_kit`: the live weight and weight limit priced at
  the departure's whole `Carry`; `live` when none was saved (a game loaded in
  the dungeon). The unloaded speed is the departure's too (review of #1669,
  P2-1): at pivot 110 and growth 200 a speed item found below ground would
  otherwise halve the reward for shedding the first point. A Strength drain
  still counts, through the live limit. Unread until #1663; marked
  `expect(dead_code)`, which removes itself.
- Unit tests `the_trip_price_is_the_departures` and
  `the_departure_carry_lasts_until_the_next_departure` (the arrival cleanup
  and a clock reset in town keep the previous departure's price, reviews of
  #1669) and `a_departure_after_a_map_reset_is_still_one`.
- No change to play: the values are only written. Parameter citations moved
  by the new lines refreshed (`check-param-citations.py --fix`).

## Left, and for the owner

- #1663 reads `trip_kit` in the dungeon (`best_cut`, `junk_slow_shed_percent`).
- `scripts/borg-core-vendor.py check` reports `borg_town_packing.rs` as
  changed and not declared hooked; that comes from #1652, already on
  `track-p`, not from this task.
- The prices are not in the save file: after a reload the live price
  stands until the Borg next leaves town.
- A speed item found in the dungeon does not change the price until the
  next departure; that is the point of the snapshot, but it means a Borg
  that became faster below ground sheds at its slower departure's price.
