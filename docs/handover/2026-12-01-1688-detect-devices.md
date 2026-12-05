# 2026-12-01: A detection device counts as one device (#1688)

The owner chose option 1 on #1688: a device requirement counts one charged
device, not charges. Based on `track-p` at `9f319641`.

## Done

- `town_device_detect_devices` (shipped 1 in `harness/pborg.yaml` and, since
  `track-p`'s #1700, compiled 1; the earlier play, 0, is in
  `harness/pborg-legacy-defaults.yaml`;
  RULES 28). The detection device row (`DEV_DETECT`) asks for one charged
  device. Each copy with a charge supplies one device to it, whatever its
  charges.
  - The charges stay on the shared detection curves (`MONSTERS`, `MAP`).
  - A staff below its average charges is still a recharge target, so the town
    refills it by Recharging or buys a charged one.
- `Model::discard_copies` has a new arm for detection devices. A wand, staff or
  rod that feeds `DEV_DETECT` keeps the first copy of its kind. The copies past
  it are candidates, priced like any other spare (their charges on the shared
  curves, and the row's requirement tail past its one device). So the
  town planner's speed group, the arrival unload and the slowed dungeon drop
  (single and group cuts) can all shed a second Staff of Detect Evil.
- Unit test `a_second_detection_device_is_a_spare`.
- `docs/CALIBRATION.md` has a new section with the replays.

## Found

- On the #1677 Mage's first visit with the switch on, the second staff is in
  the planner's speed pool: loss 15,518 for 5 lb, at Slow (-1). No group pays at
  that load, so it is kept. It is priced now, not protected.
- With the three #1681 switches off (the heavier load the issue was found at),
  the town sells one staff at turn 2,716,650 and keeps the other.
- In both Mage arms at the shipped settings, a Recharging backfire destroys one
  staff at turn 2,721,231, so the shipped replay plays identical keys.
- The Priest carries no detection device, so its keys are identical.
- No replay died. The trials are in borg-cemetery
  (`studies/device-count-1688-1694`, borg-cemetery#202).

## Review of #1692 (Codex, at `d0d5e610`)

- P2, charges: a device row counted one device per copy whenever the stack had
  a charge, so withdrawing one of two staves sharing one charge got the whole
  requirement while the engine moves `1 * 1 / 2 = 0` charges. Fixed: the
  `DEVICE_STACK` marker and `stack_units` give the device rows the engine's
  split (`obj-util.c:distribute_charges`), in `Model::units`, the held totals and
  `discard_copies`' target check.
- P2, rods: a fully cooling rod filled the requirement from its forecast. Fixed:
  the requirement counts the rods ready now (`charging_rods`,
  `obj-util.c:number_charging`); a moved part takes the charging ones first. The
  forecast stays on the shared curves.
- P3: the replays are retained in borg-cemetery (#202) and CALIBRATION.md links
  them instead of keeping the tables.
- Test `a_device_requirement_takes_the_engine_split`. The replays at `3e39f045`
  play as before the fix.

## Review of #1692 (GLM, at `0b7ffde8`)

P3 findings only, all addressed: the spare arm reads the whole stack, so a
pooled stack whose one copy holds no charge is a candidate (a copy leaving it
takes none); the wording says a spare is also worth the row's requirement tail
(`town_requirement_tail_percent`), not only its charges on the shared curves;
the engine citations give their lines (obj-util.c:960-1014, 1020-1039); the PR
body describes the head; the merge of `track-p` carries a citation refresh
(citation numbers only).

## Left, and for the owner

- Not measured (RULES 14). The zoo's carry measurement (#1666) could run with it.
- The attack, escape and control rows have the same shape and are unchanged:
  `town_device_attack` 10 charges, `town_device_escape` 5,
  `town_device_control` 5. Each counts charges as its target, each copy
  supplies its charges, and `discard_copies` has no device arm for them. So a
  second Wand of Magic Missile or Staff of Slow Monsters that holds part of the
  target is never a candidate. The escape staff is also kept out of group cuts
  by `Model::group_keeps` (`TELEPORT`). Whether to count devices on these rows
  too is the owner's call.
- #1683 (Potions of Speed at the Home) was investigated in the same session. No
  Home path disposes of them; findings are on the issue.
