## 2026-11-30: the full-pack cleanup no longer drinks the healing reserve (#1593)

The owner asked for the fix to #1593: the CL26 Elf Ranger `Borg261130030010`
went down to DL1 and back to town 27 times at 1 of 2 healing potions
(borg-cemetery PR 188 holds the save, settings and traces).

**Found.** A replay of the cemetery save (`BORG_CORE=borg-rs`, fresh Borg
memory) reproduces the event on `track-p` `588bb2e1` at the incident's turn,
4,743,727, and again at 4,746,248. With logging on the full-pack scan
(`borg_drop_hole`) the pack held 20 stacks and only the two Potions of Cure
Light Wounds reached the power-ranked scan:

- Fourteen stacks (3 mushrooms, Restore Mana, True Seeing, Identify Rune,
  Rod of Fire Bolts, Rod of Curing, Rods of Light and of Illumination, Wands
  of Hold Monster and Scare Monster, Ring of Lightning, Shovel) were skipped
  by `borg_town_home::keep_in_dungeon`: dungeon cleanup leaves one useful
  spare of a kind for town. It is skipped in the second ("desperate") pass,
  which never ran, because the first pass had a candidate.
- Five (ration, Phase Door, Remove Hunger, Rod of Recall, Staves of Cure Light
  Wounds) by the exploration reserve guard (`keeps_exploration_supply`); one
  by the spell-book skip.
- The potions passed: the guard measures the healing reserve in HP, and the
  two Staves of Cure Light Wounds cover it. The restock rule counts potions
  (`restock_healing_min_potions` 2). Two measures of one reserve.

Then `borg_consume` drinks one potion. Quaffing one of a stack of two leaves
the slot occupied, so the pack is as full as before; the restock rule sees
1 of 2 and walks to the stairs. In town the Borg sells and stores other
stacks (that is what frees room), buys one potion back, and leaves with one
free slot (`Town departure room: slots 1 free (keep 2)`); one kill and one
shot later the pack is full again.

The same scan scored the whole stack as removed while `borg_consume` drinks
one copy. With larger stacks that is a drain: the #1561 head (7 potions) and
the #1583 head (35, bought in one visit once the weight limit is gone) drank
them one per decision (7 and 52 quaffs in 49,000 game turns). Neither PR
changes the choice.

**Done.** Two switches, shipped on (RULES 28), both 0 = the earlier play:

- `junk_keep_restock_potions` (`borg_junk.rs`, `borg_healing_restock.rs`):
  `borg_drop_hole` and `borg_drop_slow` skip a healing potion stack when
  taking it out would leave fewer than `restock_healing_min_potions` (in both
  passes), and `borg_consume` does not drink a healing potion that is one of
  several or that the minimum counts on (the stack stays, so the cleanup
  would run again). With the potions skipped the first pass finds nothing,
  the second ranks every other stack by power and value, `keep_in_dungeon`
  stacks included, and a full pack gives up the least valuable.
- `restock_healing_repeat_turns` 5000 (`borg_healing_restock.rs`): a return
  for a short reserve (not an empty one) that starts within 5000 game turns of
  the previous return, with no new maximum depth, is held like a failed visit
  and noted `# Restock loop`. The cycle of #1593 came round every 1500 to
  2500 game turns. A depletion (0 potions) always returns.

Unit tests (`borg_healing_restock::tests`): the minimum, the last-copy and
stack rules, the loop test on the cycle's own turns.

**Checked.** Replay of the cemetery save to turn 4,850,000 on this branch, same
settings, one switch changed (counts: potion quaffs by the full-pack cleanup,
returns to town for healing):

| | cleanup quaffs | healing returns |
|---|---|---|
| both off | 12 | 2 |
| both on | 0 | 2 (a tengu fight used the potions, 13,000 game turns apart) |
| hold only | 35 (down to 0) | 2, one held and noted once |

With both on the Borg drops a Wand of Scare Monster, the Shovel, a Flask of
oil, a Rod of Curing and the Ring of Lightning, and reaches DL8. CI's cargo
commands, the parameter citations and the smoke suite (see the PR).

**Not checked.**
- No native case. The issue asks for a regression that crosses the
  town-to-dungeon transition with a full pack. I tried a build-file fixture
  at DL1 (Warrior and Ranger kits) and could not make the first pass keep
  every stack but the potions: which stacks `keep_in_dungeon` holds depends
  on the class and the Home, and the Borg uses or drops the fillers. The
  evidence is the replay above, which anyone can rerun from the cemetery's
  command. A native case is the open item.
- No zoo measurement (RULES 14): no improvement is claimed. The 5000-turn
  window is a guess from one incident.
- `scripts/borg-core-vendor.py check` reports `src/borg_fight_perm.rs` as
  differing from borg-rs at the pin; it does so on an unmodified `track-p`
  too, so it is not from this change.

**Seen, not changed.**
- The cleanup also scrolls past `Scrolls of Word of Recall` (4,771,172 on
  both builds): Recall is a fundamental supply by the owner's rule on #1556.
  Whether the Rod of Recall covers it was not checked.
- `borg_consume` still drinks one potion of any non-healing stack to destroy
  it (7 Restore Mana, one per decision); the drink at least has a use.
- The town leaves with fewer free slots than its own target (1 of 2 kept); a
  pickup or one quiver change refills it.

**For the owner.** Whether to hold the loop at the first repeat (as shipped) or
the second, and whether 5000 game turns is the window.

## 2026-11-30 (later): taken over with #1597 and a #1583 follow-up

The owner moved #1596 into the session that wrote #1577 and #1583 ("in this
session we do both 1596 and 1597"), after #1583 merged. That session can push
only to `claude/admiring-fermat-p9tl3h`, so #1596's commit `7cf407d2` is merged
into that branch, and one PR closes #1593 and #1597.

**CI of #1596.** `engine-reborn` failed in `test_short_reserve_returns_while_one_potion_remains`:
the repeat window started when a return started, so a walk cancelled in the
dungeon (the reserve came back), or a visit that could not buy, counted as a
trip and held the next return. The window now starts when a visit restocks
(the phase turns from shopping to stocked, `observe_dungeon`). All of CI's
fixtures pass locally on the test-feature build.

**#1597** (owner: "apply the same logic of removing duplicates and leave
staples"). `keep_in_dungeon` held fourteen stacks in this case. With
`junk_release_covered_reserves` (shipped 1), `released_reserves` takes them,
least valuable first. It releases one when every capability it supplies is
supplied by another occupied pack stack that can act now and is not itself
released (#1556's `Model::covers`). So one cover always stays. The cleanups
then weigh a released stack like any other. Never released:
- artifacts;
- unknown or uninspected stacks;
- books;
- exploration reserves;
- protected trip supplies;
- a stack supplying a short fundamental row.

Unit test: `a_covered_reserve_is_released_and_its_last_cover_stays`.

**#1583 follow-up** (owner's re-review at `30956b57`). The speed group's Home
simulation now carries a merged deposit's inscription onto the Home stack
(`obj-pile.c:592`), so a second deposit inscribed otherwise needs a stack.
Test: `a_merged_deposit_carries_its_inscription_to_the_home_stack`.

**Replay.** The cemetery save (PR 188), on this branch, to turn 4,850,000, the
incident's settings with only the three switches changed. A cleanup quaff is a
Cure Light Wounds quaff right after the full-pack cleanup's
`# Junking … (full)` note.

| | cleanup quaffs | other CLW quaffs | healing returns | loop holds |
|---|---|---|---|---|
| all three off | 15 | 0 | 2 | 0 |
| #1596's two on | 0 | 10 (fights) | 2 | 0 |
| all three on (shipped) | 0 | 0 | 0 | 0 |

- **All three on.**
  - The Staves of Cure Light Wounds are sold in town.
  - The single surplus Cure Light Wounds drops (5) come from the surplus routine, at 9 or more potions carried.
  - No Word of Recall scroll is dropped. All off drops two.
- **No game dies.** The games diverge, so their depths at the end are not compared.
- **Smoke** is 4/4 identical to `smoke-borg-rs` (no re-record).
- **CI's cargo commands** pass (1255 borg-core tests).

**Not checked.**
- Still no native case for #1593 or #1597. The replay is the evidence.
- No zoo measurement.
