# 2026-12-02: A device stack's reserve floor follows the engine's split (#1718)

Follow-up to #1692 and #1695, from their post-merge review (owner, P2). Based on
`track-p` at `ed809f47`.

## Found

- `Model::row_keep` sized a stack's reserve floor from one copy's units, and
  took the rest of the row's supply to be that times the stack. #1692's
  `DEVICE_STACK` split is not linear. For two Staves of Detect Evil sharing one
  charge, one copy supplies 0 devices, so `row_keep` returned 0 at once.
- The town dispositions read `reserve_keep` (`borg_town_utility.rs:842`). So the
  whole stack could be sold, stored or dropped, and the requirement with it.
- The same held for a partly charging rod stack, and for the attack, escape and
  control rows of #1695.

## Done

- On a device row (`DEV_ATTACK`..`DEV_CONTROL`) whose stack does not split
  linearly, `row_keep` keeps the fewest copies whose leaving ones, as
  `Model::units` splits them, take no more than the row can spare.
- Linear stacks and the light row's physical fuel keep the old formula; for a
  linear stack the search gives the same count.
- `device_stack` is `pub(crate)` for the disposition test.
- Tests:
  - `a_device_reserve_floor_takes_the_engine_split` (`reserve_keep`): pooled
    staves, a partly charging rod stack, a linear stack, and the attack row.
  - `a_pooled_device_stack_keeps_its_reserve_floor` (the town dispositions over
    the weight allowance). It fails on the old `row_keep`: the whole stack went.
- Native fixture `device-pooled` (`test-town-loadout`,
  `engine/tests/test_town_loadout.py`), from the re-reviews of #1692 and #1695
  (GLM, P3: no test drove the spare arm with a `DEVICE_STACK` stack). A pack
  with two Staves of Detect Evil sharing one charge, on the live model:
  `removable_copies` sheds exactly the empty staff, the leaving copy prices no
  device-row loss, and `reserve_keep` keeps one.
- No setting: it corrects #1692's split where the floor reads it, so it is on
  with `town_device_detect_devices` and `town_device_rows_devices`.

## Left, and for the owner

- The review's P3: the shared capability curves still spread a device stack's
  charges fractionally over its copies (older than #1692). Not changed here.
- The re-review of #1692 also found that `scripts/refresh-sources.py` watches
  only C Borg citations, not engine ones such as `obj-util.c:distribute_charges`:
  a tooling follow-up, its own issue.
- Not measured (RULES 14). This should land before the zoo's comparison runs
  (#1666).
