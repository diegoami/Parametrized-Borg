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

### Review of PR #1479 at 6c4707ae (Codex, GPT-6, comment 7250602059)

Fixed, on `track-p` merged at `8fb22590`:

- P2, a carried stack the pack must keep evicts a Home source: a carried supply
  now competes with the copies it can deposit (`depositable`: the #1417 gate
  reserve's kept copies stay, a reserved book goes one copy at a time; a staff or
  wand counts the charges those objects carry). A stack with nothing to deposit
  has no entry, so it wins no slot and evicts nothing. Unit test
  `a_carried_stack_competes_with_what_it_can_deposit`; native case
  `budget-protected` (`test_a_challenger_the_pack_must_keep_does_not_evict_the_home_source`):
  one Scroll of Teleportation at Home in a one-slot supply group, a 5-charge Staff
  of Teleportation the gate reserve keeps whole (three Word of Recall carried,
  DL10 recall depth); the scroll stays inside. With the old scoring the same case
  puts the scroll at Overflow (checked by disabling the fix).
- P2, a shop device scored in objects: `supply_fits` scores the charges the
  bought objects carry (`copies_in`, obj-pile.c `object_copy_amt`:
  `pval * amt / number`), and keeps the object count for the merge check. Unit
  test `a_device_counts_the_charges_it_carries` (one six-charge staff over a
  two-charge second source adds value; as one object it was a third source).
- P3, a stack pushed to a third source keeps its slot: placement now runs in
  rounds (keep, fill, replace, then drop one unpinned supply that adds nothing),
  until nothing is dropped. Unit test `a_source_pushed_to_third_place_leaves_its_slot`.
- `zero-sale` now runs with the shipped `town_home_reserve` 1 (the test file set 0
  for cases it does not list), as `budget-protected` does.

Not fixed: the planner's other deposit floors (`reserve_keep`'s weighted
reserves, `restore_life_keep`, the copy-limit floor) are computed inside
`borg_town_utility` from the capability model, which `apply` does not have; a
challenger held by one of those can still win a slot. The Restore Life reserve
is the one supply capability that floor serves. No native case.

Checks: fmt, clippy, both cargo test commands, the citation check, CI's fixture
list on CI's test-feature build (22 modules pass; one earlier run failed three
`test_exploration_pack` cases with `unknown borg_param_town_arrival_planned_disposals`,
a setting `track-p` added; the module passed three reruns and the full list
passed again), smoke 4/4 identical to `smoke-borg-rs`.

### Rereview of PR #1479 at 8cbca8de (Codex, GPT-6, comment 7250984477), and the merge

`track-p` (`6fbb7e3d`) was merged into the branch: two conflicts, both parameter
citation line numbers (`borg_junk.rs`), regenerated with `check-param-citations.py --fix`.

Fixed:

- P2, deposit eligibility: `depositable(k, stash, removable)` now follows the paths
  that store a carried stack. A purchase for Home waiting to be stored
  (`borg_town_live::pending_stash`) is credited with its copies, whatever protects
  the kind; any other recent purchase (`just_bought`) is carried and wins no slot
  (the planner's `recent_purchase`). `protect_disposal` no longer bans storing
  (it bars a sale or a drop): a protected stack competes with the copies its
  targets and reserves let go (`Model::removable_copies`, the protected-surplus
  deposit's own measure). Unit tests
  `a_protected_surplus_is_a_candidate_and_a_recent_purchase_is_not` and the
  extended `a_carried_stack_competes_with_what_it_can_deposit`.
- P2, the single object of a Home purchase: `BUY_FOR_HOME` buys one object, so
  `borg_town_shadow` calls `supply_fits(.., 1)` and not with the shop's whole stack
  (the room, the merge and the charges are those of one object).
- P3, one quantity for the merge and the score: the entry builder finds the Home
  merge with the deposit quantity, not the whole stack; a reserved scarce book
  (`home_role == Scarce`, `keep_last_book`) credits the one copy the planner
  stores, not `qty - 1`.

Not done:

- The other utility floors (`reserve_keep`, `restore_life_keep`, the copy-limit
  floor) are still not read by the budget (the capability model exists only inside
  the plan step); `removable_copies` stands in for them only on a protected stack.
- No native case for a storable protected surplus or a carry-only recent purchase,
  and none for a multi-item shop offer in `supply_fits` (it needs a Home purchase
  with a shop stack of staves; no fixture builds one). Both are unit-tested on the
  pure function only.

Also: the `zero-sale` test now runs at the shipped town mode
(`BORG_PARAM_TOWN_SHOP_OVERLOADED=2`; it ran 1); it passes.

Checks: fmt, clippy, both cargo test commands, the citation check; CI's fixture
list (`test-engine.sh --fixtures`) on CI's test-feature build, all 25 modules
pass. Smoke was not re-run for this round (the change is in the Home budget's
entries and the Home-purchase quantity; the earlier 4/4 identical result was for
the previous head).

### Second rereview of PR #1479 at f5cec964 (Codex, GPT-6, comment 7256972653)

Fixed:

- P2, a gate stash the departure-discard rules do not know (Potions of Speed) never
  competed: `depositable` required a positive `Model::removable_copies` for every
  `protect_disposal` stack, and that function returns 0 for an unhandled kind. A
  stack with a gate-reserve floor (`KitItem::gate_reserve` set) now counts by that
  floor alone, which is what the ordinary planner applies; `removable_copies` caps
  only a protected stack outside the gate reserve. Unit test extended
  (`a_protected_surplus_is_a_candidate_and_a_recent_purchase_is_not`, a gate stash
  with removable 0 deposits `qty - floor`).
- Native case `budget-speed` (`test_a_gate_stash_the_discard_rules_do_not_know_competes_for_a_full_supply_group`,
  shipped town mode 2, `town_home_supply_slots` 1): five carried Potions of Speed
  against a Scroll of Rune of Protection (Glyph, rank 30 against Speed's 85) at Home.
  The fixture asserts its premises (mode 2, `protect_disposal` on the stack, the
  gate floor below the stack, `removable_copies` 0 for it, the surplus beating the
  scroll past the margin) and that the scroll goes to Overflow. With the old
  condition the case fails on that last assertion (checked by disabling the fix).
  `setup_test_zero_sale` now takes the setup by name (`zero-sale`,
  `protected-staff`, `speed-surplus`).

Still not done: the planner's `reserve_keep`, Restore Life and capped-kind floors are
read by no budget path (a protected stack outside the gate reserve is capped by
`removable_copies` instead); no native case for a carry-only recent purchase or a
multi-item shop offer.

Checks: fmt, clippy, both cargo test commands, the citation check, CI's fixture list
on CI's test-feature build (25 modules pass, the new case among them).
