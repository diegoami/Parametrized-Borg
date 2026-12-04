## 2026-12-04: fast-fragile, run for the stairs when stair scum is on (#1745)

Branch `task/1745-fast-fragile-stairs` from `track-p` at `608b670a` (pushed as
`claude/gallant-hamilton-a5ntd8`).

### What was built (the owner's rule)

"If stair scum is on, we run to the stairs" (owner, 2026-12-04, after a first
version with an HP parameter, a survival model and a fight comparison, all
removed), then tied to stair scum's leash, not to max HP (owner, after the
zoo's first read). Stair scum keeps a character within a safe walk of a
staircase (its safe area, the leash). In `attack_on_sight`, at its head:

```
if underground and not stranded (Map::for_run: stair scum's map, without its
                       switch, max-HP threshold and detection rule),
   the Borg is inside its safe area (the leash)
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
  follows stair scum's safe area, not its switch or its max-HP threshold. It
  estimates no danger of the walk. The switch exists so that the seeded engine
  tests that pin old games can play them (CI's `engine-reborn`:
  `test_stranded_no_upstair.py`, seeds 321 and 325, the Rogue diverged at game
  turn 17,517) and so that the zoo can run the arm inside one build.
- Review of #1747 at `9674c04a`, `5655b032` and `7e2cf8f7` (Codex): the threat
  check comes before the stair map is built (P3); the walk is measured over the
  safe area's own grids (`Map::leash_walk`: a breadth-first search from the
  staircases through area grids only; `walk_one_step` steps along it), so a
  shorter route through a grid outside the leash is not taken (P2; a test with a
  dark shortcut and a lit detour); and stair scum's own safety test
  (`retreat_ok`) is applied to that walk and to the staircase it reaches, not
  to the shortcut's (P2; a test: a frontier 20 from the stairs passes the
  10-step shortcut and cuts off the 14-step walk). The steps go toward the one staircase that
  passed the test (`leash_walk` returns that staircase's own distance field):
  with two equally near, the all-staircase field's ties would send the first
  step to the other (P2; a corridor test). The "outside the leash" note
  keeps the shortcut's steps, for the zoo's match.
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
(`Map::borg_in_leash`); no new parameter. The run is tied to the leash, not to max HP: `Map::for_run`
builds stair scum's map without its switch, its max-HP threshold and its
detection rule (owner: "I want the condition tied to stair scum leeway, not max
HP"). Replayed here,
the Blackguard is outside the area at 7 steps, fights and kills the cat at turn
741; both Rangers still run. The zoo has not measured this head.

### Not checked

- No unit test of the decision: it reads the engine's kill list and the stair
  scum map, which the engine-free tests cannot build; the replays cover it.
- Zoo arm (RULES 20): the leash (the safe area) grows with HP, class and level,
  so the change reaches any character that meets a crow or wild cat inside it,
  not only those under `stair_scum_max_hp`. The switch
  `fast_fragile_stairs` (0 or 1) gives the arms inside one build, and
  `borg_param_fast_fragile_stairs__ranger` limits an arm to the Ranger
  (borg-zoo#973).
- Unseen monsters are not counted: the half-orc's first two cats clawed it
  before they were seen.

### For the owner

- With the max-HP gate gone, a stronger character has a larger safe area and runs
  from a cat across it. Not measured; the zoo's per-class read shows it.

- Running comes before Phase Door and before the heal-floor and cornered cures
  of the fast-fragile branch when a route exists. A cut or poison that kills
  before the next action is cured first (#926, review of #1747). Say if a
  Phase Door at the staircase's distance should come first.
- The run is decided before the attack planner: a race the character's list
  names triggers it without a focused attack (a melee-only Borg runs too); a
  stats-marked monster still needs the attack's numbers (review of #1747).
