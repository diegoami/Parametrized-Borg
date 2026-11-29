## 2026-11-29: Partial torches burn first (#1546)

A Dwarf Blackguard swapped the plain Wooden Torch it was burning (4,028 turns)
for a Wooden Torch of Brightness (5,000 turns, `<+1>`) on DL2 and kept the
displaced torch in the pack, beside three other partly burnt torches and four
full ones (Cemetery PR #180). The owner chose to burn the shorter torches
rather than drop them, and to light the partly used ones before a full torch,
the Brightness one included (in this session). The owner then asked for a
second switch, shipped on as well: drop the plain partly used torches while a
better light is worn.

### What was done

`light_burn_partial_torches` (code default 0, shipped 1 in `harness/pborg.yaml`):

- `borg_light::torch_waits`: no torch, brighter or not, replaces a clean torch
  still burning in the light slot, and a full torch waits while a partly burnt
  clean torch is carried. `borg_wear_stuff` and the best-equipment plan
  (`borg_best_stuff`) both skip such a candidate, so the plan does not keep
  proposing a wear the step routine refuses.
- `best_light`: when a torch is the light to wear, the shortest partly burnt
  clean torch (below `fuel_torch`, obj-make.c:860) goes before a full torch of
  any brightness. The light maintenance, the light restore and the cursed-light
  replacement read it.

`light_drop_partial_torches` (code default 0, shipped 1):
`borg_light::partial_torch_drop_slot` names a plain partly used torch (clean,
known, no artifact, ego or inscription, below `fuel_torch`), the shortest
first, while the worn light is better (clean, lit, not running out, and
brighter, or a lantern or a permanent light at least as bright) and the light
left still meets the light goal (`fuel_goal`). The dungeon drops it in
`borg_drop_inferior_spare`, beside the empty lantern shell and under the same
safe-drop check; the town releases it through `surplus_light`, sold first.

A cursed worn torch, or one with a curse rune, can still be replaced; an empty
light slot always gets a torch; a brighter lantern or a permanent light is
worn as before; a lantern without oil keeps its backup torches (#1263).

The light choosers (`best_light` and its callers) now take the new-torch fuel
from the caller: `item_val.fuel_torch` and `fuel_lamp` are read once from
`z_info` at start-up. Reading `z_info` inside them made the borg-core unit
tests, which link without the engine, fail to link (`undefined symbol:
z_info`) once a test reached the path.

### What was found

Torches are not in the ranked gear plan (`ranked_slot` ranks only `NO_FUEL`
lights), so the two wear routines above are the only paths that swap one in.
With both switches on, the burn switch keeps a burning torch in place, so the
drop applies once a lantern, a permanent light or a brighter torch is worn
(for example the recorded Blackguard, which already wore the Brightness torch:
its 3,116 and 3,764 torches go, the 4,028 and 4,177 stay for the 30,000-turn
goal).

### How it was checked

Unit tests in `borg_light::partial_torch_tests` on the recorded pack: the
burning torch is not swapped for the brighter one (nor a burning Brightness
torch for a plain one); the partial torches are lit 3,116, 3,764, 4,177 and
only then the Brightness torch, in either pack order; with the switch off the
Brightness torch comes first as before; full torches wait while a partial one
is carried; cursed, exhausted and curse-rune cases; a Lantern of Brightness
still beats a partial torch. `borg_light::partial_torch_drop_tests`: the
recorded pack under the Brightness torch (shortest first, down to the goal, in
either order); a permanent light, a fuelled lantern with oil and a Lantern of
Brightness drop, a lantern without oil does not; a plain worn torch keeps its
partial torches; full, ego, artifact, unknown, unaware, cursed and inscribed
torches stay; a cursed, empty or nearly burnt worn light is not better. CI's
`cargo` commands, `check-param-citations.py --fix` (citation lines moved in
`params.rs` and `docs/CALIBRATION.md`), and `borg-core-vendor.py check`.

Smoke at the shipped settings: 3/4 games identical to `smoke-borg-rs`; with
the switch at 0, 4/4. The Warrior (`smoke-warrior-1`) is the #1546 case: at
game turn 7,200 the old reference swapped its burning torch (4,791 turns) for
a picked-up `{??}` torch that turned out to be a Wooden Torch of Brightness;
now it keeps burning its torch and plays on to the turn cap, alive (CL4, DL1).
`smoke-borg-rs` is re-recorded in this PR (`scripts/rerecord-smoke-borg-rs.sh`).
With the drop switch on as well, smoke is 4/4 identical to that reference: no
smoke game wears a better light while it carries a partial torch.

Not checked: a game that reaches the case (the Cemetery save was not
reloaded), and the zoo.

### What is left / for the owner

- The radius the Brightness torch would add is given up while partial torches
  remain (about 11,000 turns in the recorded pack). Whether that costs
  anything is a zoo question.
- A torch with unknown runes (`{??}`) is no longer tried on while a torch
  burns, so its runes are learned only once it is lit in turn (the smoke
  Warrior's Brightness torch). The owner decides whether an unknown torch
  should still be worn to learn it.
- A floor torch is still walked to and picked up whatever the carried fuel;
  `skip_floor_lantern` (#1413) has no torch counterpart. Not filed: no case
  shows it costing anything yet.
