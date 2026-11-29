## 2026-11-29: Get out of breadth-first and mixed exploration, and of every leash, when stranded (no issue number yet)

The owner's issue: "Get out of breadth first search or mixed search if
teleported or the stairs to go up is unreachable", and, added while it was
being worked: "also get out of any leash". The issue's number was not given
to the session; rename this note with it.

### What was done

One switch, `explore_stair_exit_stranded` (compiled 0, **shipped 1**,
RULES 28), and one predicate, `borg_leash::stranded`: in the dungeon, a
teleport has happened on this level (sticky for it), or up staircases are
known and the Borg has no walking route over known terrain to any of them
(re-checked at each update, on the leash's own step map).

While stranded:
- `stair_frame` returns `None`, so breadth-first and mixed exploration plan
  nothing and C's methods explore;
- `borg_get_leash` reads the unbounded 250; `borg_flow_far_from_stairs_dist`
  and `borg_leash::beyond` are never beyond; `far_while_near` skips nothing
  (and C's own filter in the kill and take flows with it); C's door-search
  leash (`borg_flow_misc.rs`) is off;
- `return_leash_with` is `None`, and a walk back that the leash started
  (`return_any`) ends with a note.

Teleports come from the leash's existing jump tracking (#1062): its own
Teleportation, Teleport Self, Portal, Shadow Shift, a teleport trap, or an
unexplained jump of `flow_leash_recall_min_jump` grids; never Phase Door or
Dimension Door. The tracking now also runs with the new switch alone.
Details and the parameter row are in `docs/CALIBRATION.md`.

### How it was checked

- `cargo test --release -p borg-core` (1099 passed), `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo fmt --check -p
  borg-reborn-rs`, `scripts/check-param-citations.py`.
- New unit tests: `teleport_seen` (which jumps count), `stranded_verdict`.
- Smoke, the shipped borg-rs core: `harness/diff` against
  `harness/reference/smoke-borg-rs`, 4/4 runs identical, so no re-record.
  The suite was run with `--allow-incomplete`: this container's
  `borg-cemetery` checkout does not match `death-tools-pin.txt`, so
  `suite.sh` marks the run FAILED after the games, as it does for any run
  here.

### What was not checked

- No replay of a teleport or of an unreachable up staircase: the smoke
  suite has neither. The two predicates are unit-tested in pieces only
  (`steps_from` and the update hook need the engine).
- Nothing measured with borg-zoo; the switch is a hypothesis (RULES 14).

### What is left, and owner decisions

- A teleport strands for the whole level. If the owner prefers it to end
  once the Borg has walked back to a known staircase, the sticky flag
  becomes a test of the route (the up-staircase test already is one).
- Down staircases do not count as the way out: with only a down staircase
  known (no up staircase known), the stair-anchored orders and leashes
  work from it as before.
- Replays of the #1062 teleport cases (592754909, 645909552, 1024822556)
  with the switch on and off, and a zoo arm.
