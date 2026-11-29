## 2026-11-29: Cure blindness with a Potion of True Seeing, behind a flag (#1498)

Every check below ran on the **default core, borg-rs** (`borg-core/`). No
check ran on the reborn core. Base: track-p `56e80c33`. Branch:
`claude/trusting-lamport-tadytk` (the session's assigned branch, not a
`task/` name).

### What was done

`caution_blind_true_seeing` (compiled **0**, range 0 to 1): with 1, a Potion
of True Seeing is the last item of the blind-cure chain in `borg_caution`
("Heal when blind"), after the fast-recovery mushroom, Cure Light, Serious
and Critical, the staffs and Healing. It only acts when those are gone, and not when the danger reaches the
current HP while the Borg stands on a staircase it can take at once (review
of #1499: True Seeing restores no HP, and a successful quaff returns before
the stair logic runs; `blind_stair_ready` mirrors that logic's up and down
conditions). At 0
play is unchanged, and `harness/pborg.yaml` sets nothing (owner, 2026-11-29:
"flag stay"), so `smoke-borg-rs` is not re-recorded. The registry has 2722
parameters.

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

Counterfactual, one game: the same patch applied to the specimen `1c9f3ed9`
(not to track-p), the game replayed from birth with the death's own
`pborg.yaml` plus `borg_param_caution_blind_true_seeing: 1`. It is the same
game until turn 770911, where the Borg's note is `# Quaffing Potions of True
Seeing.` / `# Fixing Blindness.` (the original had `Phase rule ... allows a
Phase Door` there). With the flag on it was alive at the 900,000-turn stop:
CL19, max DL9, HP 215/215. It quaffed True Seeing three times (turns 770911,
776428, 791475); only the first is a `Fixing Blindness` note, the other two
were not checked. This is one seed on a patched copy of an older commit, so it
shows the flag fires and that this game survives, not a rate.

### What is left and owner decisions

- Whether to ship it: set `borg_param_caution_blind_true_seeing: 1` in
  `harness/pborg.yaml` and re-record `smoke-borg-rs` in the same PR
  (`scripts/rerecord-smoke-borg-rs.sh`), or measure it in the zoo first. Not
  run here: no zoo request, and no smoke comparison with the flag on.
- The stair guard is tested as a pure decision (danger, HP, stair under the
  Borg); no game state with a staircase and a blind Borg was built.
- Order inside the chain: True Seeing last keeps today's play whenever any
  other cure is held. Trying it first would spare the healing potions but
  changes play in many more games. Not tried.
- Restock: whether the town planner should stock True Seeing as a cure was not looked at.
- Other deaths from the same game's report (Phase Door refused 22 times by
  #1066's never-seen landing grids; flight Recall refused) are in the
  cemetery note and are not part of this change.
