## 2026-11-29: Multi-cure coverage shared by both purchase paths, gated on the base Phase Door reserve (#1550)

Follow-up to the rereview of #1521 (merged into `track-p` at `4b7ba7a2`;
related #1504, #1511). Two findings in the town planner's multi-cure bonus
(`town_multicure_percent`, shipped 24).

### What was done

1. **One baseline for both purchase paths.** `Model::gain`, which scores a
   regular purchase, counts the multi-cure row against the pack plus the Home.
   `Model::home_offer`, which scores a purchase bound for the Home, counted the
   Home column alone. Now it reads the pack plus the Home for that row, like
   `gain` does. Other rows still read the Home column. The two columns stay
   separate, so `take`, `reserve` and `change`/`change_home` keep the transfer
   neutral.
2. **The gate reads the base Phase Door reserve.** The multi-cure gate used
   `csw_staples_covered` with the wealth-adjusted `phase_reserve`. With the
   shipped `town_phase_reserve` 3 and `town_wealth_escape_copies` 3, a rich Borg
   needed six scrolls. The gate now has two parts:
   - the builder passes the Recall gate and the light and food checks
     (`light_food_covered`, split out of `csw_staples_covered`);
   - `finish_policy_rows` checks Phase Door (`phase_covered`). It runs after
     the wealth policy row is written, so it reads the reserve's base target
     (`hard_target(PHASE_RESERVE)`, at least one scroll, as before), the same
     way it reads the base Cure Critical Wounds target (`ccw_covered`).
3. `docs/CALIBRATION.md` (`town_multicure_percent`) describes both changes.
   `check-param-citations.py --fix` updated the line numbers of the citations
   the edit moved (9 rows in CALIBRATION.md, and `params.rs`). Nothing else
   changed.

### What was found

- `home_offer` was the only place that valued the Home column alone. Every
  other multi-cure read (`gain`, `row_keep`, `take`, `reserve`) already used
  pack plus Home.
- The **Cure Serious Wounds reserve's** own staples check (`add_csw_reserve`,
  gated by `csw_staples_covered` with the same wealth-adjusted
  `phase_reserve`) has the same shape. A rich Borg needs six Phase Doors before
  that reserve is added. #1550 scopes only the multi-cure gate, so this was
  left unchanged: see *For the owner*.

### How it was checked

- New unit tests:
  - `a_carried_staff_covers_the_multi_cure_bonus_for_regular_and_home_offers`:
    a Staff of Curing in the pack or at the Home covers a Rod of Curing on
    both paths, below and above the gate. With no staff, the rod earns the
    full bonus on both paths once the gate is paid. Half a staff's coverage
    leaves the same remainder on both paths.
  - `the_multi_cure_gate_reads_the_base_phase_door_reserve`: with a reserve of
    three raised to six by the purse, six or three carried scrolls open the
    gate and two do not. A reserve that is off still needs one scroll.
- `the_multi_cure_gate_ignores_the_purse_extras_in_the_built_model` now gives
  its model one Phase Door, because the Phase Door part of the gate moved into
  `finish_policy_rows`.
- CI's commands: `cargo fmt --check -p borg-reborn-rs`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test --workspace --exclude
  borg-core`, `cargo test --release -p borg-core` (1143 pass, 4 ignored),
  `scripts/check-param-citations.py`, and `scripts/tests`. Locally,
  `tools/tests` fails to import: the sibling borg-cemetery checkout is not at
  `death-tools-pin.txt`. That is an environment problem; CI runs these tests.
- Smoke suite on the shipped core (borg-rs, the default): 4/4 runs identical
  to `harness/reference/smoke-borg-rs`, so no re-record. The suite's
  death-tools check needed `BORG_CEMETERY_DIR` set to a borg-cemetery checkout
  at `death-tools-pin.txt`, because the sibling checkout here had moved past it.

Not checked: a native game or a replay that reaches a Black Market curing
device, or a rich Borg at the multi-cure gate. The smoke games reach neither.
The Black Market purchase trace and the paired borg-zoo calibration from
#1504 are still open evidence gaps, as the issue says.

### What is left

Nothing new from this task. The zoo calibration of `town_multicure_percent`
belongs to #1504's measurement.

### For the owner

Should the Cure Serious Wounds reserve's staples check also use the base Phase
Door reserve? Today a rich Borg needs six scrolls before that optional reserve
is bought. If yes, it is a one-line change, and I will file it as its own issue
when asked.
