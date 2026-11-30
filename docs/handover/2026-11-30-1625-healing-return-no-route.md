## 2026-11-30: A healing return with no route leaves the exit to the ordinary choice (#1625)

Finding A2·2 of Astra's audit 2 (#1609); possibly the mechanism of #935.

## Found

- `borg_leave_level` returned `follow_return`'s result first
  (`borg_think_dungeon_util.rs`), so with no reachable up stair and no Recall
  every caller (early, bored, exhausted exploration) got false and none
  reached the ordinary exit choice.
- Reproduced in the native fixture of #1214 (a wall blocks the only
  staircase): at the earlier play the later caller never chose an exit.
- Running the ordinary choice as it stood sets `goal.rising` (the healing
  shortfall is a reason to return there), which the healing return
  deliberately does not (`rising_to_town`); the fixture caught it, the flag
  outlived a restored reserve.
- Review of #1645 (MiniMax-M3.1-Flash, MCode): a save and restore of the whole
  flag also undoes other rising reasons and a deliberate clear (the Morgoth
  arm); and a Borg prepared for its depth never reaches the choice's
  `borg_must_return_to_town` arm, which is where the healing need entered, so
  the fallback had no rising intent at all; the ordinary Recall arms would
  also skip the flight-survival gate of `follow_return` (#758).

## Done

- `restock_return_route_fallback` (shipped 1, RULES 28; needs
  `restock_healing`): a false `follow_return`, with no Recall read, falls
  through to the ordinary choice; `borg_leave_level` is split into the wrapper
  and `leave_level_choice` (the C body, plus a `healing` argument).
- After the review: the choice carries the healing need itself (`healing`:
  climb, `g = -1`), raises no `goal.rising` for it (`borg_must_return_to_town`
  leaves the healing reason out while `ordinary_exit` is set) and skips its
  three ordinary Recall arms (`follow_return` is the healing return's only
  Recall, gated). There is no save and restore of the flag any more.
- Re-review of #1645: the two later power-dive arms (Morgoth dead, ready for
  DL99) set `g = 1` over the healing climb; both skip it now.
- Fixture `dungeon` asserts both settings; Python
  `test_failed_return_route_leaves_the_exit_to_the_ordinary_choice` runs them.

## Left, and for the owner

- #935's Ranger is not replayed; whether this is its mechanism is open.
- Not done: retrying the route only when the map, healing or Recall changes
  (the search is still one per think).
- After the fallback the ordinary choice may descend ("no up stairs found,
  going down", held while rising, #483, for `caution_rising_explore_ticks`
  turns on the level and within the position-danger bound) as it does for any
  other return; it is the C Borg's way to find another up staircase.
- On DL1 the ordinary choice's shop-rotation rule (`g < 0` becomes 0 for up to
  200 turns on the level) also holds a healing return with no route: the C
  Borg's own behaviour for any climb from DL1, left as it is.
