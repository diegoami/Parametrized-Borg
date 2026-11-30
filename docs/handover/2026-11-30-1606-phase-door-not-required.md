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

**Checks run** (on the head that merged `track-p` at `42d4ea40`, the borg-rs v16 refresh and the engine at `c14fa18b`):
- **CI's cargo commands:** `fmt`, `clippy -D warnings`, workspace tests, and `cargo test --release -p borg-core` (1271 passed).
- **Param citations:** 0 wrong.
- **Smoke:** re-recorded for the merged head (the earlier reference was for the pre-merge tree). 3 of 4 games play differently from `track-p`'s reference, none dies, and the new reference replays 4/4 identical.
- **Native fixtures:** CI's whole `--fixtures` set passes on the full test-feature build (`test-hallucinate,test-perception,test-stair-handoff,test-combat-heal,test-town-loadout,test-cursed-spares,test-town-review,test-junk-consumables`). `test_core_profile_contract` and the healing restock cases (food, not Phase Door, as "a different supply shortage") are in it.

**Owner, 2026-11-30: do not merge yet.** Measure first in the zoo, with characters
starting at level 30, DL20 and 20,000 gold, and count the Phase Doors they use.

**What the zoo needs for that start.** `start-depth=N` and a record carrying gold
exist (`harness/README.md`; `arrival-supply-surplus.build` has 5,000 gold). A record
start applies only levels 1..15 (`engine/frontend/main-borgh.c`, the build applier), so
level 30 needs that limit lifted and a record with 30 levels of HP rolls. It is a
constructed start: a synthetic scenario, reported apart from population results
(zoo `SCENARIO-EVALUATION.md`), not a munchkin start inside the Borg (RULES 15).
The arms: this PR's head against `track-p` at `42d4ea40`, the same starts, counting
Phase Door reads (`escape_phase` and the others) per game.

**For the next session.** Left to do:
- the owner's decision on the level 30 start (lift the 1..15 limit, or measure at level 15);
- the zoo request issue (borg-zoo, RULES 20) with the exact commit, once the start exists;
- GitHub CI on the PR head, the owner's word, then the merge into `track-p` (RULES 1a).
