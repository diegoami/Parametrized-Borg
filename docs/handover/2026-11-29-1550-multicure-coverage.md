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
  that reserve is added. The first commit left it unchanged. The owner then
  asked for it too (below).

### Owner follow-up on the PR (2026-11-29)

The owner wrote: "yes add it too, and reduce those pesky phase door reserves,
who decided 6? Put them to 3, they seem to be always too many".

- `add_csw_reserve`'s staples check now reads the base reserve (`phase_base`),
  like the multi-cure gate.
- `harness/pborg.yaml`: every class ships `town_phase_reserve` 3. The Priest's
  8, the Ranger's 10 and the Blackguard's 10 overrides are removed, and
  `town_wealth_escape_copies` goes from 3 to 0, so a rich Borg's reserve also
  stays 3. These are hypotheses until borg-zoo measures them.
- Unchanged: the Phase Door curve, its free copies (`town_staple_phase`, 6 to
  11 by class) and the caps (`town_phase_max` 15, the Ranger 20). Past the
  reserve, those still value more scrolls.
- Where the 6 came from: #863 (the owner, 2026-11-21/22, "they tend to run out
  of them") shipped a reserve of 6 for every class, with the Priest at 8 and the
  Ranger and Blackguard at 10. #1503 (the owner, "put its minimum to 3, not 6")
  lowered the default to 3 but kept those class overrides. #1503's purse ramps
  (#1511, PR #1521, values marked as placeholders) added
  `town_wealth_escape_copies` 3, which brought a rich Borg's reserve back to 6.
- Smoke on the shipped core: the Priest's game moved, the other three are
  identical. On its first visit the Priest bought 3 Phase Doors instead of 8
  (5 + 3), and later bought a Cure Light Wounds. No game died; all reached the
  turn cap. `harness/reference/smoke-borg-rs` was re-recorded
  (`scripts/rerecord-smoke-borg-rs.sh`, 4/4 identical to the new record).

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
- Smoke suite on the shipped core (borg-rs, the default), **at `7ed17da5`, the
  two #1550 fixes only, before the Phase Door reserve change**: 4/4 runs
  identical to the reference of that time, so that commit needed no re-record.
  The reserve change that followed moved the Priest's game, and
  `smoke-borg-rs` was re-recorded at `bdcd57aa` (see *Owner follow-up*
  below; the current reference is that one). The suite's death-tools check
  needed `BORG_CEMETERY_DIR` set to a borg-cemetery checkout at
  `death-tools-pin.txt`, because the sibling checkout here had moved past it.

Not checked: a native game or a replay that reaches a Black Market curing
device, or a rich Borg at the multi-cure gate. The smoke games reach neither.
The Black Market purchase trace and the paired borg-zoo calibration from
#1504 are still open evidence gaps, as the issue says.

### What is left

Nothing new from this task. The zoo calibration of `town_multicure_percent`
belongs to #1504's measurement.

### For the owner

The question about the Cure Serious Wounds gate is answered and done (above).
`harness/check-ranger-phase.py` (#797) sets its own Ranger reserve, so the
removed override does not change it. A paired borg-zoo run (reserve 3 against
the old class overrides, counting games where the Phase Door stack hit zero, as
#863 measured) would test the new values. It is not filed; file it only if the
owner wants it.
