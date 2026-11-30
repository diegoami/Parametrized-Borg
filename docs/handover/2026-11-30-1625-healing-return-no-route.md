## 2026-11-30: A healing return with no route leaves the exit to the ordinary choice (#1625)

Finding A2·2 of Astra's audit 2 (#1609); possibly the mechanism of #935.

## Found

- `borg_leave_level` returned `follow_return`'s result first
  (`borg_think_dungeon_util.rs`), so with no reachable up stair and no Recall
  every caller (early, bored, exhausted exploration) got false and none
  reached the ordinary exit choice.
- Reproduced in the native fixture of #1214 (a wall blocks the only
  staircase): at the earlier play the later caller never chose an exit.
- Running the ordinary choice sets `goal.rising` (the healing shortfall is a
  reason to return to town there), which the healing return deliberately does
  not (`rising_to_town`). The fixture caught it: the flag outlived a restored
  reserve. It is put back after the fallback.

## Done

- `restock_return_route_fallback` (shipped 1, RULES 28; needs
  `restock_healing`): a false `follow_return`, with no Recall read, falls
  through to the ordinary choice; `borg_leave_level` is split into the wrapper
  and `leave_level_choice` (the C body unchanged).
- Fixture `dungeon` asserts both settings; Python
  `test_failed_return_route_leaves_the_exit_to_the_ordinary_choice` runs them.

## Left, and for the owner

- #935's Ranger is not replayed; whether this is its mechanism is open.
- Not done: retrying the route only when the map, healing or Recall changes
  (the search is still one per think).
- After the fallback the ordinary choice may descend ("no up stairs found,
  going down", held while rising, #483) as it does for any other return.
