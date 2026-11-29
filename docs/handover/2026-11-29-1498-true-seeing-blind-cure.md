## 2026-11-29: Cure blindness with a Potion of True Seeing, behind a flag (#1498)

Every check below ran on the **default core, borg-rs** (`borg-core/`). No
check ran on the reborn core. Base: track-p `56e80c33`. Branch:
`claude/trusting-lamport-tadytk` (the session's assigned branch, not a
`task/` name).

### What was done

`caution_blind_true_seeing` (compiled **0**, range 0 to 1): with 1, a blind
Borg drinks a Potion of True Seeing. `borg_caution` asks it (`borg_true_seeing_cure`)
**after the stair logic** (the up and down takes), so a staircase that logic
takes is taken first, and after `borg_heal`, whose blind chain (the
fast-recovery mushroom, Cure Light, Serious and Critical, the staffs and
Healing) is unchanged. It keeps that chain's two exceptions (a usable staff of
Teleportation in extreme danger; a Warrior with ESP above its HP divisor) but
not its 85% roll. At 0 play is unchanged, and `harness/pborg.yaml` sets
nothing (owner, 2026-11-29: "flag stay"), so `smoke-borg-rs` is not
re-recorded. The registry has 2722 parameters.

Review of #1499: a first version drank it inside the blind chain, ahead of the
stair logic, so a blind Borg on a staircase could spend its turn on a potion
that restores no HP. A second version guarded that with a copy of the stair
conditions, which does not match the real logic: the take needs `stair_less`
or `stair_more`, set later in the same call, and the down take has its own
gates (`more_refused`, a fresh selection). The placement after the stair logic
needs no copy.

The engine gives True Seeing `effect:CURE:BLIND` and `TIMED_INC:SINVIS`
(`object.txt`, potion `True Seeing`). The Borg used it only as Detect
Invisible (`borg_fight_defend.rs`). The same engine file shows Cure Light,
Serious, Critical, Healing, *Healing* and Life also cure blindness.

The parameter citations moved with the inserted lines, so
`scripts/check-param-citations.py --fix` rewrote 98 line numbers in
`params.rs` and 82 rows in `docs/CALIBRATION.md`. That is the bulk of the diff
and changes no value.

### What was found

The Warrior of zoo run 46223496874 (`reborn-home-budget-ship`, seed
212818316, `1c9f3ed9`) died blind at CL17/DL7 (turn 771006) with 3 True
Seeing. After its 11 healing potions were spent, the priest blinded it at
turn 770906 and it stayed blind for the last 100 game turns. The full report
is borg-cemetery `runs/2026-11-29-home-budget-ironfist-warrior/README.md`.

Counterfactual, one game: the same change applied to the specimen `1c9f3ed9`
(not to track-p; the cure placed after the stair logic as in this branch), the
game replayed from birth with the death's own `pborg.yaml` plus
`borg_param_caution_blind_true_seeing: 1`. It is the same game until turn
770911, where the Borg's note is `# Quaffing Potions of True Seeing.` /
`# Fixing Blindness (True Seeing).` (the original had `Phase rule ... allows a
Phase Door` there). With the flag on it was alive at the 900,000-turn stop:
CL19, max DL8, HP 215/215. This is one seed on a patched copy of an older
commit, so it shows the flag fires and that this game survives, not a rate.
(An earlier version of the change, with the cure inside the blind chain,
diverged at the same turn and also survived to 900,000, at max DL9.)

### What is left and owner decisions

- Whether to ship it: set `borg_param_caution_blind_true_seeing: 1` in
  `harness/pborg.yaml` and re-record `smoke-borg-rs` in the same PR
  (`scripts/rerecord-smoke-borg-rs.sh`), or measure it in the zoo first. Not
  run here: no zoo request, and no smoke comparison with the flag on.
- The placement is tested by source order (the cure is asked after both stair
  takes and is not in the heal chain); no game state with a staircase and a
  blind Borg was built.
- Order inside the chain: True Seeing last keeps today's play whenever any
  other cure is held. Trying it first would spare the healing potions but
  changes play in many more games. Not tried.
- Restock: whether the town planner should stock True Seeing as a cure was not looked at.
- Other deaths from the same game's report (Phase Door refused 22 times by
  #1066's never-seen landing grids; flight Recall refused) are in the
  cemetery note and are not part of this change.
