## 2026-11-30: Home supplies are not withdrawn to be sold for nothing (#1654)

Found by borg-zoo#886 (a level-37 Gnome Mage, save `371853485d51…bb0375ba`,
borg-cemetery `characters/saves/`).

## Found

- Reproduced at `track-p` `7eb46e51` from the save (`harness/run.sh OUT 1 4 1
  10843154 exact,menu,keep-load-rng -- -load SAVE`, default core,
  `BORG_TOWN_PLAN_RECORD=<file>`): the same four withdraw-and-sell pairs at
  the same turns as the issue (10,842,508 to 10,843,069).
- Two rules, one after the other, both in `borg_town_utility.rs`:
  - `prune_home` (#1048): with 6 carried and `town_home_stack_limit` 2, the
    third and fourth Home stacks were surplus and were sold;
  - `prune_low_priority_home` (#1241): the last two Phase Door stacks are
    `Role::Renewable`, and a replaceable stack the pack covers "does not
    justify a Home slot", so they were sold as well.
- Every sale had `proceeds` 0 (`birth_no_selling`), and the plan record's
  `limits` show 2, 3, 7 and 8 free Home slots at the four Phase Door
  withdrawals: no disposal was needed for room.

## Done

- `town_home_keep_unpaid` (shipped 1, RULES 28; default 0 = the earlier
  play), carried in `Storing::keep_unpaid` and in bit 3 of the plan record's
  `storing` row so a replay solves as the visit did. With it, a Home stack
  of those two rules leaves only when the sale pays gold or the Home has no
  free slot (counting slots this solve already frees); a part of a stack,
  which frees no slot, only when it pays.
- Left as before: `home_unwanted` kinds (`town_home_reject_unwanted`),
  `Role::Reject` and `Role::Overflow` (the #1435 slot budget).
- Unit test `an_unpaid_home_disposal_waits_until_the_home_needs_the_slot`
  (the recorded shape: 6 carried, four Home stacks of 40, limit 2; off sells,
  on keeps, a full Home frees one slot only, a paid sale and Reject stock are
  unchanged); the `storing` round trip test covers bit 3.
- The save replayed at the change: no Phase Door leaves the Home and none is
  sold. Smoke on the default core is identical to `smoke-borg-rs` (4/4), so no
  re-record.

## Left, and for the owner

- After the fix, the same save still sells at 0 gold, at Home with free
  slots: Boldness and Neutralize Poison (known unwanted, `Role::Reject`) and
  Heroism (`Role::Overflow`, outside the supply group budget). These are
  owner rules (#1049, #1435). Should Overflow supplies also wait for a full
  Home under `birth_no_selling`? Not changed here.
- In the replay, the time the Home disposals used to take now reaches the
  Shovel buy-and-drop loop of #1655 (7 Shovels for 462 gold, dropped as
  surplus, bought again until the turn cap). That loop is already filed as
  #1655 and is not changed here.
- The issue also asked whether the Borg takes Phase Door from Home to top up
  the 6 carried. In this replay it does not: the plan does not ask for more
  (#1606: Phase Door is valued, not required).
- No Cemetery case and no native fixture: the evidence is the local replay
  above and the unit test. Not measured by the zoo (RULES 14).
