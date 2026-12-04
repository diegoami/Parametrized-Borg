# 2026-12-03: Breeders: leave, then flee, by the kills against the births (#1740)

Track P, P8. Owner's design, worked out in the session (2026-12-03), on Gnome
Paladin 1285833235 (borg-zoo run 47159371704, breeders-x8). Based on `track-p`
at `da1e83a1`. PR #1742 first carried a count-or-power "lost" mode; the issue
was rewritten and this replaces it.

## Done

Three settings. They first shipped at the play before #1740 (smoke 4/4
identical, no re-record). On 2026-12-04 the owner shipped them ("let us use
them and switch off those that become moot"): `caution_breeder_rate_leave` 1,
`caution_breeder_c_flee` 0, and `caution_flee_recall_breeders` 0 (see *Shipped*
below).

- `caution_breeder_rate_leave` (0). At 1, with `caution_breeder_stoppable` on
  (policy 3+), the stoppable test (expected births against the kills of the
  Borg's best attack, on judged thinks) decides twice:
  - **Leave:** births at `stoppable_births_percent` × 100 /
    `caution_breeder_leave_fraction_percent` reach the kills on `confirm`
    thinks in a row. The result is `start_leaving`, owned by the rule
    (`breeder_rate_leaving`). It is not set over another leave, and it is
    withdrawn when no breeder is known. The hunt is untouched: the near kill
    flow still takes breeders, then the leave block walks to the stairs.
  - **Flee:** births at `stoppable_births_percent` reach the kills as long.
    The level is lost as before, plus `start_fleeing`, handled in the main
    think's flee block (after the attack, before the kill flows).
  - The count loses no level. There is no lost-level Recall hold or timer.
  - During the rate leave or the flight, a breeder on the stair path is judged
    on its damage alone (`dangerous_path_blocker`).
- `caution_breeder_leave_fraction_percent` (50): leave at 400% against the
  flight's 200%; 33 → 606%.
- `caution_breeder_c_flee` (1): C1 (`borg_check_breeders`'s leave and flee),
  C2 (caution's "Fleeing (breeder level)") and C3 (breeders as scary guys, in
  `c_named_scary` and in the scary list's breeder entries, which read the
  same stand flag). 0 turns all three off.

## Shipped (2026-12-04)

- `caution_breeder_rate_leave` 1 and `caution_breeder_c_flee` 0, compiled and
  in `harness/pborg.yaml`.
- `caution_flee_recall_breeders` (O3, #557) 0: the owner called it
  redundant. With `caution_flee_recall` 1 and
  `caution_flee_recall_gate_below_depth` 1, both shipped, every caller goes
  through `recall_allowed_with`, which never asks the breeder exception, so
  0 changes no play.
- Moot, left as they are because they have no off value of their own:
  `caution_breeder_lost_recall_turns` (0 would mean Recall at once) and
  `caution_breeder_flee_max_level` (read only by C2). The scary list's breeder
  entries read `caution_breeder_c_flee`, so they are off with it.
- The three keep their old values as their engine-free test defaults (`; 0`,
  `; 1`, `; 5`) and in `harness/pborg-legacy-defaults.yaml`
  (`BORG_CORE_OVERRIDES=off`), as `historical_profile_preserves_the_engine_free_defaults`
  requires.
- `scripts/rerecord-smoke-borg-rs.sh` on the commit: the smoke games are 4/4
  identical to `smoke-borg-rs` (no breeder decision in them), so nothing was
  re-recorded.
- Zoo pilot requested: borg-zoo#966 (filed before this change; its `ship`
  arm is today's old play, its `half` arm the new shipped values).

## Found

- **Why the Paladin died.** On a lost level, C3's scary flag started caution's
  "Desperate for Stairs (three)" walk. That walk runs before the attack, and
  its path check priced a mouse at 37 with fear prices against 4 without.
- **What the zoo found** (borg-zoo run 47214350835, borg-zoo#756). Policy 2
  (no stoppable) saves the Paladin. But in breeders-x8 it reaches CL5 in 14
  fewer and 4 more games (p = 0.031). Kill first is worth keeping.
- **A test-only link failure.** A `borg_note` placed before
  `note_breeders_stoppable`'s early return broke the release test link: the
  settings fold to their compiled defaults there, and
  `with_the_switches_off_nothing_changes` calls the function. The withdraw is
  therefore gated on the switch, and the switch's engine-free test default
  stays 0.
- **Replays** with `harness/run.sh` (breeders-x8, 100,000 turns, `exact,menu`).
  "New" means `rate_leave` 1 and `c_flee` 0:

  | game | settings | result |
  |---|---|---|
  | Paladin 1285833235 (4, 5) | shipped | dead at 33,497, as the zoo |
  | | new | alive, CL6 |
  | | new, fraction 33 | alive, CL6 |
  | Druid 1169386844 (6, 2) | policy 4 | dead at 41,403 |
  | | policy 4 + new | alive, CL7 |
  | | new (policy 3) | alive, CL7 |

  - In the Paladin's new game a failed teleport had set fleeing at 32,916.
    The rate rules added nothing, and the flee block walked it out.
  - In the Druid's new game the rate leave fired 5 times, and once became a
    flee (46,095).
  - Named games, not a measurement.
- **Smoke with the new values:** 4/4 identical (no breeder decision in them).

## Left, and for the owner

- **Read borg-zoo#966** and choose the fraction (50 or 33). The new values are
  shipped as a hypothesis until then (RULES 14).
- **The rate is judged only on thinks with something to attack.** The owner
  is not worried about scattered breeders (2026-12-04); not an open item.
- **#644's no-rest leave** is kept, as decided.
- The review of #1742 is in progress; no merge before the owner says it is
  done.
