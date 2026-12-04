## 2026-12-04: fast-fragile, the stairs before the attack at low HP (#1745)

Branch `task/1745-fast-fragile-stairs` from `track-p` at `608b670a` (pushed as
`claude/gallant-hamilton-a5ntd8`). The check is behind
`fast_fragile_stairs_hp`, compiled **0** (today's play) and **shipped 25** (owner: "the HP limit must be
25"); nothing about it is measured (RULES 14), so it is a hypothesis.

### What was built

- `borg_fast_fragile::stairs_instead`, called in `attack_on_sight` between the
  crowd test and `escape_instead`. With the current HP below `fast_fragile_stairs_hp`
  (an absolute HP, the owner's wording: "when they have hp < parameter, check if they can run rather than fight"), with a marked monster awake in view, it measures the walk
  to the nearest staircase the Borg would take and either presses the stair
  key (underfoot) or takes one step of the walk.
- The walk is stair scum's own map and arithmetic:
  `borg_stair_scum::route_to_stairs` (`Map::measure`, usable kinds, no
  monster's grid, no trap, no closed door; works with `stair_scum = 0`) and
  `attacks_on_retreat` (now `pub(crate)`). The flat
  `stair_scum_contact_damage` is replaced by the fast-fragile damage
  distribution: `monster_action` (split out of `monster_pmf`, same numbers),
  `blow_pmf`, `repeat`, summed over every awake marked monster. The step is
  taken straight (`borg_play_step`), not through a flow: the flow's commit
  refused it with a cat adjacent (Half-Orc Ranger 413321922, turn 7,678).
- Rule (owner's wording): below the HP limit, evaluate running; run when the
  chance of surviving the walk is at least `fast_fragile_stairs_safe_percent`
  (90), otherwise stand and fight (today's play, Phase Door rule included).
  An earlier version also weighed the fight and had a last-resort tier; the
  owner asked for the simple rule and both were removed.
- Parameters, `harness/pborg.yaml` (off at 0), CALIBRATION.md section
  "Stairs before the attack at low HP (#1745)".

### Shipped play changes

At 25 the check runs in shipped play, so `smoke-borg-rs` was re-recorded (its own
commit): 3 of 4 smoke games unchanged; Dwarf Priest `smoke-priest-3` differs
(turn 635, HP 14/14, on a staircase, a marked monster awake: it took the stairs
at full HP, as a limit of 25 HP asks for a CL1 character). Gnome Ranger
1756050355 survives to turn 100,000 at the shipped value; Half-Orc Ranger
413321922 still dies at turn 7,695 (the walk survives 42% against the 90%
margin, and its first two cats were unseen). No zoo measurement yet.

### Checked

- Unit tests (`tests_1745`): the gnome (cat 6 grids off, stairs 2 steps off:
  walk), the adjacent cat at HP 10/13 with stairs 2 steps off (not a run at the
  90% margin), one step off in contact (run), two cats, `survival` at HP 0 and below, and that the
  switch ships 0.
- CI's commands: `cargo fmt --check -p borg-reborn-rs`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test --workspace --exclude
  borg-core`, `cargo test --release -p borg-core`; `check-param-citations.py`.

### Not checked

- **The replays of 1756050355 and 413321922** (the issue's acceptance): see
  the PR; the in-engine walk (`walk_one_step`, the stair key) is exercised only
  by a game.
- **A zoo arm** (RULES 20): Ranger-only, `borg_param_fast_fragile_stairs_hp`
  at a few values (the issue's open point). The value to try is a hypothesis;
  at first sight at full HP the cat cases need the threshold at 100.
- Not counted: unseen monsters (the half-orc's two unseen cats: the check
  starts only after they are seen), the monster's real path (its king's-move
  distance is a lower bound), the Borg's own misses (expected damage sets the
  kill turns).

### For the owner

- The threshold is an absolute HP (owner's wording), not a percent of max HP:
  the check runs with HP below it. The gnome saw the cat at HP 13 and the
  half-orc was hit at 15, so a value of 14 to 16 reaches both at first sight.
- Interaction with #926's heal floor and the #1194 cure fix: the stairs come
  before the attack, `escape_instead` and the cure after; no change to them.
