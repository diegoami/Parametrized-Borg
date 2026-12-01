# 2026-12-01: A detection device counts as one device (#1688)

The owner chose option 1 on #1688: a device requirement counts one charged
device, not charges. Based on `track-p` at `9f319641`.

## Done

- `town_device_detect_devices` (compiled 0, shipped 1 in `harness/pborg.yaml`,
  RULES 28). The detection device row (`DEV_DETECT`) asks for one charged
  device. Each copy with a charge supplies one device to it, whatever its
  charges.
  - The charges stay on the shared detection curves (`MONSTERS`, `MAP`).
  - A staff below its average charges is still a recharge target, so the town
    refills it by Recharging or buys a charged one.
- `Model::discard_copies` has a new arm for detection devices. A wand, staff or
  rod that feeds `DEV_DETECT` keeps the first copy of its kind. The copies past
  it are candidates, priced on the shared curves like any other spare. So the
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
- No replay died. These trials are not in borg-cemetery.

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
