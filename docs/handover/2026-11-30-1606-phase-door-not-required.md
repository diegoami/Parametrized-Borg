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
the exact commits (control `track-p` at `42d4ea407`, test the PR head), the endpoint
(Phase Door scrolls read per game, paired, by level band with level 15+ its own row)
and the gate. Population runs are started by the owner (RULES 20).

**For the next session.** Left to do:
- the owner starts the zoo run; read its result (no claim of improvement, RULES 14);
- GitHub CI on the PR head, the owner's word, then the merge into `track-p` (RULES 1a);
- if the owner still wants a start in town at level 15 with 20,000 gold, that is a new
  synthetic start in the engine frontend, its own task.
