## 2026-11-30: Combat danger counts an active haste once (#1623)

Finding A3·3 of Astra's audit 3 (#1613): `borg_danger.rs` added +10 for
`temp.fast` on top of a `BI_SPEED` that already carries the timed haste.

## Found

- Reproduced as arithmetic, not in a game: `BI_SPEED` has the timer's +10 at
  either `trait_speed_timed` (`borg_trait.rs:917-929`), `temp.fast` follows the
  same timer (`trait_timed_sync`, shipped 1), and `danger_one_kill_with` added
  10 again, so 110 + haste priced 130 against the engine's 120
  (`player-calcs.c:2176-2181`). Energy 30 gives the monsters a window of four
  game turns where 20 gives five.
- `borg_fight_defend.rs` sets `temp.fast` for one probe with no timer: that is
  the "simulated new haste" the audit says keeps the bonus.

## Done

- `danger_haste_counted_once` (shipped 1, RULES 28): the +10 is skipped when
  `BI_SPEED` already carries the haste (FAST or SPRINT, or TERROR when
  `trait_speed_timed` is on), and is kept under a durable try-on, which leaves
  the timer out of `BI_SPEED`.
- Unit tests `an_active_haste_is_priced_once` and
  `the_timed_haste_is_in_the_speed_trait`; `docs/CALIBRATION.md` section.

## Left, and for the owner

- Not measured and not seen in a recorded game; the claim is the arithmetic.
  The shipped play changes wherever a hasted Borg prices a fight, so
  `harness/reference/smoke-borg-rs` may need re-recording (see the PR).
- The audit's second direction (read `engine::player_combat_speed()` for the
  fight) is not taken: it would price equipment speed the trait already
  counts. TERROR alone at `trait_speed_timed` 0 (+5 in the trait, +10 here)
  is still modelled 125 against the engine's 120.
