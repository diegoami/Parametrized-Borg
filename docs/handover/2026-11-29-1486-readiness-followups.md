## 2026-11-29: Town try-on keeps the teleport readiness; live tests for the third Critical potion; the Necromancer case (#1486)

Follow-up of #1438, #1450 and #1475 (owner: "work on those"). Four items; one
needed code.

### What was done

**1. The town try-on restores the teleport readiness.** `try_on`
(`borg_town_shadow.rs`) and the loadout proposal (`borg_town_loadout.rs`) run
hypothetical notices (a shop's ware worn in place of the worn item, an upgrade
in place of the worn one) and, at the end, put the real items back without a
notice of them, so the readiness the last hypothetical notice built stayed.
They now snapshot and restore `PreparedState::readiness` as the digger scoring
paths do (#1464). Native case `ready-activation-tryon` of `UsableEscapesTest`:
a worn Colannon (one ready use), `try_on` with a shop's plain Cloak in its
place; the readiness is unchanged. **Checked to fail without the restore**
(the assertion on the readiness fails with the restore line removed). The
loadout proposal has the same restore and no test of its own. The kit builder
(`kit_of`) needs nothing: each of its hypothetical notices is followed by a
notice of the real items; a native case with the restore removed there still
passed, which is how this was found.

**2. Live tests for the third Cure Critical Wounds potion**
(`engine/tests/test_town_arrival_unload.py`, a first town visit from a build
fixture, seed 105, a trip to DL10): with one Critical, four Cure Light and four
Cure Serious carried, the Borg buys Critical potions and leaves with at least
three (`test_the_third_critical_potion_is_bought_for_the_dl10_gate`); with the
Alchemist stripped of Cure Critical Wounds it buys none, leaves with one, and
notes `# Town: leaving with 1 of 3 Cure Critical Wounds for DL10; weaker cures
do not count` (`test_a_missing_third_critical_potion_is_noted_...`).

The purchase test is an outcome test, not proof that the floor drives the
purchase: in a live visit many rows reward Critical potions (the staples, the
prepared row and its tail, the requirement tails, the healing reserve and curve,
the Home reserves). With the floor off and all of those set to zero the Borg
still bought five, so no live control isolates the floor. The floor's own value
is proven in the planner model (`the_ccw_row_covers_the_departure_gate`: the
third copy is worth something with the floor and nothing without), which builds
its own requirement; the live planner's requirement is checked natively
(`CcwRowTest`: the Critical row of the model `resupply_model` builds has a demand
of three copies and a positive weight on a first DL10 trip, and is empty with
`town_ccw_gate_floor` 0 or a trip above the floor's start; it **fails when the
planner is made to ignore the floor**). The shortage note has a live control too:
with `town_ccw_gate_floor` 0 the same visit reports nothing.

**3. The CCW rows together** (read, `track-p` at `6fbb7e3d`). #1478 built on the
floor of #1438 and the two agree: the row's requirement is `max(town_prepared_ccw,
the floor)` copies, valued whether or not the Recall gate is paid; the early
floor (a trip above DL10, from `town_ccw_gate_floor_from_depth`) is a stocking
target, not a hard carry floor (`ccw_hard_cap`), and its shortage message says
so; copies past the target are the tail, which waits for the Recall gate
(`ccw_tail_percent`). One thing to know, not a defect: from DL5 the floor makes
a Borg buy up to three Critical (about 600 gold) before the staples that follow
them in value per gold, so a poor early Borg spends there first. That is the
owner's choice (#1433); a zoo measurement of it is in borg-zoo#839.

**4. The recorded Necromancer** (posted on #1438). The teleport rejections show
the count falling 2, 1, 0 as he used his scrolls; the frame at turn 4,574,397
shows no teleport item in the pack, with 97,455 gold. The Staff of Teleportation
appears by turn 4,607,631, and at turn 4,606,891 the first failing requirement
is Cure Critical, which the gate checks after teleports, so the staff counted
there. He was stuck for lack of supply, not because of a counting rule: no shop
sells a Scroll of Teleportation. The statement in #1438's handover that a poor
device user's staff counts 1 was wrong (corrected in #1458).

### What is left, and owner decisions

- A character with no teleport item and the floor at 1 is still stopped at DL10
  until it finds one or the Magic shop stocks a Staff of Teleportation.
  Options: count a Scroll of Deep Descent or Teleport Level as the DL10 escape,
  buy the staff from a lower purse (`town_device_escape_min_gold` is 3000, the
  staff about 2000 to 2700), or accept the stop. Not measured.
- The measurements are asked of the zoo in borg-zoo#845 (gates, staples and the
  three switches) and #839 (Recall curve, tails, the DL5 floor).
