# Borg reborn: the plan

What "reborn" means today, how the work is split into tracks, and how the
tracks hand over. The milestones, their exit criteria and their state are
kept in [PLAN.md](../../PLAN.md); the owner's decisions in
[GOALS.md](../GOALS.md); the contract in [SPEC.md](../SPEC.md). This page
is the map between them. The [release plan](../../PLAN.md#releases-owner-2026-11-21) covers packaging milestones.

## Where it started, and the repivot

The repository began (2026-11-08) as a Borg designed from first principles
in Rust: our own perception, world model, assessment and strategy, in
layers ([reborn-layers.md](reborn-layers.md)). It played from M3 on, and
milestones M0–M4 were built and reviewed for it.

The proof of concept showed that this core does not beat borg-rs, the
faithful Rust port of the C Borg. On **2026-11-14 the owner repivoted**
(SPEC §2 amendment, PLAN *The repivot*):

- the repository now hosts **borg-rs's decision core**, vendored at a pin
  in `borg-core/` with our declared files and hooks around it
  ([borg-core.md](borg-core.md));
- **errands** ran over that core: goals such as "go to town", "dive to
  10", a ladder or a trip plan, given in the game or in `borg.txt`
  ([ERRANDS.md](../archive/ERRANDS.md), [GAME-PLAN-LANGUAGE.md](../archive/GAME-PLAN-LANGUAGE.md));
  they and the plans were retired on 2026-11-27 (#1339);
- our own core (`borg-reborn-rs/`, `BORG_CORE=reborn`) is **frozen**, and
  its milestones M5–M7 are paused with their issues kept. Since #479 the
  borg-rs core is the one selected by the shipped settings (now `harness/pborg.yaml`), and since #606 it
  is the one a run plays when `BORG_CORE` is unset;
- the redesign continues as two tracks over the shipped core.

```
              C Borg (Angband src/borg, better-borg-c fixes)
                     │ line-by-line translation (borg-rs)
                     ▼
   borg-core/  ◄── track P: name its thresholds, trace its choices,
   (ships)          measure them in the zoo; fixes land here too
                     │ accepted P milestone = a named, measured contract
                     ▼
   borg-next/  ◄── track R: re-express each subsystem in our domain,
  (feature/track-r)  run beside the original every think (shadow check),
                     switch only on byte-identical keys
```

## Track P: calibrate the shipped core (epic #218, label `track:P`)

**Goal.** Replace borg-rs's hard-coded thresholds with **named
parameters** (default, unit, range, the line that reads it, evidence) and
add a **decision trace**, without changing play at the defaults. With
those, the zoo can measure what each setting does, and a setting can be
changed in [the shipped settings](../../harness/pborg.yaml).

What it built, as the shipped core has it now:

- the registry `borg-core/src/params.rs` (more than 2,000 entries) and
  its record [CALIBRATION.md](../CALIBRATION.md);
- `borg_param_*` keys and class-specific overrides in `harness/pborg.yaml`, environment and zoo-profile overrides
  ([borg-core.md §3](borg-core.md#3-the-parameter-registry),
  [ZOO-INTERFACE.md](../ZOO-INTERFACE.md));
- the trace `trace-core.jsonl` in every run and death dossier
  ([CORE-TRACE.md](../CORE-TRACE.md));
- class attack preferences ([ATTACK-PREFERENCES.md](../ATTACK-PREFERENCES.md)),
  the M13 inventory contract ([M13-INVENTORY-PARAMETERS.md](../M13-INVENTORY-PARAMETERS.md)),
  validation receipts ([VALIDATION-RECEIPTS.md](../VALIDATION-RECEIPTS.md),
  [REFERENCE-RECEIPTS.md](../REFERENCE-RECEIPTS.md)).

For milestone scope and progress, see [Track P in the plan](../../PLAN.md#track-p-calibration-of-borg-rss-core-epic-218).
P6 reached `main` through [#822](https://github.com/diegoami/borg-reborn-rs/pull/822).
The owner folded P7 into P8 for a joint review.

**How P works** (AGENTS.md *Track P integration and review gate*): task
PRs target the integration branch `track-p`; each milestone stops for an
owner-chosen review on a pinned `track-p` → `main` PR, and only owner
acceptance promotes it. `track-p` was retired on 2026-12-20 (#1802); the
next release's P work, when the owner opens it, runs the same gate on
`track-p2`. A neutral default reproduces the previous play
byte for byte; a changed shipped value is a separate, measured decision.

Besides the P milestones, owner-directed fixes to the shipped core's play
(town shopping, lightless recovery, stair loops, and others; see
[the handover notes](../handover/README.md)) land on `main` as their own
tasks. They follow the same pattern: a named parameter where a threshold
is involved, the smoke reference re-recorded when play changes, and
evidence in borg-cemetery.

## Track R: re-express the decisions in our domain (epic #217, label `track:R`)

**Goal.** borg-rs's decision logic (about 45,000 of borg-core's lines)
re-expressed subsystem by subsystem in this repository's domain: typed
state, named parameters with units and ranges, one trace line per think,
and finally modes, goals and budgets, the layers of
[reborn-layers.md](reborn-layers.md). Strategies could then change one
layer at a time instead of inside a translated C function.

**Method.**

- A new crate `borg-next/`, on the branch
  [`feature/track-r`](https://github.com/diegoami/Parametrized-Borg/tree/feature/track-r)
  (not on `main`: the whole unfinished redesign stays there until the
  owner approves its promotion; owner, 2026-11-15).
- Each ported subsystem runs **beside** borg-rs's original every think
  (the **shadow check**) and logs every mismatch. It switches over only
  when the full suite's keys stay byte-identical.
- Ported code reads borg-rs's own memory through a **typed view**, not our
  perception, so parity can hold. Our own perception (R6) would break
  parity on purpose and is optional.
- The unported part keeps taking borg-rs's and track P's changes; for the
  ported part such a change shows up as a shadow mismatch to re-port (the
  **carry**).

The owner accepted R4 at `40cbaf27` (#1093) and R4.5 at `e898abb5`
(#1286). R5 is in progress. The [Track R plan](https://github.com/diegoami/borg-reborn-rs/blob/d74c8a98a68f6821e92389e0c05bf49e776e23dc/PLAN.md)
records the acceptance evidence and R5 preflight for this snapshot.

## Track Q: the query surface

The secondary goal Q (GOALS D12): an MCP server through which language
models query the Borg's judgement or play a hosted game as a separate arm,
designed in [QUERY-SURFACE.md](../QUERY-SURFACE.md). Its milestones Q0–Q5
run only when the owner opens them and never block P or R. None has
started.

## How the tracks hand over

- **P names, R ports.** Track R ports a subsystem only after track P has
  named its thresholds and the P milestone covering them has been
  reviewed and promoted to `main` (AGENTS.md *Choosing the work*). The
  accepted P contract (parameter names, defaults, the code they cite) is
  what R reproduces; R4, for example, carries the accepted P4 inventory
  contract (#528).
- **Both share `borg-core/`.** A session works on one track, changes only
  the files its task names, and synchronizes its integration branch
  (`track-p2`, once it exists, or `feature/track-r`) with `main` through a CI-checked PR
  without rewriting the other track's work.
- **The zoo judges.** Neither track claims an improvement from local runs:
  [borg-zoo](https://diegoami.github.io/borg-zoo/) measures every change
  that alters play (SPEC §6, RULES 14, RULES 20), and gameplay evidence is
  written in [borg-cemetery](https://github.com/diegoami/borg-cemetery).

## What this means for a reader of the code

| If you want to … | read |
| --- | --- |
| understand why the Borg did something in a game | its run's `trace-core.jsonl`, then the function it names in `borg-core/src/` ([borg-core.md](borg-core.md)), then the C original ([original-c-borg.md](original-c-borg.md)) |
| change a threshold | its `borg_param_*` key or class override in `harness/pborg.yaml` ([borg-core.md §3](borg-core.md#3-the-parameter-registry)) |
| change a decision rule | a task in the track the owner names, on its integration branch |
| see the redesigned code | `borg-next/` on `feature/track-r` |
