## 2026-12-04: fast-fragile, run for the stairs within the stair scum leash (#1745)

Branch `task/1745-fast-fragile-stairs` from `track-p` at `608b670a` (pushed as
`claude/gallant-hamilton-a5ntd8`).

### What was built (the owner's rule)

"If stair scum is on, we run to the stairs" (owner, 2026-12-04, after a first
version with an HP parameter, a survival model and a fight comparison, all
removed). After the zoo's first read (below) the owner made it depend on the
stair scum leash, not on HP: "drop also the hp condition", "the one that
ranger had at lvl 1". In `attack_on_sight`, at its head:

```
if a fast-fragile monster is awake and in view, underground, not stranded:
    route = steps to the nearest staircase the Borg would take (stair scum's map)
    no route, or route > fast_fragile_stairs_leash (5):   today's play
    a cut or poison that kills before the next action:    the cure (#926)
    on the staircase:  press < or >
    else:              one step of the walk (borg_play_step)
else: today's play
```

- No max-HP condition (`stair_scum_max_hp` does not apply) and no `stair_scum`
  switch. The leash is 5 steps, the leash of a level 1 Ranger under stair scum:
  `stair_scum_slack_steps__ranger` 3 plus the radius 2 (13 HP, a torch's one
  grid of sight, 2 monster actions per player action, 4 HP per attack). A
  hypothesis (no measurement chose it).
- `borg_fast_fragile::stairs_instead` (new), called from `attack_on_sight`
  before the attack planner: a race the character's list names triggers it
  without a focused attack (review of #1747); a stats-marked monster still
  needs the attack's numbers.
- `borg_stair_scum`: `Map::for_run`, `Map::route_steps` and `walk_one_step`
  (new). The step is taken straight to the next grid, not through a flow: the
  flow's commit refused it with a cat adjacent (Half-Orc Ranger 413321922, turn
  7,678).
- Two settings: the switch `fast_fragile_stairs` (compiled 0, shipped 1), which
  the seeded engine tests that pin old games set to 0 (CI's `engine-reborn`:
  `test_stranded_no_upstair.py`, seeds 321 and 325) and the zoo arms use, and
  `fast_fragile_stairs_leash` (5; 0 = never). It estimates no danger of the walk.
- A cut or poison that kills before the next action is cured before the run,
  which stays ahead of Phase Door (review of #1747).
- CALIBRATION.md section "Stairs before the attack, within the stair scum
  leash (#1745)".

### The zoo's first read (borg-zoo#973, head `75de2ad6`)

Both Ranger deaths saved; the 200-Ranger block neutral (1 death rescued, 0 new);
one new death in the small tier: Half-Troll Blackguard 1484503304, a wild cat
at turn 721, HP 21/21, the stairs 7 steps off, dead at turn 780 one step short.
Replayed here with the leash: 7 steps is beyond 5, the Borg fights and kills
the cat at turn 741. The zoo has not measured this head.

### Checked

- Replays at the shipped settings, 100,000 turns, direction only (RULES 14):
  Gnome Ranger 1756050355 alive at CL5 (ran two steps at HP 13/13, turn
  1,680 to 1,700); Half-Orc Ranger 413321922 alive at CL6 (one step at HP
  10/15, the stairs underfoot at HP 6/15). Both died at turns 1,728 and 7,695
  on the unchanged head.
- `smoke-borg-rs` re-recorded (shipped play changes; its own commit).
- CI's commands: fmt, clippy, `cargo test --workspace --exclude borg-core`,
  `cargo test --release -p borg-core`, `check-param-citations.py`.

### Not checked

- No unit test of the decision: it reads the engine's kill list and the stair
  scum map, which the engine-free tests cannot build; the replays cover it.
- Zoo arm (RULES 20): with no max-HP condition the change is in every run of
  any character that meets a crow or wild cat within 5 steps of a staircase,
  a high-level one too. The switch `fast_fragile_stairs` (0 or 1) and the leash
  `fast_fragile_stairs_leash` give the arms inside one build; `__ranger` limits
  an arm to the Ranger. Not measured on this head.
- Unseen monsters are not counted: the half-orc's first two cats clawed it
  before they were seen.

### For the owner

- Running comes before Phase Door and before the heal-floor and cornered cures
  of the fast-fragile branch when a route exists. A cut or poison that kills
  before the next action is cured first (#926, review of #1747). Say if a
  Phase Door at the staircase's distance should come first.
- Dropping the max-HP condition makes the run apply to strong characters too:
  a level 20 warrior meeting a cat 4 steps from a staircase leaves the level
  instead of killing it. Say if the leash should shrink with the level.
