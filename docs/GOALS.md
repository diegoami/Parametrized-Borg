# Goals

*Step 2 of the initialisation: what we build, what "better" means, and the
decisions the owner confirms at the milestone 0 review. Evidence is in
[SOURCES.md](SOURCES.md).*

## The question

The owner asked which of these the Borg reborn should be:

| Option | What it means | For | Against |
| --- | --- | --- | --- |
| **A. One Borg reborn** | One new design, hand-built, replacing the C Borg's ladder | Simple to explain; one thing to improve | Class matters more than version (19 % to 70 % early deaths by class on the C Borg); one design fits some classes and hurts others (munchkin start: Warrior deaths 32 % → 7 %, Mage deaths 31 % → 45 %) |
| **B. A family of competing Borgs** | Several Borgs, different designs, the zoo picks | Matches the per-class evidence; competition finds what works | Each Borg rebuilds perception, map memory, flow and items, the expensive part that differences in play do not come from |
| **C. A Borg with optimisable parameters** | One design whose decision constants are named, ranged and tuned by experiment | Measurable; reversible; the TUNABLE plan's whole method | Tuning moves thresholds, not structure; several C Borg deaths come from structure (rules that never compare alternatives) |
| **D. A learned policy** | Reinforcement or imitation learning at the core | Unbounded in principle | Long horizons, sparse death signal; symbolic bots still beat neural ones on NetHack; loses determinism and explainability; the TUNABLE plan advises against starting here |
| **E. A model in the loop** | A language model chooses actions | Uses general knowledge | Slow, costly, non-deterministic. *Since 2026-11-11 it exists as secondary goal Q's play mode, a separate arm, never the measured Borg (D12)* |

## Recommendation: one substrate, a family of strategies, all of them tunable

**Build one shared substrate and a family of strategies on it. Every
strategy is parameterised, and the zoo decides between them.** This is
A, B and C together, each where it pays:

1. **One substrate** (built once, shared by every strategy): the engine
   seam, perception, the world model (map, monsters, objects, the
   character), game knowledge, path-finding, the **danger model**, the
   action executor (key sequences and prompts) and the decision trace.
   Differences in play do not come from these. Building them twice would
   only add places for bugs. This is where borg-rs's code and the C Borg's
   game knowledge are reused.
2. **A family of strategies** behind one Rust trait: what to do now, given
   the world model and the danger assessment. The first strategy is
   generic. It splits by class only when a class's evidence shows it needs
   a different *structure*, not just different numbers. Casters (spells,
   mana reserve) and archers are the likely first splits. Rival designs of
   one decision (for example two fight-or-flee evaluators) are strategies
   too, and compete on the same seeds.
3. **Every strategy is tunable**: its decision constants are named
   parameters with a unit, a range and a default, read from a profile file
   and written into every run record. A **profile** is a strategy plus its
   parameter values; profiles per class are expected.
4. **The zoo decides.** A strategy or profile is kept when it beats the
   current best on the prespecified objective, on seeds it was not
   developed on. **borg-zoo makes every comparison**, against controls it
   chooses and runs (D8; docs/SPEC.md §6). This repository delivers one
   Borg through the zoo contract (docs/ZOO-INTERFACE.md). Perception is
   checked against the engine itself (T2.5, #16; owner, 2026-11-09).

Later, and only for narrow decisions: the decision trace (which strategy
and which rule chose each action, with the alternatives' scores) is the
dataset a learned component would need. Nothing in the substrate prevents
it, and nothing in the plan depends on it.

## What "better" means

### The objective

We adopt the Tunable Borg Plan's doctrine ([SOURCES.md](SOURCES.md#s3-the-measurement-doctrine-we-inherit)):

- **Primary endpoint, per class:** the share of runs **alive at engine turn
  T having reached dungeon level D**. Every attempted run counts. Stalls,
  timeouts, crashes and harness failures are non-successes, reported
  separately, never relabelled as deaths.
- **Reported alongside:** deaths with cause, survival curves by engine turn,
  maximum depth and character level, operational outcomes.
- **Comparison:** per class, against the control C Borgs (D8), on frozen suites, with
  paired seeds where the harnesses allow it. A claim of improvement needs
  a prespecified endpoint, a sized comparison and a confirmation suite
  (borg-zoo RULES 8).

Survival is the main goal but not the only one. A Borg that stays in town
never dies, which is why the endpoint requires depth. The progress floor
(D) rises milestone by milestone.

### Observation and scoring rule

Fixed now, before any comparison, following the Tunable Borg Plan's rule
of the same name:

- **Observed at the exact boundary.** Alive, depth and maximum depth are
  taken at engine turn T itself, by our `borgh` (T1.4, #7), not after the
  first key at or past T as borg-rs's `borgh` does today.
- **Success:** a verified victory before T, or alive at T with maximum
  depth ≥ D. The first engine turn at each depth is recorded too.
- **Denominator: every attempted run** of the arm, per class. Stalls,
  timeouts, crashes, harness failures and configuration errors are
  non-successes, reported per arm and never relabelled as deaths.
- **Arms:** the reborn Borg, built here, and the Borgs borg-zoo compares it
  with (D8). The zoo chooses, builds and runs the controls; this repository
  builds only our Borg, through the zoo contract (docs/ZOO-INTERFACE.md).
  **We request no control runs** (owner, 2026-11-11): the zoo runs the
  original C Borg and better-borg-c in its own experiments, and a
  comparison uses those results on the same suite and seeds. A zoo run
  this repository asks for runs only our Borg.
  *Until milestone E, same-frontend C controls were built here (T1.3, #6).*
- **Calculated by** borg-zoo, from its result cells (docs/SPEC.md §6, owner
  2026-11-09; this repository's `tools/endpoint.py`, T1.7, was retired in
  TE.7). The definition above is the one to ask the zoo for: its current
  `goal_rate` excludes
  operational outcomes from its denominator and is reported per arm rather
  than per class, so it is **not** this endpoint.

**Prerequisites of G1:** the run contract (T1.4), our specimen in borg-zoo's
catalogue (T1.8, routed by the owner), the zoo's existing control results
on the suite (from its own experiments, not requested by us) and its
calculation of the endpoint above (D8). Until then, numbers are descriptive.

### Staged targets

| Stage | Target | Suite (borg-zoo) | Milestone |
| --- | --- | --- | --- |
| G0 | **Plays.** Starts, explores, fights, uses stairs and town. No stalls, no crashes, no harness failures on the smoke suites; same seed twice gives the same keys | `smoke`, borg-rs `smoke` | M3 |
| G1 | **Not worse early.** Per class, primary endpoint at T = 100,000, D = 5 is not worse than the pristine C Borg control (the zoo's existing results) (non-inferiority, margin agreed in advance) | `classes-1800` (9 classes × 200) | M5 |
| G2 | **Better early.** Per class, better than the zoo's better-borg-c control (its existing results) at T = 100,000 with D raised (D = 10 proposed), confirmed on fresh seeds | `classes-1800`, confirmed on `classes-1800-b` | M6 |
| G3 | **Better deep.** T = 400,000, D = 20 or more, per class | `deep-1000` and new per-class deep suites | M7+ |
| G4 | **Wins.** Kills Morgoth without the excluded modes | long runs | long term |

D, T and the margins in G1–G2 are proposals; the owner fixes them before
the comparison that uses them (D7 below).

## Principles

These follow from the sources. Each cites the evidence behind it.

*Superseded by docs/SPEC.md (2026-11-09): the seam is upstream's own, and the harness, frontend, build and tools are ours; borg-rs is a reference to copy from (SPEC §2–§4).* 1. **Same seam, same harness, same commands as borg-rs** (owner
   requirement). The reborn Borg is `BORG_IMPL=rust` behind `inkey_hack`,
   as borg-rs's Rust Borg is. `borgh`, the launchers, replay and death
   dossiers work the same way, and the zoo can measure it with the borg-rs
   adapter. Our harness adds the exact-boundary observation and the depth
   stream (T1.4, #7) as harness-only hooks.
2. **Deterministic.** Same seed, build and profile, same key stream. The
   Borg thinks with its own RNG and never moves the game's. Wall time
   never affects play (spec §1.2, §16.1.4).
3. **Fair information.** The reborn Borg perceives what the C Borg
   perceives, no more (spec §1.1, §16.1.3). Otherwise the zoo compares
   different games.
4. **Danger is the central concept** (owner direction), redesigned. Its
   unit is something an evaluation can compare (expected and worst-case
   damage over a horizon, and the chance of dying), not a capped scalar
   (spec §8). No hard-coded fear lists: whether a monster is a reason to
   leave the level is a risk decision (bbc D0012 and D0013 fled whole
   levels over two worm masses and one small kobold). The Borg disengages
   from the monster that is dangerous, not from the whole level by
   default. Remembered monsters it cannot see stay in the estimate, with
   decaying confidence, and speed counts as enemy actions per player action
   (bbc D0014: danger 22 while a known speed +30 blood falcon was out of
   view; REDESIGN-LESSONS L1, L11).
5. **Alternatives are compared on one scale.** When the character is
   threatened, every available response (attack, shoot, cast, quaff,
   read, step, stairs, escape) is scored against the same risk model.
   The first applicable rule does not decide. Consumables are valued by the
   survival they buy now: buffs such as Speed are drunk early, when they
   change the exchange rate. The Borg never dies holding the potion that
   fits, and no class is excluded from an emergency fallback. Escapes are
   tried in order of cost and sufficiency (step, walk, Phase, teleport,
   leave the level), with landing risk estimated. The last escape item has
   a higher bar, and walking away stays an option after it is gone.
   Detection is one of the options. *Evidence:* unused Cure Light Wounds
   (bbc D0002, D0011, D0014, rs D0005), 5 Speed unused (bbc D0014), the
   Ranger who fled instead of shooting (bbc D0010), the only Phase Door
   spent where a step back would do (bbc D0013), the last Phase Door spent
   at full HP (bbc D0014), a 2-HP mold never attacked (bbc D0012);
   REDESIGN-LESSONS L3–L5, L11.
6. **Commitment and progress.** A goal, once chosen, keeps priority
   (hysteresis) until it succeeds, becomes unsafe, or exhausts a budget in
   *game* turns. A goal that does not progress is blocked for a while, and
   loops in which no game time passes are detected. Planning, movement,
   retreat and combat share one danger evaluation and one risk tolerance,
   so the planner never walks into what caution then retreats from.
   *Evidence:* mold oscillation (bbc D0008, D0012, rs D0006; in D0012 the
   flee flow accepted 3 × HP while caution retreated above HP/3), starvation
   by pickup loop (bbc D0009), 63k turns failing to climb to town (bbc
   D0011), REDESIGN-LESSONS L2 and L7,
   munchkin loop ([#403](https://github.com/diegoami/neo-angband-tracker/issues/403)).
7. **Survival invariants are explicit.** Light, food, a cure, an escape
   and a way home (Recall or a known route) are reserves with declared
   minimums per depth and class, checked every think. They outrank
   equipment upgrades. They are not side effects of the shopping list, and
   identifying carried potions is part of keeping them. Pack capacity is
   counted exactly, quiver included, and a launcher without ammunition is
   not a weapon (REDESIGN-LESSONS L7–L9). *Evidence:* bbc D0001 (Phase
   Door at home), bbc D0009 (food), bbc D0011–D0012 (unidentified cures),
   bbc D0013 (rings bought, no cure), owner priorities
   [better-borg-c#41](https://github.com/diegoami/patched-borg-c/issues/41)
   and [#180](https://github.com/diegoami/patched-borg-c/issues/180).
8. **Depth readiness is one policy, per class.** Stairs, Deep Descent,
   trapdoors and recall depth all go through it, and every level change is
   judged by its destination. In 4.2, Deep Descent goes to max_depth + 5,
   so it is not a generic escape. *Evidence:* bbc D0006 (Deep Descent to
   depth 14), bbc D0011 (three reads, CL10 at depth 18), bbc D0014 (three
   reads, CL9 at depth 20); TUNABLE plan (the biggest single lever);
   REDESIGN-LESSONS L6.
9. **No exploits** (owner decision). No munchkin start, no lunal mode, no
   money or self scum, no stair-scumming to a target depth, no cheat death
   inside the Borg (it is a runner setting).
10. **One state, never mutated by a read.** The world model is updated once
    per think from perception. Decisions read it. Simulations work on
    copies. Rust's ownership rules enforce this (spec §11.1, §11.6, §17).
11. **Explainable.** Every think writes a decision trace: mode, goal,
    candidate actions with their scores, choice, parameter-profile hash.
    Death dossiers read it; no death should need a source-level guess to
    explain.
12. **Changes are judged on populations, not on the case that motivated
    them.** Fixes interact: a better-borg-c carry that rescued seed 29
    killed seed 47 (better-borg-c#249, #255). A death fixture shows that a
    rule fires. Only a paired population comparison shows that it helps.
13. **Knowledge is carried over, code is not.** The C Borg's game knowledge
    (blow and spell damage, item values, prompt answers, store routines)
    is lifted with a `file:function:lines` citation at the pin. Its
    decision code is not translated.
14. **Equipment is valued by what it does.** Expected damage per turn
    (blows, to-hit, slays, criticals, the monster's AC) plus defence, from
    the character model. Identification incentives are kept apart and never
    invert a combat choice. *Evidence:* bbc D0011 wielded a Dagger over a
    Maul (about 7.6 against 21 damage per turn) because of an
    unidentified-weapon bonus and a per-blow weight (REDESIGN-LESSONS L10).

## Secondary goal Q: a query surface for language models

*Owner, 2026-11-11 (D12).* The Borg's judgement (danger, threats, the
tactical alternatives, the strategy's decision and its reasons, reserves,
equipment value) is exposed to language models through an MCP server,
`borg-mcp`, so a model can ask the Borg's questions about a game state and
get the Borg's answers, and so a model can **play** a hosted game through
the Borg's executor (play mode). The users are models explaining deaths
and making claims with evidence, people reading a death dossier, models
reviewing a strategy change, and model players. The design draft is
[QUERY-SURFACE.md](QUERY-SURFACE.md).

**What holds:**

1. **Secondary.** The primary goals (G0–G4) come first. Q never blocks a
   primary milestone, and no primary exit criterion depends on it.
2. **The measured Borg plays without a model.** The Borg's code never
   calls a model, and the zoo specimen is always the model-free Borg
   (principle 2, determinism). Query mode never sends keys. Play mode lets
   a model play a hosted game as a **separate arm**: its own name, the
   model and effort in the run record, every tool call logged, and every
   game replayable key for key from its record. The model chooses among
   executor actions; keys and prompts stay the executor's, and fair
   information (D3) and the exclusions (D5) bind the model as they bind
   the Borg.
3. **Same repository, separate crate.** `borg-mcp` is a workspace member
   that depends on the core; the core never depends on it, and nothing of
   it is linked into a game build the harness or the zoo measures (ours or
   the zoo's) or reaches the zoo contract. Q5's live host, if built, is its
   own binary and never a measured build.
4. **No new judgement in the server.** It calls the functions the Borg
   plays with, through one stable, versioned facade (`query`). A question
   that needs a new computation gets it in the core first.
5. **Diagnosis first.** The purpose is to improve the model-free Borg
   by explaining its deaths after the fact. Recorded runs, dossiers and
   fixtures come first; counterfactuals next; play mode last, optional.

**Roadmap** (owner, 2026-11-11: diagnosis first; tasks in PLAN.md):

| Stage | Delivers | Done when |
| --- | --- | --- |
| Q0 | Pilot, no code: a session diagnoses deaths from what dossiers already hold (`trace-tail.jsonl`, `params.json`, `record.json`) | A hit rate on the reference deaths with known explanations (`reference/deaths/` bbc and rs, and the cases written up in `docs/FIXTURES.md` and REDESIGN-LESSONS): the same deciding **turn** (those dossiers hold no think-level trace) and the same cause and alternative; a triage table of our own deaths, with the deciding think where the dossier's trace reaches it and the turn otherwise; draft fixtures for the clearest, not committed as tests; the tools the pilot missed, a longer trace among them |
| Q1 | The `query` facade in the core over replayed state; `harness/run.sh --record-state` | Facade tests on the decision fixtures and a recorded smoke run; replaying a run's thinks through the strategy reproduces every trace choice |
| Q2 | `borg-mcp` over stdio with the diagnosis tools: `load_run`, `seek`, `view`, `why`, `threats`, `danger_at`, `reserves`, `params`, `knowledge` | A model client loads a death dossier and cites a think; schemas checked in; CI runs the server's tests |
| Q3 | Counterfactuals: `responses`, `decide`, `what_if`, and `branch` (rerun the seed, take an alternative at a think, let the Borg continue, report what followed); claims and draft fixtures as outputs | `what_if` reproduces the death fixtures' alternatives; `branch` reproduces the original run when no alternative is given, and runs only in a build the zoo never gets |
| Q4 | The diagnosis workflow: evaluation on known deaths, triage of a zoo batch, review of strategy changes | The evaluation meets the hit-rate threshold (**open: the owner fixes the threshold and the cases counted before Q4 starts**, after Q0's numbers); a batch's triage and its draft fixtures and issues are reviewed and filed |
| Q5 | Play mode (optional; the owner decides after Q4): live hosting, `observe`, `options`, `act`, `autopilot` with hand-offs | A model plays the smoke seeds end to end, fully and in the hybrid; every game replays key for key from its record; no fairness or exclusion breach |

Q0 touches no code and may run beside the primary milestone once the owner
opens it. Q1 may start once M4 is merged, since the facade sits over M4's
threat model. Each stage from Q1 is a milestone with a review PR, like the
primary ones.

## Non-goals

- Parity with the C Borg or borg-rs. Neither is an oracle for our
  decisions. Controls and comparisons are borg-zoo's (D8); borg-rs is a
  reference to copy from (docs/SPEC.md §2).
- A model in the measured Borg's loop, or machine learning at the core.
  *A model may query the Borg's judgement, or play as a separate arm
  through play mode (secondary goal Q, D12); the Borg itself never calls
  a model.*
- Other engines (Neo Angband, variants) before the C 4.2.6 game is beaten.
- Fixing C Borg bugs. A C Borg defect we find is reported to the owner for
  routing to neo-angband-tracker.

## Owner decisions

**Accepted** (2026-11-09): the owner merged the milestone 0 review (#1)
with D2, D7 and D8 as amended by the review fixes (#2), and no other
change. A session does not reopen them (RULES 3); the owner may amend
them.

| # | Decision | Accepted |
| --- | --- | --- |
| D1 | What the reborn Borg is | **One substrate, a family of strategies, all tunable; the zoo decides** (above) |
| D2 | Engine and game | **Upstream Angband at `df767401`** (4.2.6 plus master; `f4f05914` from 2026-12-19; `57ec343de` until then; `c14fa18b` until 2026-12-06, #1591; `574b618c` until 2026-11-30, #724; `42cd156ac` until 2026-11-20, #724; `e473720` until 2026-11-14, #216), upstream's tree byte for byte (`engine/angband/`) with our declared patch series of harness hooks (docs/ENGINE.md). *Amended by docs/SPEC.md §3 (2026-11-09); it was borg-rs's tree until milestone E. Re-pinned to upstream `42cd156ac`, the commit borg-rs v12 plays, on 2026-11-14 (#216).* |
| D3 | Information level | **The C Borg's two channels, no more**: screen (message line, store header) plus the direct reads of spec §1.1. That includes **full monster race data** (`r_info`: spoiler knowledge, not learned lore), as the C Borg uses (REDESIGN-LESSONS L13 asks for this to be stated). Revisit only with a separate "fair-play" or lore-only profile, measured separately |
| D4 | Code reuse | **Copy, then own** (docs/SPEC.md §2): code from borg-rs or another allowed project may be copied once, recorded in docs/PROVENANCE.md, and is ours from then on; no dependency on any version of another Borg project. Decision code is new. C Borg knowledge is lifted with citations. *Amended 2026-11-09; it was "the substrate may reuse borg-rs code". Amended again 2026-11-14 (the repivot, docs/SPEC.md §2 amendment): borg-rs's decision core is vendored at a pin as `borg-core/`, selected by `BORG_CORE=borg-rs` (since #606 also by a run with no `BORG_CORE`: it is the default core; updated 2026-11-21, #816), and re-vendored on purpose (`scripts/borg-core-vendor.py`); our own core still depends on nothing of borg-rs, and track R (PLAN.md) re-expresses the vendored decisions in our domain.* |
| D5 | Excluded | Munchkin start and lunal mode (already decided); money scum, self scum, the formula language, `borg_worships_*`, cheat death and respawn inside the Borg (proposed) |
| D6 | Strategies by class | **One generic strategy with class profiles first**; a class gets its own strategy when evidence shows it needs a different structure |
| D7 | Objective | Primary endpoint and **observation and scoring rule** as above (exact boundary, all attempted runs, per class, computed by borg-zoo; *`tools/endpoint.py` until TE.7*); **G1 at T = 100,000, D = 5**; D, T and margins fixed before each comparison |
| D8 | Controls | **borg-zoo's** (docs/SPEC.md §6, owner 2026-11-09): the zoo chooses the Borgs ours is compared with, runs them and computes every statistic. *Owner, 2026-11-11: the controls run in the zoo's own experiments; this repository requests runs of its own Borg only.* This repository builds only our Borg, through the zoo contract (docs/ZOO-INTERFACE.md). *Until milestone E, same-frontend controls (`c-pristine`, `c-bbc-m7`) were built here.* |
| D9 | Workflow | **Milestones with a review PR. Track P amendment, owner 2026-11-15:** P task PRs merge into `track-p` after CI; milestone review happens on `track-p` before promotion to `main`. The owner chooses/runs the review and accepts it before merging or explicitly delegating the reviewed promotion. CI is not review approval; review fixes also go through `track-p`. For pre-rule P1–P3 already on main, owner acceptance of retrospective review #259 satisfies dependencies without a second runtime promotion; the reviewer recommendation alone is insufficient. New P work requires reviewed promotion. Other tracks retain their own authorized workflow; the historical/default flow is task PRs into `main`, then owner review from `main` to `reviewed`. Owner 2026-11-19, #638: in place of "chooses/runs the review", the owner names the reviewer and the session may run that owner-named review and post it on the PR (RULES 6), on track P and on the other tracks. |
| D10 | Compute | Identity and regression suites locally under `/tmp/angband-validation.lock`; population comparisons through borg-zoo on GitHub Actions, started by the owner |
| D11 | borg-agent, borg-runner | *Amended 2026-11-11:* **borg-agent is retired** as an input (owner: a failed experiment that would need a rebuild); its roles, model-played games and claims with evidence, move to secondary goal Q (D12). **borg-runner** (S15, added 2026-11-10), the accumulated knowledge of agent players: its reviewed claims are inputs to strategy and parameter design, with no dependency in code or on the plan's critical path |
| D12 | Query and play surface for models | **Secondary goal Q** (above, 2026-11-11, amended the same day): an MCP server, `borg-mcp`, a separate crate in this workspace. Its purpose is diagnosing the model-free Borg's deaths after the fact (Q0–Q4, owner 2026-11-11); query mode exposes the Borg's judgement read-only, and an optional play mode (Q5) lets a model play a hosted game through the executor as a separate arm. The measured Borg never calls a model; never on a primary milestone's critical path |
