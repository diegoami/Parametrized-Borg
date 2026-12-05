## 2026-11-30: Phase Door is valued, not required (#1606)

The owner: "Let us make phase door NOT REQUIRED. Valuable, but not required. 0
as required, but with a somewhat better tail". The proposed values were
accepted the same day.

**Done.** Shipped values in `harness/pborg.yaml` only:
- **`town_phase_reserve` 3 → 0.** The town no longer buys the first copies as
  a requirement, before arrows and potions.
- **`restock_dl6_min_phase_door` 1 → 0.** No return to town for want of a
  Phase Door from DL6.
- **`town_staple_phase` +2 for every class:**
  - 6 → 8;
  - Warrior, Paladin, Rogue and Blackguard 8 → 10;
  - Ranger 11 → 13.

  The 80 percent decay past them (shared by every staple) and `town_phase_max`
  stay.

Tests that pinned the old shipped values:
- `test_core_profile_contract` reads the Warrior's `town_staple_phase` (10)
  instead of the reserve.
- `params::tests::consolidated_settings_preserve_all_nine_classes`' row for
  `town_staple_phase` moves by two.
- The historical replays that pin `town_phase_reserve` 6 keep it.

**Checked.** CI's cargo commands. The smoke re-record and the fixtures are
reported in the PR.

**Not checked.** No zoo measurement. Whether a Phase Door shortage now shows
in deaths is for the zoo.

**Later.** #1607: settings by level range, so that Phase Door could be
required again in a later band.

**Checks run** (on the head that merged `track-p` at `7a9602f1`, after the review of #1608):
- **CI's cargo commands:** `fmt`, `clippy -D warnings`, workspace tests, and `cargo test --release -p borg-core` (1278 passed).
- **Param citations:** `scripts/check-param-citations.py --fix` after the merge (34 rows, committed alone), then 0 wrong. `restock_dl6_min_phase_door` cites its read at `borg_prepared.rs:1175` (the fixer accepts any line of the reading function; the review asked for the exact one).
- **Smoke:** re-recorded for this head. The new reference replays 4/4 identical. Against `track-p`'s reference, 3 of 4 games play differently and none dies. The smoke is a determinism and reference check, **not a measurement**:
  - all four games end at DL1 (clevel 3 to 4), so `restock_dl6_min_phase_door` cannot fire in them; only the town planner at DL1 is exercised;
  - one outcome got worse: `smoke-mage-2` ends at clevel 3 and 17 max HP (was 4 and 24);
  - the Warrior plays 3,487 keys (was 5,576) and the Priest 3,169 (was 4,428), resting 1,399 turns (was 808).

  Whether any of this is good or bad is for the zoo (RULES 14).
- **Native fixtures:** CI's whole `--fixtures` set passes on the full test-feature build (`test-hallucinate,test-perception,test-stair-handoff,test-combat-heal,test-town-loadout,test-cursed-spares,test-town-review,test-junk-consumables`), and `test_core_profile_contract` passes (9 tests).
- **The DL6 gate is pinned off by a test now.** The healing restock fixture sets no Phase Door at DL6 with food and light in order and asserts no return to town. Before, nothing pinned the shipped 0. Food stands in as "a different supply shortage".
- **`test_core_profile_contract`:** it keeps the assertion that the legacy per-class name `town_phase_reserve__warrior = 3` reaches the Warrior's effective settings (it still held; it was not a shipped value), next to the new one for the Warrior's knee (10).

**The three values against the new `track-p`** (review of #1608, F1). `track-p` moved `town_departure_free_slots` from 2 to 0, added `restock_return_route_fallback` (1) and `danger_haste_counted_once` (1). The first only removes the fixed pack-slot target (the weight buffer has been off since #1577: `town_carry_speed_cost` ships 1, so `departure_room()` has no weight allowance, and `town_departure_free_weight` and its class overrides are inert), so it leaves more room for supplies, not less; a Phase Door stack is one slot even at the Ranger's 13 copies. The other two do not read the Phase Door rows. The values need no change; the zoo measures them.

**Owner, 2026-11-30: do not merge yet.** Measure first in the zoo and count the
Phase Doors the characters use. The owner first asked for characters starting at
level 30, DL20 and 20,000 gold, then chose level 15, and then, on being told what
that start cannot show, **normal births**.

**Why not a record start.** A record start with `start-depth=N` is a one-way dungeon
(`harness/README.md`: no recall, no up stairs), so the gold could never be spent, and
the settings changed here act only in town. A record also applies levels 1..15 only
(`engine/frontend/synthetic-build.c`), and a start in town from a record exists only
under the test-only `BORGH_TEST_JUNK_CONSUMABLES` flag. Normal births reach level 15
by play and use town as the change intends.

**The request:** [borg-zoo#876](https://github.com/diegoami/borg-zoo/issues/876), with
the exact commits (control `track-p` at `7a9602f1`, test the PR head), the endpoint
(Phase Door scrolls read per game, paired, by level band with level 15+ its own row)
and the gate. Population runs are started by the owner (RULES 20).

**For the next session.** Left to do:
- the owner starts the zoo run; read its result (no claim of improvement, RULES 14);
- GitHub CI on the PR head, the owner's word, then the merge into `track-p` (RULES 1a);
- if the owner still wants a start in town at level 15 with 20,000 gold, that is a new
  synthetic start in the engine frontend, its own task.
