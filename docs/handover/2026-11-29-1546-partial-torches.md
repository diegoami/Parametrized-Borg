## 2026-11-29: Partial torches burn first (#1546)

A Dwarf Blackguard swapped the plain Wooden Torch it was burning (4,028 turns)
for a Wooden Torch of Brightness (5,000 turns, `<+1>`) on DL2 and kept the
displaced torch in the pack, beside three other partly burnt torches and four
full ones (Cemetery PR #180). The owner chose to burn the shorter torches
rather than drop them, and to light the partly used ones before a full torch,
the Brightness one included (in this session).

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

A cursed worn torch, or one with a curse rune, can still be replaced; an empty
light slot always gets a torch; a brighter lantern or a permanent light is
worn as before (#1263). No torch is dropped.

### What was found

Torches are not in the ranked gear plan (`ranked_slot` ranks only `NO_FUEL`
lights), so the two wear routines above are the only paths that swap one in.
A first draft dropped the partial torches past the light goal; the owner
preferred burning them, and it was withdrawn before any commit.

### How it was checked

Unit tests in `borg_light::partial_torch_tests` on the recorded pack: the
burning torch is not swapped for the brighter one (nor a burning Brightness
torch for a plain one); the partial torches are lit 3,116, 3,764, 4,177 and
only then the Brightness torch, in either pack order; with the switch off the
Brightness torch comes first as before; full torches wait while a partial one
is carried; cursed, exhausted and curse-rune cases; a Lantern of Brightness
still beats a partial torch. CI's `cargo` commands and
`check-param-citations.py --fix` (one citation's line moved). The smoke suite
at the shipped settings: see the PR.

Not checked: a game that reaches the case (the Cemetery save was not
reloaded), and the zoo.

### What is left / for the owner

- The radius the Brightness torch would add is given up while partial torches
  remain (about 11,000 turns in the recorded pack). Whether that costs
  anything is a zoo question.
- A floor torch is still walked to and picked up whatever the carried fuel;
  `skip_floor_lantern` (#1413) has no torch counterpart. Not filed: no case
  shows it costing anything yet.
