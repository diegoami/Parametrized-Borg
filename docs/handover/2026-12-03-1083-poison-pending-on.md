## 2026-12-03: `escape_phase_lost_poison_pending` ships 1 (#1083)

P8. The owner, 2026-12-03, after borg-zoo run 47159371704: "Turn on
escape_phase_lost_poison_pending 1 in borg-reborn-rs first, if it does not
hurt it is ok for me".

## Done

- `harness/pborg.yaml`: `borg_param_escape_phase_lost_poison_pending: 1`.
  It was 0 since PR #1107 (2026-11-26, before RULES 28).
- `borg-core/src/params.rs`: the compiled default is now 1, as
  `test_borg_file_config` requires. The legacy value stays 0.
- `docs/CALIBRATION.md`: its row shows 1.
- `harness/reference/smoke-borg-rs` is unchanged:
  `scripts/rerecord-smoke-borg-rs.sh` (rustc 1.100.1) plays all 4 smoke games
  identical to it.

## Evidence

- **The cause** (borg-zoo#756, Cemetery PR diegoami/borg-cemetery#214).
  Druid 1200584787 of run 47122368367, on 6bac5b6f, died poisoned among
  white worm masses. It carried 12 Phase Door scrolls. With pending poison
  ignored, the Phase rule allowed Phase Door only at HP 3.
- **The replay.** Replayed with the setting at 1, the game is unchanged
  until turn 75,769. Then the Druid reads Phase Door at HP 21 (fight HP 2
  once the poison is counted), climbs out at turn 76,084 and is alive at
  100,000 turns.
- **The zoo screen**, run 47159371704 on 6bac5b6f: classes-1800 starts
  1-90, 100,000 turns, normal world and breeders-x8, breeder policies 3, 4
  and 5.
  - With the setting at 1, 539 of 540 games play key for key as at 0
    (270/270 in the normal world, 269/270 in x8).
  - The one game that differs ends the same way.
  - So no harm is seen, and the setting acts rarely at this game length.

## Not checked

- No normal-world tier beyond 90 starts with the setting at 1.
- The `poison-x8` world, where it would act more often, was not run.

## Left

- A medium tier, or a `poison-x8` screen, would show whether the setting
  helps when it acts. That is for the owner to ask the zoo.
