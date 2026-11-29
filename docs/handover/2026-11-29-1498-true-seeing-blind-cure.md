## 2026-11-29: Cure blindness with a Potion of True Seeing, behind a flag (#1498)

Every check below ran on the **default core, borg-rs** (`borg-core/`). No
check ran on the reborn core. Base: track-p `56e80c33`. Branch:
`claude/trusting-lamport-tadytk` (the session's assigned branch, not a
`task/` name).

### What was done

`caution_blind_true_seeing` (compiled **0**, range 0 to 1): with 1, a Potion of
True Seeing is the **last item of the blind-cure chain** of `borg_heal` (after
the fast-recovery mushroom, Cure Light, Serious and Critical, the staffs and
Healing; that chain is unchanged). When the chain ran (its
`caution_blind_cure_chance` roll passed, no extreme-danger Teleportation staff,
no ESP Warrior) and used no cure, it sets `blind_cures_dry` to the think's
`time.now` (a new `borg.rs` field). `borg_caution` then asks
`borg_true_seeing_cure` **after the stair logic**, only in that think. A failed
roll, a carried cure or `caution_blind_cure_chance` 0 therefore never reach
True Seeing. Compiled 0 it changes nothing; **`harness/pborg.yaml` ships it at 1** (owner,
2026-11-29: "it must be set to one"; an earlier word, "flag stay", was the
flag staying behind a switch). `scripts/rerecord-smoke-borg-rs.sh` played the
smoke suite with it: 4 of 4 games identical to `smoke-borg-rs`, so the
reference is not re-recorded. Those games are 20,000 turns at DL1 to DL2 and
never blind with a True Seeing, so this shows no regression, not that the flag
fires. The registry has 2722 parameters.

Review of #1499: a first version drank it inside the blind chain, ahead of the
stair logic, so a blind Borg on a staircase could spend its turn on a potion
that restores no HP. A second version guarded that with a copy of the stair
conditions, which does not match the real logic (the take needs `stair_less`
or `stair_more`, set later in the same call, and the down take has its own
gates). A third asked it after the stair logic but skipped the chain's roll
and its position, so it could win over a carried cure and ignored
`caution_blind_cure_chance`; the marker fixes that.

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

Counterfactual, one game: an earlier version of the change (the cure after the
stair logic, without the dry marker) applied to the specimen `1c9f3ed9` (not to
track-p), the game replayed from birth with the death's own `pborg.yaml` plus
`borg_param_caution_blind_true_seeing: 1`. It is the same game until turn
770911, where the Borg's note is `# Quaffing Potions of True Seeing.` and the
original had `Phase rule ... allows a Phase Door`. It was alive at the
900,000-turn stop: CL19, max DL8, HP 215/215. **Not re-run on this head**:
with the marker the cure needs the chain's roll to pass, so the game may differ.
It is one seed on a patched copy of an older commit, so it shows the flag
fires and that this game survived, not a rate.

### What is left and owner decisions

- It ships at 1 without a zoo measurement (the owner's decision), so it is a
  hypothesis. No zoo request was filed here; blind deaths with a True Seeing in
  the pack, and True Seeing quaffs, are what to read first.
- The placement is tested by source order (the cure is asked after both stair
  takes, is not in the heal chain, and needs the chain's dry marker); no game state with a staircase and a
  blind Borg was built.
- Order inside the chain: True Seeing last keeps today's play whenever any
  other cure is held. Trying it first would spare the healing potions but
  changes play in many more games. Not tried.
- Restock: whether the town planner should stock True Seeing as a cure was not looked at.
- Other deaths from the same game's report (Phase Door refused 22 times by
  #1066's never-seen landing grids; flight Recall refused) are in the
  cemetery note and are not part of this change.
