## 2026-12-04: fast-fragile, run for the stairs when stair scum is on (#1745)

Branch `task/1745-fast-fragile-stairs` from `track-p` at `608b670a` (pushed as
`claude/gallant-hamilton-a5ntd8`).

### What was built (the owner's rule)

"If stair scum is on, we run to the stairs" (owner, 2026-12-04, after a first
version with an HP parameter, a survival model and a fight comparison, all
removed). Stair scum applies to a character whose max HP is below
`stair_scum_max_hp` (per class) and keeps it near a staircase. In
`attack_on_sight`, before the fast-fragile attack:

```
if stair scum applies (Map::of: on, below the max-HP threshold, no detection,
                       not stranded), the Borg is inside its safe area (the leash)
   and a fast-fragile monster is awake and in view:
    route = steps to the nearest staircase the Borg would take (stair scum's map)
    if no route:            today's play (attack, Phase Door rules)
    if on the staircase:    press < or >
    else:                   one step of the walk (borg_play_step)
else: today's play
```

- `borg_fast_fragile::stairs_instead` (new), called from `attack_on_sight`.
- `borg_stair_scum`: `Map::route_steps` and `walk_one_step` (new). The step is
  taken straight to the next grid, not through a flow: the flow's commit refused
  it with a cat adjacent (Half-Orc Ranger 413321922, turn 7,678).
- One switch, `fast_fragile_stairs` (compiled 0, shipped 1); the rule itself
  follows `stair_scum` (shipped 1) and `stair_scum_max_hp` (28, per class). It
  estimates no danger of the walk. The switch exists so that the seeded engine
  tests that pin old games can play them (CI's `engine-reborn`:
  `test_stranded_no_upstair.py`, seeds 321 and 325, the Rogue diverged at game
  turn 17,517) and so that the zoo can run the arm inside one build.
- CALIBRATION.md section "Stairs before the attack with stair scum on (#1745)".

### Checked

- Replays at the shipped settings, 100,000 turns, direction only (RULES 14):
  Gnome Ranger 1756050355 alive at CL5 (ran two steps at HP 13/13, turn
  1,680 to 1,700); Half-Orc Ranger 413321922 alive at CL6 (one step at HP
  10/15, the stairs underfoot at HP 6/15). Both died at turns 1,728 and 7,695
  on the unchanged head.
- `smoke-borg-rs` re-recorded (shipped play changes; its own commit).
- CI's commands: fmt, clippy, `cargo test --workspace --exclude borg-core`,
  `cargo test --release -p borg-core`, `check-param-citations.py`.

### The zoo's first read (borg-zoo#973, head `75de2ad6`)

Both Ranger deaths saved; the 200-Ranger block neutral (1 death rescued, 0 new);
one new death in the small tier: Half-Troll Blackguard 1484503304, a wild cat at
turn 721, HP 21/21, the stairs 7 steps off, dead at turn 780 one step short. The
run now also needs the Borg to stand inside stair scum's safe area, its leash
(`Map::borg_in_leash`); no new parameter, no HP condition of the rule's own
(owner: "stair scum active, stair scum leash, as those rangers"). Replayed here,
the Blackguard is outside the area at 7 steps, fights and kills the cat at turn
741; both Rangers still run. The zoo has not measured this head.

### Not checked

- No unit test of the decision: it reads the engine's kill list and the stair
  scum map, which the engine-free tests cannot build; the replays cover it.
- Zoo arm (RULES 20): `stair_scum` ships on, so the change is in every run of
  a character under its threshold that meets a crow or wild cat. The switch
  `fast_fragile_stairs` (0 or 1) gives the arms inside one build, and
  `borg_param_fast_fragile_stairs__ranger` limits an arm to the Ranger
  (borg-zoo#973).
- Unseen monsters are not counted: the half-orc's first two cats clawed it
  before they were seen.

### For the owner

- Running comes before Phase Door and before the heal-floor and cornered cures
  of the fast-fragile branch when a route exists. A cut or poison that kills
  before the next action is cured first (#926, review of #1747). Say if a
  Phase Door at the staircase's distance should come first.
- The run is decided before the attack planner: a race the character's list
  names triggers it without a focused attack (a melee-only Borg runs too); a
  stats-marked monster still needs the attack's numbers (review of #1747).
