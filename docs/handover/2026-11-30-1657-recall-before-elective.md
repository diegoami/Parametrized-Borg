## 2026-11-30: The Recall requirement covers a Recall departure (#1657)

## Found

- `leave_town` reads a Word of Recall only with three in the pack (C
  `borg_leave_level`, `borg.trait[BI_RECALL] <= 2`); the live planner's
  requirement is `town_recall_reserve`, shipped 2. A Borg holding two had its
  reserve met. The third copy was valued only on the diminishing Recall curve,
  and Recharging outbid it.
- Replayed natively (the issue's command, the Cemetery save `87d662d7…`, build
  of this branch with the switch off): the same purchases as the issue, Detect
  Invisible 75, Recharging 200, Phase Door 30, then "Not enough recalls to
  recall", and the stairs; at the cap (turn 2,506,010) it is alive on DL6.

## Done

- `town_recall_departure_reserve` (compiled 0, **shipped 1**, RULES 28): where
  the departure would recall (`recall_departure_copies`: deep enough, an
  engine destination), the requirement (`recall_reserve_target`) is at least
  `RECALL_DEPARTURE_COPIES` (3, now also the constant `leave_town` and
  `recall_check_depth_of` read). It applies wherever the live planner read
  `town_recall_reserve`: the reserve row, the keep of a carried Recall
  (`exploration_target`, from the model's reserve row), the plan's storing
  settings (`Storing::live`, recorded in the plan so replays need no live
  state), the purchase cap, the basics' cost, the dear-rows gate. The
  `buy_recall_from_gold` floor is unchanged. Older plan records replay with the
  plain setting (`Storing::settings`).
- Same replay with the switch on: the Borg buys the third Recall first (turn
  2,501,128), then Detect Invisible, Berserk Strength and two CLW, reads
  Recall into the dungeon and is alive on DL19 at the cap.
- Unit tests: the departure's copies, the raised requirement, the keep from the
  reserve row.

## Not checked, and for the owner

- No zoo measurement (RULES 14): the replay shows the one case, not an effect.
- An unprepared Borg ("Way too scary to recall") still wants the third copy;
  it walks this time and holds the copies for the next visit.
- Below `buy_recall_from_gold` (200 after the urgent needs) the requirement
  still does not count, so a poorer Borg with two Recalls can still take the
  stairs; whether the floor should give way for the departure copy is the
  owner's call.

## Checks run

- CI's cargo commands: `fmt --check -p borg-reborn-rs`, `clippy --workspace
  --all-targets -D warnings`, `test --workspace --exclude borg-core`, `test
  --release -p borg-core` (1281 passed).
- `scripts/check-param-citations.py`: 0 wrong (after `--fix`).
- `engine/tests/test_core_profile_contract.py` and
  `test_inventory_parameters.py` pass (after `scripts/setup.sh` put the
  Cemetery tools at their pin).
- Smoke on the default core: 4/4 identical to `smoke-borg-rs` (every game stays
  above DL8, where the switch has no effect); no re-record.
