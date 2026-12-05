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

### Review fixes (review of #1660)

- `track-p` (`cd8b9eb3`) merged into the branch, without a rebase (RULES 1a, 5),
  and the citations refreshed with `scripts/check-param-citations.py --fix`.
  Checks, smoke diff (4/4 identical to `smoke-borg-rs`) and the issue's
  replay repeated on the merged tree, with the same result.
- The "#1656" clause is kept only on `item_use_emergency_mushroom`. It was
  also on the descriptions of three kinds `harmful_item` never matched.
- The first commit's attribution trailers stay, because RULES 5 forbids
  amending published commits. The later commits and the PR body carry none
  (RULES 4).
- The branch name `claude/nifty-newton-0ooe76` instead of
  `task/T1656-…` (RULES 5) is set by the session; the owner decides.

### Owner decision: ship the switch off (2026-11-30)

The owner turned `item_use_emergency_mushroom` off in `harness/pborg.yaml`:
the mushroom's hallucination (`TIMED_INC:IMAGE`, 25+5d5 turns) costs the
Borg its item attacks and its reading of the monster list, and the Borg
cannot play through it. So the planner no longer buys the mushroom, and the
junk policy discards it as harmful, as before #1509. The code fix stays, on
the owner's word: it is dormant with the switch off and keeps the buy and
discard policies in agreement if the switch is turned on again. The smoke
suite plays the same (4/4 identical to `smoke-borg-rs`), so the reference is
not re-recorded. `track-p` @ `b8c75870` (#1659) merged in, citations
refreshed.
