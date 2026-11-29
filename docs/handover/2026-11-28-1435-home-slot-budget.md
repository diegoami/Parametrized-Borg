## 2026-11-28: The Home slot budget, 16 gear and 8 supplies (#1435)

### What was done

`town_home_slot_groups` (compiled default 0, shipped 0: it fixes no observed
defect, so the owner decides when it is on, RULES 28, PLAN P9) splits the
Home's 24 slots into `town_home_gear_slots` 16 and `town_home_supply_slots` 8.
The ranking and the guards are in the new `borg_town_home_budget.rs`; the
parameters and their reading are in `docs/CALIBRATION.md` ("The Home slot
budget").

- **Groups.** `group_of(Role)`: Gear, LightGear, SpareWeapon, Artifact are
  gear; LatePotion, Scarce, Device are supplies; Renewable, Common, Reject,
  Ordinary have no budget and are cleared as before. A sum above the Home's 24
  slots is refused at start (`params::check_relations`).
- **Supplies** score `town_home_rank_<capability>` (the owner's 14 weights)
  x coverage (100 percent, then `town_home_repeat_percent` 25, then 0; 0 when
  a spell legal at `town_home_spell_fail` or a permanent rPois renews it) x
  fill (copies against the target, at least 10 percent). Targets come from
  the `prepared_*` gate counts (Teleportation, Healing, *Healing*/Life, Speed,
  Restore Mana) and `town_home_reserve_target` for the rest.
- **Gear** is a greedy set cover over `borg_home_power.rs`'s property weights
  (`home_<property>_one_weight`, then two less one for a second piece, 31
  properties) plus `town_home_gear_power_percent` of the piece's power, ties
  by weight then slot. Unknown wearables, a staged loadout and this visit's
  moves are pinned inside.
- **Enforcement.** The ranking runs once per kit (`borg_town_shadow::kit_of`,
  through `borg_town_home_budget::apply`) and sets the role `Overflow` (new,
  rank 0) on every stack outside its budget. The planner (`borg_town_utility`)
  never stores an Overflow stack, clears one at Home (`prune_low_priority_home`:
  sold, or dropped when no shop buys it), and, with the groups on, replaces no
  stack inside a budget by one of the other group; the one-third goal is off.
  Plan records are unchanged in shape: the roles are already recorded, and
  `slot_groups` is bit 1 of the `only_overweight` slot of the `storing` row.
  The ranked gear step (`organize_gear`) releases Home gear the budget put
  outside, and does not stash a pack piece it put outside. A Home purchase of
  a supply is offered only if its capability would fit
  (`supply_fits`: a free supply slot, or a score above the weakest stack by
  the margin).
- **Loop guards** (`Memory`, in `LiveState`, kept across visits): (1) one
  decision per key per visit, standing while the state moves; (2) an incumbent
  scores `town_home_replace_margin_percent` 25 higher; (3) an evicted kind
  (gear: the variant) is out for `town_home_evict_cooldown_visits` 3 unless
  its score rises past the margin; (4) a stack this visit bought, stored or
  withdrew is pinned (`just_bought`, `home_moved`); (5) after
  `town_home_max_moves` 8 stores, withdrawals and evictions nothing new is
  placed; (6) `home_moves` already refuses the reverse of a move in the same
  visit.
- **Version 2** (off): `town_home_shift_depth_step` (0) shifts slots from gear
  to supplies by depth, up to `town_home_supply_slots_max`.
- Tests: 14 unit tests in `borg_town_home_budget` (groups, shipped budget,
  fill and coverage, margin, cooldown, one decision per visit, move budget,
  the fixed point and five alternating visits, borrowing, rPois cover, ties);
  a planner test in `borg_town_utility` (Overflow cleared at Home and not
  stored, no cross-group trade, the old trade with the groups off); native
  `reserve-budget` (`engine/tests/test_town_loadout.py`): over the Priest
  fixture's Home with no slot in either group, every gear and supply stack is
  Overflow, the roles are the same when asked again, evictions are recorded
  once.

### What was found

- The one-third goal (`home_supply_balance`) and `home_replacement` ranked by
  role (gear 3, scarce 2): with the groups on neither may trade across them,
  or a potion would replace zero-power gear inside the 16.
- A Home stack with no capability in the owner's list (Deep Descent, a
  stat-neutral Scarce item) is Overflow: eight slots, fourteen capabilities.
  That clears it at Home; a carried one stays carried.

### How it was checked, and not

- `cargo fmt --check -p borg-reborn-rs`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test --release -p borg-core`,
  `cargo test --workspace --exclude borg-core`,
  `scripts/check-param-citations.py`, and the native `test_town_loadout`
  and `test_exploration_pack` on a `test-town-loadout` build.
- Off (the shipped value) the new code reads no parameter but the switch, so
  play is unchanged; smoke is compared at the end of the session (see the
  note of #1417).
- Not checked: the issue's native case of a Home with 20 gear pieces and 4
  supplies and an arriving Teleportation stack, and the native two-visit
  fixed point (the same Home and pack, zero Home moves the second time). The
  unit tests show the ranking is a fixed point and settles two near-equal
  candidates over five visits; the full flow through the shop was not run.
  Nothing here is measured (RULES 14): the zoo request (Home composition per
  visit from `BORG_TOWN_DUMP`, full-Home visits) has not been made.

### What is left, and owner decisions

- Not built: the section 5 cross-group exchange (a stack of
  `town_home_cross_min_copies` 10 taking a gear piece's slot); the borrowing
  rules (a borrowed slot is given back first, nothing bought into one); an
  allowance for unknown wearables (the owner's answer was none, so they are
  pinned inside and count against the 16).
- `town_home_reserve_target` is 5 copies for a capability no gate names: the
  issue says "one stack", which could be a copy or a full stack of 40. Say
  which.
- A renewable source is a spell legal at `town_home_spell_fail` (or a
  permanent rPois); a known activation does not zero a capability yet.
- The gear score uses the Home power `KitItem::power` (the gain as worn, for
  Home stock) where the issue names `GearChoice::power`; `town_home_gear_cover_percent`
  stays 100 until #1319 is decided.
- Two identical gear pieces share one decision (the key is the variant).

### Review of the design (Codex, GPT-6, issue comment 7245376597)

Fixed:
- Unknown wearables at Home count against the 16 whatever their role (pinned
  gear entries), and a supply top-up of a kind Home holds merges without a new
  slot (`supply_fits`). A gear purchase for Home needs a free gear slot
  (`gear_fits`).
- Over-cap stock converges: 20 gear pieces at a cap of 16 keep the best 16 and
  a pinned piece (a staged loadout, `retained_home_gear`) is never the one to
  go; a second pass moves nothing (`an_over_full_gear_group_converges_to_its_cap`).
  Evictions are decided in one pass, so the 20/4 case needs four evictions, not
  one per move budget. The ranked organizer's stash is gated by the decision;
  the staged loadout's deposit is not hooked, it is pinned and the others yield
  to it.

Not fixed (left, each worth an issue):
- Scoring a candidate as the first source after removing the only current one,
  and comparing Home before and after the proposed move.
- A failed command's retry guard beyond `buy_rejected`, a native refusal case,
  and a loop test beyond the three-visit cooldown.
- Planning the exact victim and the Home moves before buying into a full group.
  A purchase into a full group without a victim is not made today
  (`home_replacement` finds none), which is safe but never replaces.
- The DL100 targets are voluntary hoarding targets (the static entry point
  skips them); `Heal` still counts a Staff of Healing with the potions, and
  #1433's surplus CCW/CSW clause is not reconciled.

### Rereview of ca413fb (Codex, GPT-6, issue comment 7246055059)

Both P1 findings are open and filed as issues: a supply purchase and deposit
can make a ninth supply stack (the purchase planner sees a physical vacancy,
the merge check ignores a full target stack, the loadout's direct deposit has
no group check), and the move budget limits ranking but not the Home commands,
nor counts confirmed evictions once.

### Follow-ups #1442 and #1443

- #1442: `supply_room` is the one test of room in the supply group: a merge
  into a Home stack of the kind that is below its stack limit
  (`kb_info[tval].max_stack`), or a free slot of the group's own. `supply_fits`
  (purchase) needs it and a positive score; a full group buys nothing new, since
  no victim is planned for a purchase. The singleton stash follow-up
  (`deposit_fits`) and the staged loadout (`gear_room`: a swap from the pack or a
  shop adds a gear stack) ask the same. A same-kind stack already at its limit no
  longer counts as a merge. Unit test `a_full_group_takes_only_a_merge`; no native
  case for a refused purchase.
- #1443: the evictions a visit decides are limited to what is left of
  `town_home_max_moves` after the evictions already decided and the confirmed
  stores and withdrawals (`limit_evictions`, the lowest valued leave first); the
  others keep their slot for the visit. An eviction counts when decided, so a
  refused command still uses budget (bounded retries). The commands themselves
  are not gated in the executor, and a decided eviction that is never executed
  stays counted. Native: `a_move_budget_of_one_evicts_one_stack` (the fixture asserts
  one eviction under a budget of one); the actual Home commands are not counted in
  a game.

### Follow-ups #1443 and #1444 (second pass)

- #1443, executor: not gated, on purpose. A refusal in the executor would
  leave the planner choosing the same action every think and keep the visit from
  ending. The budget binds at decision time instead: the evictions a visit
  decides (`limit_evictions`), and, once `town_home_max_moves` is spent, no new
  admission (non-incumbents are placed outside), so no Home command beyond the
  budget is offered. A decided eviction that is never executed stays counted.
- #1444: a budget removal is tried at most twice a visit per stack
  (`Memory::may_try`, used by the ranked organizer), so a refused command does
  not repeat every think; the next visit starts again. A unit test runs an
  evicted kind through eight visits past the cooldown: a full group never takes
  it back, so there is no evict, buy, evict cycle. Not done: the native refusal
  case, scoring a candidate as the first source after the removal of the only
  current one, and #1433.

### Review of PR #1459 (Codex, GPT-6, comment 7247060759)

- P2, an extra stack by a deposit: a merge now means what `object_similar` says
  (`home_merge`: the same variant, the same inscription, room under the stack limit
  for the whole quantity), in the supply room check, the purchase offer, the stash
  follow-up and the placement of carried stock (a carried stack that does not merge
  is its own entry and needs a slot). Unit test for inscriptions and the limit; no
  native case with two differently inscribed stacks.
- P2, the move limit at the transaction boundary: `moves_left` is checked where a
  Home command is chosen: the gate withdrawal, the stash follow-up and the ranked
  stash. The executor is still not gated (see the earlier note) and no native case
  counts completed commands.

### Rereview of PR #1459 at e0f8549f (Codex, GPT-6, comment 7247761597)

- P2, an incompatible stack: carried supply stacks are placed one by one. A stack
  joins the Home stack it merges into by the engine's rule (`stackable`: the same
  kind and variant, charges of staves and wands not compared, inscriptions
  compatible when either has none or both are equal, and room under the stack limit
  for the whole quantity), else an earlier carried stack it stacks with, else it is
  an entry of its own that needs a slot. The live `STORE` into Home refuses a supply
  the group has no slot for (`deposit_fits`) and holds it as a rejected sale. The
  check is still description-based, not the engine's `object_stackable`: a rune the
  description does not show is not compared.
- P2, ordinary planner actions: the Home stores and withdrawals the planner chose
  are barred once the visit's budget is spent (`moves_left`, in the barred-choice
  filter of `evaluate`), as the gate withdrawal and the follow-ups are. No native
  case counts completed commands.

### Rereview of PR #1459 at 3813b83a (Codex, GPT-6, comment 7247912172)

- P2, a staged loadout: the displaced item's deposit needs a gear slot unless a Home
  stack takes it (`home_merge`) or the withdrawal frees a whole stack (a Home source
  of a single item); checked in the loadout's preflight for every source. The live
  `STORE` still checks supplies only, not wearables; no native case.
- P2, a purchase after the budget: a Home purchase needs a move left for its deposit
  (`may_buy_for_home` asks `moves_left`). No native case with a spent budget and an
  affordable offer.

### Shipped on (owner, 2026-11-29)

`town_home_slot_groups` and `town_home_gate_reserve` are 1 in `harness/pborg.yaml`
at the owner's word ("we ship with settings on, after review"), after the Codex
rereview of #1459 at `d989b748` found no blocker for the shipped settings. Not
measured (RULES 14); 0 restores the earlier play for a zoo comparison (RULES 20).
The two last findings of that rereview are fixed in the same PR: no staged loadout
starts once the visit's Home budget is spent, and a device leaves only if the pack
still meets the need without it. Checks with the settings on: the native town and
exploration tests (they read the shipped file) and smoke, 4/4 identical to
`smoke-borg-rs`, so no re-record.
