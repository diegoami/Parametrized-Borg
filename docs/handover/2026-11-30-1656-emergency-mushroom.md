## 2026-11-30: Keep a harmful kind the core uses: the Mushroom of Emergency (#1656)

The shipped `item_use_emergency_mushroom: 1` (#1509) moves the Mushroom of
Emergency out of the never-used kinds (`LIFTED` in
`borg_town_capability.rs`), so the town planner buys it as the 200-HP heal.
The junk policy's `harmful_item` still classified it as harmful, because of
its `TIMED_INC:IMAGE` (object.txt), and `junk_discard_harmful_in_town`
dropped and ignored the copy on the same visit. The dungeon discard
(`borg_discard_harmful_item`) would have dropped it too.

The three discard sites (`borg_discard_town_consumable`,
`harmful_item_drop` and the ignore-instead-of-drop branch of
`drop_surplus`) now use `harmful_carried`, which skips a kind whose
`LIFTED` switch is on. With the switch off the mushroom is harmful again, as
before. Of the other `LIFTED` kinds, only the Emergency mushroom has a
harmful effect, so nothing else changes.

### How it was checked

- Unit test `a_harmful_kind_the_core_uses_is_not_discarded`; CI's cargo
  commands.
- Smoke suite on the default (borg-rs) core: 4/4 runs identical to
  `smoke-borg-rs`, so the reference is not re-recorded.
- The issue's replay (`harness/run.sh OUT 1759985081 0 2 1506001
  exact,menu,keep-load-rng -- -load SAVE`, Cemetery save `58598bfa…`):
  at `7eb46e51` the Druid buys the mushroom at turn 1,503,467 and drops it
  at 1,503,477; with this change it buys the mushroom, keeps it, and reaches
  DL14 by turn 1,506,001.

### What is left and owner decisions

- No zoo measurement: whether eating the mushroom pays for its 180 gold
  remains #1509's question.
- `scripts/borg-core-vendor.py check` reports `borg_town_packing.rs` as
  differing from borg-rs and not declared, already on `track-p` at
  `7eb46e51`; this PR does not touch it.
