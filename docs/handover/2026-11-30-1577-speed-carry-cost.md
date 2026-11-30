## 2026-11-30: The weight a kit carries is priced by the speed it costs (#1577)

**Asked.** The owner's revised policy (#1577): remove PBorg's hard weight limit
on purchases and carried equipment; value carried weight by its effect on the
Borg's durable speed, each point of slowness dearer than the one before; use
the same cost to buy, withdraw from the Home, keep, store or discard; reward an
unload by the reduction in that cost, counted once, scoring items together when
only together they cross a speed band. The owner's answers to the analysis
(issue comment of 2026-11-30): the curve reads absolute durable speed; the
placeholders are a point worth 10 percent of the trip weight at or above speed
110, twice the point above it for each point below 110; the departure weight
buffer (`town_departure_free_weight`) is discarded; it ships on; one PR. The
owner also had this session take over #1561 (#1556), and #1577 is built on its
head (`e6ea7189`), because both change the dispositions and the step.

**Found.** The engine (`player-calcs.c:2222-2229`) takes a speed point only for
each full `BI_CARRY / 10` past `BI_CARRY / 2`, so the first point goes at
`0.6 x BI_CARRY`. The allowance (`BI_CARRY / 2 - BI_WEIGHT`) refused weight that
cost nothing: at `BI_CARRY` 1200, 12 lb. The #1573 Mage (Colannon +2, observed
Fast +1, 12.4 lb past the allowance) is consistent with `BI_CARRY <= 1240`, one
point lost; the save's Strength is not in the extract, so that is an inference.
`BI_SPEED` includes timed haste, slowness and terror, the gorged -10 and the bat
form, so durable speed has to be read without them. A try-on's value was the
`borg_power` difference, which already charged the ware's weight (through
`BI_SPEED` and the explicit encumbrance penalty); pricing the load again would
have counted it twice. The hard limit sat in eleven places: the step's limits,
the solver's weight repair, both shared-group builders, the dispositions'
overweight and excess triggers, the Home withdrawals, `make_way`'s weight room,
`shopping_weight_capacity` (with its callers: the executor, the Home upgrade
take, spare gear, the gate reserve, the shadow caps), the live selector's
weight room, the arrival unload and departure trim, the supply-surplus drop and
the quiver trims.

**Done.** One switch, `town_carry_speed_cost` (compiled 0, shipped 1, RULES 28),
and its three curve settings (`_percent` 10, `_growth` 200, `_pivot` 110):

- `borg_town_carry.rs` (new, ours): the engine's `slowness`, `weight_to_band`,
  `temporary_speed`, `unloaded_speed`; `Carry` (the curve and the kit's
  unloaded speed; `marginal`, `cost`, `load`, `delta`); `Load` (a basket's cost,
  with what try-ons put on); `Kit` (the dispositions' rewards, `cuts`,
  `best_cut`); `live`, `slowed`, `trim_shortfall`; and the `durable` scope.
- The try-on (`borg_town_shadow::try_on`) measures power on the durable kit
  without the load (`borg_trait`, `borg_power`, `borg_formulas` skip the
  encumbrance, and `borg_trait` the temporary speed, inside the scope) and
  records each ware's speed and weight-limit change (`TryOn::speed`, `carry`).
- The step: no weight limit; `solve_load` subtracts the whole basket's load
  from its value (improving the cash solution and an empty basket by
  single-group changes, keeping the better); the group options carry no linear
  weight charge, and a chain extends by gain less its own load.
- The dispositions: a stack's copies are stored, sold or dropped when the speed
  they regain beats what they lose (`speed_loss`: keep value less what they
  are still worth at the Home), only the copies the band needs; then
  `speed_group` sheds stacks together for a band none crosses alone; Home
  withdrawals pay the speed they cost.
- The live layer: no weight limit in the execution checks or the live
  selector; the arrival unload lightens while the load costs speed and a supply
  drop must regain a point for more than it loses; trims shed what regains the
  next point; a Home spare only while it costs no point; `departure_room()`
  keeps no weight; a departure note `# Town departure load: N speed lost to
  weight (durable speed T unloaded)`, only while the load costs speed.
- The plan record: an optional `carry` row and six-field try-ons while the
  policy is on; a record without them replays as before.
- The options' linear weight charge (`burden`'s weight term: `town_w_space`
  per pound of the allowance) goes too, with the switch on: the owner's policy
  values carried weight by its effect on speed alone. So purchases change even
  far from a band (the smoke Mage, 228 tenths under the old allowance and no
  point lost, bought 3 Phase Door, not 4, and 11 flasks of oil, not 16). The
  slot term stays.

**Checked.** CI's commands: `cargo fmt --check -p borg-reborn-rs`, `cargo clippy
--workspace --all-targets -- -D warnings`, `cargo test --workspace --exclude
borg-core`, `cargo test --release -p borg-core`;
`scripts/check-param-citations.py`. New tests: the engine's penalty bounds, the
unloaded speed without haste, the rising marginal cost, speed and Strength
changing the price, a basket's try-on deltas, a record round trip; in the
planner, the old allowance alone moving nothing, a removal winning only over a
lesser loss and taking only the copies the band needs, two stacks going only
together, withdrawals and purchases paying for the speed they cost (a valuable
supply wins, a low-value ware loses), and a Strength try-on turning a refused
purchase into a bought one. The smoke suite: see the PR.

**Not checked.** No native case for the live layer with the switch on (the
compiled default is 0, so unit tests run the live functions with it off): the
executor, arrival unload, departure note and trims were checked by inspection
and by the smoke suite only. No zoo measurement: the PR claims no improvement
(RULES 14), and the curve's values are placeholders.

**Left.** For the owner: the curve's values (a zoo comparison of the switch, and
of the percent). The Home spare-gear rule (a spare only while it costs no
point) is a simple rule, not the planner's value comparison; `borg_spare_gear`'s
lighter-is-better ranking still reads the allowance (a ranking, not a veto).
The dungeon is unchanged (`borg_junk`'s slowed drop, `borg_power`'s
encumbrance for wear decisions), as is #1573's spare-equipment rule.

**Review of 6f0ab72b5** (owner-supplied, relayed on PR #1583, comment
7266171678; one P1 and four P2), fixed here:

- P1, a grouped unload dropped copies a floor kept: with one Home slot and two
  stacks no shop buys, each with a copy reserved, `speed_group` stored one copy
  of the first and dropped one of the second, which the executor drops whole.
  The group now checks the quantity legal for the destination chosen: a drop
  of a stack that is not fuel and has no buyer only of the whole stack, and
  never of a part past a floor (`SpeedCandidate::drops_whole`); the single
  stack's speed cut is kept rather than dropped split. Test:
  `a_group_never_drops_past_a_floor` (it fails on the old rule).
- P2, Home gear bypassed the speed price, and the gear organizer refused any
  piece that cost a point before weighing it worn: both now compare the
  durable gain of wearing it (the power need's value) with the carry cost of
  the kit wearing it, its own speed and Strength change included
  (`borg_town_carry::worn_effect`, `Kit::worn_added`; the kit row's `wear`,
  recorded with the carry row). With the carry cost the kit's powers are
  measured on the durable kit (`durable_scope` in `kit_of`), as try-ons are.
  Test: `a_home_upgrade_pays_for_the_speed_it_costs` (it fails on the old
  rule).
- P2, the live selector could carry out half of a speed group: the step
  reports the group (`StepOutput::speed_group`); the live adapter keeps all of
  it or none, when a member is barred or the visit's Home moves cannot carry
  its stores. The next solve prices what is left. Checked by inspection (the
  adapter needs the engine); the test above checks the group is reported.
- P2, a quiver trim could drop ammunition without regaining speed: with the
  carry cost a stack dropped for weight must regain a point with its whole
  weight for more than its ammunition loses (`carry_trim_pays`); one dropped
  for a pack slot stands on that. By inspection (live only).
- P2, several Strength items summed their weight-limit gains: try-ons now
  record the Strength modifier, the carry row the current Strength and its
  modifiers, and the limit is the stat's through `borg_trait::carry_limit`
  (`modify_stat_value`, then the table). Test:
  `strength_items_combine_through_the_stat` (18/40 with two +1: 3000, not
  3200).

**Re-review of 04179fce** (owner-supplied, relayed on PR #1583, comment
7266551696; the whole-stack drop and Strength fixes accepted; four P2), fixed
here:

- Arrival could still carry out half a speed group: its own filter (no
  protected supply shed) runs on a copy of the plan after the group check. The
  group is checked whole again after that filter. By inspection (live only).
- A cancelled group still subsidized purchases: the solver had priced the
  purchases on the weight the group would free. When the live adapter cancels
  a group, it solves again with the group off (`Storing::no_speed_group`, not
  recorded) and chooses from that plan; the live filters are one function
  (`borg_town_shadow::live_choice`), run on both. Test: the two-stack group
  with `no_speed_group` keeps both and frees no weight. The re-solve itself is
  live only (by inspection).
- A quiver trim for a slot could free no slot: it now stands on the slot only
  if the stack releases one (`borg_junk::quiver_frees_slot`, the engine's
  rounded quiver units); otherwise it must regain a speed point for more than
  its ammunition loses. Test: `quiver_slot_tests`.
- Home rings were priced on one finger: the organizer prices a Home ring on
  each finger it can go on (an empty one included) and offers it when one
  pays. By inspection (the organizer needs the engine).

**Second re-review of c568459d** (owner-supplied, relayed on PR #1583, comment
7266839926; three P2), fixed here:

- Grouped deposits budgeted one Home move a stack, but the executor moved one
  copy a move: every move made for speed (a speed cut or a group member,
  `StepOutput::speed_moves`) now carries its planned copies in one command
  (`finish` in `borg_town_shadow`), so a stack is one move, as budgeted.
- A barred move still subsidized purchases (any barred deposit, not only a
  cancelled group): with the carry cost the live adapter takes the stacks the
  visit bars out of the kit (their weight and slots still count, as an active
  swap's) and solves again, until the plan's moves are ones the visit can make;
  the action comes from that plan (`plan_kit`, `plan_out`). This replaces
  `Storing::no_speed_group`. Test: the group's stacks are speed moves, and one
  stack left alone regains nothing and stays. The re-solve is live only (by
  inspection).
- A Home ring could pass on a finger it cannot go on: only the fingers
  `borg_item_wear::allows_ranked_wear` allows are priced. By inspection.

**Third re-review of d3a4a936** (owner-supplied, relayed on PR #1583, comment
7267526638; two P2), fixed here:

- The group preflight checked one copy, not the planned deposit: each member's
  whole planned move (its copies, in one command) is now checked before the
  first is made, a deposit against the Home's native capacity and the visit's
  Home budget (`store_accepts_quantity`, `deposit_fits`), a sale against the
  shop's refusals and capacity; any that fails cancels the group (and the
  re-solve prices without it). By inspection (live only).
- A Home ring could still qualify on the wrong finger: the engine fills an
  empty finger before it lets an occupied one be replaced, so the price is
  read on an empty finger when there is one, else on the fingers the ring can
  replace. By inspection (the organizer needs the engine).

**Re-review of d3a4a936** (owner-supplied, relayed on PR #1583, comment
7267694278; its second and third findings were already fixed in ffc3eea6):

- P2, the re-solve dropped retained stock from per-kind counts: leaving a
  barred row out of the kit kept its weight and slot but not its copies, so
  `home_stock` and the supply tallies no longer saw them and the retry could
  buy another. The re-solve now keeps the full kit and pins the barred rows
  (`KitItem::pinned`, live only, not recorded): every disposition path (the
  store, sell and drop loop, the Home prunes and replacements, the Home
  withdrawals and sales, `make_way`) leaves a pinned row where it is. Test:
  `a_pinned_row_still_counts_and_never_moves` (left out, the kind's purchase
  comes back; pinned, it does not, and a row the plan would shed stays).

**Re-review of 3a64d082** (owner-supplied, relayed on PR #1583, comment
7268063071; one P2), fixed here:

- The group preflight counted one destination's room twice: each move was
  checked alone against the same snapshot. The destinations are now checked
  across the whole group (store.c:store_check_num: a free stock slot takes a
  new stack, a full stock only a merge): the Home's deposits that would open
  a stack must fit its free slots (`store_inven_max` less its stacks), and,
  since a shop's stock size is not read, a group sells at most one stack to
  each shop. A group that fails is cancelled before its first move and the
  re-solve prices without it. By inspection (live only).
