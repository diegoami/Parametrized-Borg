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
