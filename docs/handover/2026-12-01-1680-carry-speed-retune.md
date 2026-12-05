# 2026-12-01 — #1680: carry speed retune

## What was done

The owner chose three changes on 2026-12-01, after the Gnome Mage of #1677
died at Slow (-3) carrying 129 lb under a 150 lb limit:

- **A new parameter,** `junk_slow_shed_slack_points` (compiled -1, which is
  #1667's percent rule; shipped 1). In the dungeon, the slowed drop and
  priced pickups wait while the load costs at most one speed point more than
  the load the Borg left town with (`borg_town_carry::tolerated_points`,
  tested in `the_town_keeps_room_and_the_dungeon_slack`).
- **A steeper town price:** `town_carry_speed_percent` 10 → 30 and
  `town_carry_speed_growth` 200 → 300. The first three lost points now cost
  90%, 270% and 810% of the trip weight, against 20%, 40% and 80% before.
- **The smoke reference,** `smoke-borg-rs`, is re-recorded. `smoke-mage-2`
  diverges at game turn 18,055.

## Checked

- CI's commands pass: fmt, clippy, `cargo test --release -p borg-core`
  (1,301 tests), and `check-param-citations.py`.
- Replays of 90,000 game turns from the same save, with `keep-load-rng`,
  comparing the shipped values with the retune. Speed was read from the
  status line of every recorded screen:

| Replay | Dungeon time at -3 | at -2 | at -1 | Departure speeds | Load at the end |
|---|---|---|---|---|---|
| #1677 Mage (save 2,706,814), before | 80% | 20% | 0% | -3, -3, -3 | 122 lb |
| #1677 Mage, after | 15% | 47% | 37% | -3, -1, -1, -1 | 98 lb |
| borg-cemetery#196 Priest (save 532,580), before | 0% | 0% | 26% | -1 on 10 of 29 trips | — |
| borg-cemetery#196 Priest, after | 0% | 0% | 3% | 0 on all 46 trips | — |

No replay died.

## Found

These are the side effects the retune exposed. They are filed as #1681.

- **The town never sheds kinds it doesn't value.** The Mage kept 21 Identify
  Rune and 17–21 Remove Hunger scrolls, about 20 lb, to the end of both arms.
  Its first departure under the new values was still at -3: the town only
  unloaded a Metal Cap and sold one [First Spells].
- **The light useful items go first.** At the new price the Priest sold 2
  Potions of Speed and 3 Cure Light Wounds, and the Mage sold 1 Potion of
  Speed. The slowed drop dropped Cure Light Wounds in both arms.

## Left

- #1681: the shedding order.
- #1666: the borg-zoo measurement of the carry settings.
