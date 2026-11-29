## 2026-11-29: Home replacements scored before and after the move (#1444), and a zero-gold artifact sale in a game (#1448)

Owner, 2026-11-29: "Do Now: #1444's scoring and #1448's zero". One item of each
issue; the others stay open on them.

### What was done

**#1444, the replacement scoring** (`borg_town_home_budget.rs`, from the design
review's P2 item 3, issue comment 7245376597).

- A supply entry now carries its `Source` (capability, renews, copies). A stack
  is valued by what it adds to the Home its group would hold (`Held::gain`): a
  supply by its capability's value with it less without it, a piece of gear by
  the properties it adds and its power share, as before. The static rank among
  all stacks of a capability, Home and pack together, is gone from the ranking.
- `place_group` keeps the stacks at Home first while there is room, then fills
  the free slots with the best additions, then makes a replacement only when what
  the newcomer adds to the rest beats what the leaving stack adds to it, by
  `town_home_replace_margin_percent` when a stack at Home would leave for one
  that is not. Both sides are valued from the same inputs in one call. So a
  stack replacing the only source of a capability (one the visit has already put
  outside, or the one it would replace) is valued as the first source, and a
  stack of the same worth as the only source moves nothing. Every replacement
  raises the group's value, so the loop ends (bounded as a guard).
- The move budget's "nothing new" no longer sets scores to `i64::MIN / 4`; the
  pool simply leaves non-incumbents out (`admit_new`).
- `supply_fits` (a Home purchase): a top-up merging into a Home stack the budget
  keeps uses no slot and fits; one that would merge into a stack put outside does
  not; a new stack fits when `added_value` (the capability's value after less
  before, the stacks put outside this visit not counted) is above 0.
- `docs/CALIBRATION.md` ("The Home slot budget") says what the margin compares;
  13 citations moved with the code (`check-param-citations.py --fix`).
- Unit tests: `a_replacement_of_the_only_source_scores_as_the_first_source`,
  `an_equal_replacement_of_the_only_source_moves_nothing` (both fail on the
  static ranking: it scored the leaving or the current source as a second one),
  `a_new_stack_is_valued_by_what_it_adds_to_its_capability`. The 20 earlier
  tests pass unchanged.

**#1448, the accepted zero-gold sale of an artifact** (native).

- New case `zero-sale` (`BORG_TEST_TOWN_LOADOUT`, `engine::setup_test_zero_sale`,
  `borg_town_loadout::zero_sale_fixture`, test
  `test_an_artifact_over_the_melee_cap_is_given_for_zero_gold`): a CL20 Priest
  with no gold wields a Dagger (+25,+50); Home holds Daggers (+20,+40) and
  (+20,+38); the pack holds the Glaive of Pain, at the shipped settings (cap 2,
  one alternative, exploration first on). The fixture checks the plan releases
  the artifact and keeps both Home spares, that `birth_no_selling` is on, and
  that every shop that buys it quotes 0. The Borg then plays the visit: the
  native log has `You had the Glaive of Pain (6d9) (+0,+30) (b).` (store.c:1966,
  the give message) and no drop.

### What was found

- 'Narthanc' could not be the artifact: its Fire Bolt activation makes it an
  upgrade over a Dagger (+25,+80) in `borg_power_equipment` (326920 against
  345170), whose damage terms saturate (+30 to-dam adds 900). An artifact with
  an activation outranks plain spares under the cap whatever their damage; the
  Glaive of Pain (no flags, no activation) is the lowest-power artifact the
  fixture can use. Under the cap that is the owner's rule (rank by power), so it
  is reported, not changed.

### How it was checked, and not

- `cargo fmt --check -p borg-reborn-rs`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `cargo test --release -p borg-core`, `cargo test --workspace
  --exclude borg-core`, `scripts/check-param-citations.py`.
- CI's fixture list (`.github/scripts/test-engine.sh --fixtures`) on CI's test
  build (`test-hallucinate,test-perception,test-stair-handoff,test-combat-heal,
  test-town-loadout,test-cursed-spares,test-town-review,test-junk-consumables`):
  every module passes, the new case among them.
- Smoke at the shipped settings: 4/4 runs identical to `smoke-borg-rs` (built
  from this tree on `63ca3f31`), so no re-record. Those games hold no Home
  supplies that a replacement would decide.
- Not checked: the replacement scoring in a game (no native case builds a Home
  where a replacement for the only source is decided); nothing is measured
  (RULES 14). The zero-gold sale from Home (`release_home_gear`, a withdrawal
  then a sale) is not run in a game; the pack sale is.

### What is left

- #1444: the failed-command native refusal case; `Heal` counting a Staff of
  Healing with the potions the DL100 rows count; #1433's surplus CCW/CSW;
  planning a victim for a purchase into a full group.
- #1448: the full receiving shop (`release_home_gear` has no room check before
  the withdrawal); the native swap case; the full Home with four spare weapons
  and an arriving Teleportation stack.
