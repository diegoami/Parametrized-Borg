# Rules

These hold for every session working on this repository, local or cloud,
whatever the model.

## Owner and scope

**Early alpha** (owner, 2026-11-25). Move fast and accept breaking changes
when they simplify the project or help us learn faster. We have no user
base to maintain yet. Skip compatibility work whose only purpose is to
support hypothetical existing users. Keep recorded evidence reproducible
and use the owner review gate for integration.

1. **Track P integrates on `track-p`, never directly on `main`** (owner,
   2026-11-15; branch spelling confirmed as `track-p`). A session creates P
   task branches from `track-p`, targets task PRs at `track-p`, and merges
   them there after CI is green and the owner says the review is done
   (rule 1a). CI success is not review approval. At each
   milestone, stop and open the review/promotion PR **`track-p` → `main`**,
   pinned to an exact commit. The owner chooses the reviewer; the session
   may launch that reviewer, which posts its review on the PR (rule
   6). Findings are fixed
   through PRs into `track-p`. Only after the milestone review is
   accepted and CI is green does the owner merge that promotion, or
   explicitly delegate that reviewed merge. A session never promotes P to
   `main` under the generic task-merge permission. Do not integrate the
   next P milestone before this review gate, unless the owner explicitly
   changes the gate. Close completed P task issues explicitly after their
   `track-p` merge, linking the PR/commit (GitHub closing keywords normally
   wait for the default branch). Other tracks must not use a closed P task
   to bypass its review gate by carrying unreviewed P changes onto `main`.
   **Other tracks retain their own authorized workflow**; absent a track
   exception, a session merges task PRs into `main` after green CI and the
   owner's word that the review is done (rule 1a), and leaves milestone
   review PRs (`main` → `reviewed`) to the owner.
   **`track-p` retired (owner, 2026-12-20, #1802).** `track-p` was synced
   with `main` (#1799, merge `9ecea1b6c`) and deleted together with every
   branch made from it; the tips `main` does not contain are tags
   `retired/<branch>`. Track P has no integration branch: when the owner
   opens calibration work for a next release it runs on **`track-p2`**,
   created from `main`, and this rule and rules 1a and 1b apply to
   `track-p2` in place of `track-p`. Until then P issues wait and no
   session starts P work on `main`.
1a. **No merge before the owner says the review is done** (owner,
   2026-11-17, after #496 was merged while under review). Every PR, on
   every track and into any branch, waits for the owner to say its review
   is done (or to say "merge it"). Green CI, an owner's choice of values or
   an earlier "set it in a PR" are not that. When CI is green, the session
   says so and asks; it does not merge. A PR the owner said is under review
   is never merged by a session.
   **Merging once the owner has said so** (owner, 2026-11-29, #1506: the
   merge was refused by the rules of `track-p`). A protected branch can
   require more than green CI on the PR head: `track-p` requires
   `engine-full` on a branch that is up to date with it. This is for a
   **task branch**. A pinned promotion (rule 1, for example `track-p` →
   `main`) is the reviewed head itself: the session never updates it, and
   any change to it goes back through review. After the owner's word on a
   task branch the session:
   1. merges the base into the PR branch (never a rebase or a force-push)
      and, when the merge moved lines in `borg-core/`, runs
      `scripts/check-param-citations.py --fix`;
   2. runs the quick checks on the result (CI's `cargo` commands, and the
      task's own checks), reads the diff they leave, **commits only the
      intended changes** (the citation refresh) and pushes, so that CI
      receives the files that were tested. Any other change, generated output
      or an edit the fixer should not have made, is not committed: it goes to
      the owner under the last paragraph;
   3. waits for every check on the resulting head (its three `engine-full`
      shards run at once, about five minutes in all);
   4. merges with a merge commit pinned to that head
      (`gh api -X PUT repos/<owner>/<repo>/pulls/<n>/merge -f
      merge_method=merge -f sha=<head>`). `track-p` requires the branch to be
      up to date (`main` does not): if the base advanced while the checks
      ran and GitHub refuses the merge for that reason, repeat steps 1 to 4
      on the new head. Any other refusal is diagnosed, not retried;
   5. closes the task issue by hand after a `track-p` merge (rule 1),
      removes the worktree (rule 5a) and unsubscribes from the PR.

   A base merge that conflicts, or whose result needs more than step 1's
   refresh, is reported to the owner, not resolved by guessing.
1b. **Keep `track-p` current with `main`.** It applied until `track-p` was
   retired (owner, 2026-12-20, #1802), and applies to `track-p2` when the
   owner opens that branch. After merging a PR into
   `main`, the session that merged it checks whether its new tip is already
   in `track-p` and owns the sync PR if needed. Check again before merging P
   work, pinning a P promotion review, or pinning a Track P Zoo release
   candidate:

   ```sh
   git fetch origin main track-p
   git merge-base --is-ancestor origin/main origin/track-p
   ```

   If the ancestry check fails, merge `main` into a branch based on
   `track-p` and open a dedicated PR targeting `track-p`. Preserve both
   branches' changes, wait for CI and the owner's approval under rule 1a,
   and merge with a merge commit so that `main` stays in the ancestry.
   Finish the sync before merging more P work or pinning a new candidate.
   If a milestone review is already pinned, keep its reviewed commit fixed
   and tell the owner about the drift before promotion. Retain rule 1's
   promotion gate.
2. Scope comes from [docs/GOALS.md](docs/GOALS.md), [PLAN.md](PLAN.md) and
   the task issues of the current GitHub milestone.
   **Work only inside the current milestone.** Work outside them waits
   for the owner. The secondary track Q (GOALS D12) has its own
   milestones; a session works on one only when the owner opens it, and
   never in the same PR as primary work. A session that finds a goal or
   a task wrong says so in its PR or in its handover note (rule 5b), and
   goes on with the rest.
3. The owner's decisions (GOALS.md, *Owner decisions*, once confirmed) are
   not reopened by a session. A session may report evidence against one.

Pre-rule dependency exception: P1–P3 were already on `main` at `8351f0a3`.
For those milestones, owner acceptance of the retrospective review #259
satisfies the P review dependency; a second runtime promotion is unnecessary.
A reviewer recommendation alone is not owner acceptance. New P work still
requires the reviewed `track-p` → `main` promotion. This clarification does
not undo other-track work already authorized before the gate.

## Git and GitHub

4. No AI attribution trailers in commits or PR bodies: no `Co-Authored-By`
   lines for a model and no "Generated with" footers.
5. One task issue per PR, on a branch named `task/Tn.m-short-name`; the PR
   says `Closes #N`. A branch may start from an unmerged one; the PR then
   says "stacked on #n". Each PR writes its handover note (rule 5b). Mark the issue
   `in progress` when you start, so two sessions never take the same task. Never amend
   published commits, force-push `main`, `track-p` or `reviewed`, or move tags.
5a. **Every task works in its own git worktree** (owner, 2026-11-18, after
   #539's commits reached `main` unreviewed: another session switched the
   shared checkout to `main` while that work was uncommitted). Several
   sessions run in this repository at once, so the main checkout is shared:
   use it only to read and to fetch. Start a task with
   `git worktree add .worktrees/<name> -b <branch> origin/<base>`, where
   `<branch>` is rule 5's name (`task/Tn.m-short-name`) and `<base>` is
   `track-p` for a P task (rule 1), `feature/track-r` for R, and `main` for general tasks (`.worktrees/` is the
   ignored directory for them, as in better-borg-c and borg-rs); do every
   edit, build, commit and push there. Before each commit check
   `git branch --show-current`, and push with an explicit refspec
   (`git push origin HEAD:refs/heads/<branch>`), never a bare `git push`.
   Never switch branches, merge, reset or stash in a checkout another
   session may be using. Remove the worktree (`git worktree remove`) once
   its PR is merged; if it refuses because of leftover files, check that
   nothing there is worth keeping, then use `git worktree remove --force`.
5b. **Handover notes go in [`docs/handover/`](docs/handover/README.md), one
   file per task** (owner, 2026-11-18, #580: every PR prepended its entry to
   `docs/HANDOVER.md`, so any two open PRs conflicted there and each merge
   of main cost a CI run). A task writes its note as a new file,
   `docs/handover/YYYY-MM-DD-<issue>-<short-name>.md` (the day the PR opens,
   the task issue's number, rule 5's short name), and later commits of the
   same PR change only that file. Never edit another task's note, and never
   add to `docs/HANDOVER.md`: its entries up to 2026-11-18 are the archive.
   A note says what was done, what was found, what is left (each item an
   issue) and anything the owner has to decide. To learn where the work
   stands, read the newest notes first (`ls -r docs/handover/`), then the
   archive.
6. **Reviews happen at milestones, not per task.** When a milestone's last
   task is merged, the session stops and opens the review PR (PLAN.md).
   For P, the task merges into `track-p` and the review precedes promotion
   to `main` (RULES 1); the older `main` → `reviewed` flow does not authorize
   direct P task merges into `main`.
   **The owner chooses the reviewer** (owner, 2026-11-09; owner, 2026-11-19,
   #638). For every review (a milestone review, a re-review, a review of a
   spec or a plan) the session writes the review prompt, pinned to an exact
   commit, and posts it on the PR it reviews — on its issue, when what is
   reviewed has no PR. **The owner then names the reviewer**: a session
   does not pick one, and it does not post a review before the owner has
   named the reviewer. The session may then **launch that review**: it
   launches the reviewer the owner named, with the prompt as posted on the
   PR and nothing else from its own context; a session never reviews its
   own work in its own context. If the prompt changes after the owner has
   named the reviewer, it is posted again before the review runs. If the
   named reviewer cannot run, the session says so and asks the owner; it
   does not substitute another. The session may also give the prompt to
   the owner to run.
   **The reviewer posts its own review** (owner, 2026-11-22: reviewers
   kept returning findings in chat). The reviewer the owner named, however
   it was launched (the owner, a model, a session the owner asked to review,
   a tool),
   posts the finished review on the PR it reviews, or on the issue when
   what is reviewed has no PR, through whatever write path it has: `gh`
   (`gh pr comment <number> --repo <owner>/<repo> --body-file <file>`, or
   `gh issue comment` for an issue), a connected GitHub App or connector,
   or an MCP GitHub server. It posts a **conversation comment**, never a
   GitHub review body (it does not show in the PR's comment list) and
   never *approve* or *request changes* (they would read as the owner's
   verdict and cannot be deleted). The comment is headed with the reviewer
   the owner named (model and tool), where the owner named it, the pinned
   commit and the head at review time (and which of the two the findings
   cover, when they differ). The reviewer answers with the comment's URL.
   Findings returned only in chat are not a delivered review. A reviewer
   with no write path at all says so in the first line of its answer and
   gives the full review, or the owner ran the review and has not posted
   it; only then does the session post it, unedited and headed the same
   way, saying that it relays the named reviewer's review: a relayed review
   is the named reviewer's, and counts. The session never posts a second
   copy of a review already on the PR. Either way the review is on the PR
   (or issue) it reviews, so the findings and the pin travel with the code.
   Posting it is not the owner's acceptance (rule 1a).
   **Every review prompt the session writes** says this in its first
   lines, with the exact command for its PR (number and `--repo` filled
   in) and the other write paths, and repeats the command at its end.
   A review posted before the owner named the reviewer, or not written by
   the named reviewer (a relay as above is), does not count: the session
   says so at once in a comment beside it, posts the pinned prompt if it is
   missing, and tells the owner; the owner-named review then runs as
   normal. A review the session launches is still the owner's choice of
   reviewer: a milestone review is done by the owner or by a model of a
   **different family** from the one that wrote most of the milestone, and
   the review PR names both. When the review arrives, the session processes
   its findings.
7. Other repositories (angband/angband, neo-angband-tracker, better-borg-c,
   borg-rs, borg-zoo) are **read only**, at pinned commits
   ([pins.json](pins.json)). Nothing is pushed or merged there. A session
   may open **issues**, and keep its own issues up to date, on borg-zoo,
   borg-rs, better-borg-c and neo-angband-tracker, when the
   owner asks or when this repository needs a change there. It follows
   that repository's own conventions and links the issue in the handover.
   Anything else needed there, or a C Borg defect found here, is described
   in the handover for the owner to route. angband/angband stays off limits
   (RULES 8). (Owner decision, 2026-11-09, applied after the M1 review.)
8. No posts to angband/angband or any other upstream project or forum.

## Play and evidence

9. **The game is not changed.** The engine tree, `engine/angband/`, is
   upstream `df767401` byte for byte (a test checks it). Our only changes are
   the declared patch series of `engine/patches/` (docs/ENGINE.md): harness
   hooks under `#ifdef BORG_HARNESS` or `USE_BORGH`, applied to a copy at
   build time, each shown not to change the game with the guards off. Birth
   options are the game's defaults. The owner approved shipping the native
   C Borg alongside PBorg in #1288 (docs/SPEC.md §6).
10. **Determinism.** Seed, build and profile reproduce a game's key stream.
    The Borg thinks with its own RNG and never moves the game's. Wall time
    never affects play. Decisions never iterate over unordered containers.
11. **Fair information** (GOALS D3): the Borg reads only what the C Borg
    reads. Every engine read goes through the engine boundary and is listed
    there.
12. **Every natural death of a measured run is recorded in borg-cemetery**,
    with the actual source, build, implementation, configuration, inputs and
    lineage. The Cemetery owns incident/death analysis, saved or constructed
    scenarios and behavioral/counterfactual trial reports. Source repositories
    keep code/tests, checksum-pinned fixture references and brief validation
    summaries with canonical links; do not publish duplicate gameplay reports
    or new validation dossiers here. Existing docs/deaths/ is historical, not
    a destination for new evidence. Changes to that retained archive require
    explicit source-qualified migration and integrity checks.
    A measured run includes harness runs, suites, CI and zoo cells. CI may use
    temporary registries/artifacts, but retained comparisons must point to
    canonical Cemetery evidence; never weaken missing-death checks or compare
    a temporary registry only against itself. An unchanged game is not a new
    death (owner, 2026-11-16, #464): a death is recorded when the Cemetery
    retains one with the same start (implementation, seed, race, class,
    save; owner, 2026-11-17: not borg.txt or flags) and the same key stream,
    from any build. A new
    package is needed only when the game changes: another key stream, or
    the same keys from another start. BORG_DEATH_RECORDS_DIR selects
    isolated working storage, not a different owner for permanent reports.
    Watched/recorded incidents may have unknown birth seeds; preserve their
    recordings and saved states without inventing a measured seed identity.
    Original player/mixed recordings and working saves may stay in
    player-cemetery, linked by the canonical case. Case-specific alternative
    plays and scenario trials belong to Cemetery. Replays, reloads and branches
    of one life never inflate independent counts. Test-feature/fabricated
    scenarios are explicitly labelled and kept apart from natural measured
    deaths. Original published hashes and historical records are preserved.
12a. **Post requested death diagnostics on the ticket at hand** (owner,
    2026-11-24, #1186). When asked to diagnose a death with an identified
    ticket, post the findings as a comment on that ticket before reporting
    back in chat. State what the evidence establishes, what the replay
    verified, and the results of any tested alternatives. Include suggestions
    supported by the evidence and link the canonical Cemetery case when
    available (rule 12).
13. **Every run counts.** Stalls, timeouts, crashes and harness failures are
    reported, never dropped and never relabelled as deaths. Never weaken a
    seed list, a cap, a timeout or an assertion to get a green result.
14. **No claim of improvement** without a prespecified endpoint, a sized
    comparison and a confirmation suite (borg-zoo's rule). Sealed seed sets
    stay sealed until the owner opens them.
15. **No exploits** (GOALS D5): no munchkin start, lunal mode, money or self
    scum, stair-scumming, or cheat death inside the Borg.
16. **Knowledge is lifted, decision code is not.** Formulas, tables, key
    sequences and prompt answers taken from the C Borg cite
    `file:function:lines` at the engine pin (`df767401`; citations made at `f4f05914`, `57ec343de`, `c14fa18b` or `574b618c` stand where the line did not move). The **Angband Strategy Manual**
    (S14) and the **official user manual** under `docs/strategy/` are
    the first reference for how the game behaves: read the relevant chapter
    before designing a rule, then check every number it gives in
    `engine/angband/` (`src/` or `lib/gamedata/`) and cite the engine there.
    Code copied from another project is recorded once in
    docs/PROVENANCE.md and is ours from then on (docs/SPEC.md §2). The
    decision layer (strategy) is new code.

## Files and machines

17. Heavy local runs (builds of the engine, suites, cohorts) take the shared
    lock: `flock /tmp/angband-validation.lock <command>`. Watch and log long
    runs, and never kill another session's job.
18. Build output, saves, raw run directories and large logs are not
    committed here. Publish curated gameplay reports/dossiers in
    borg-cemetery; source commits keep their pinned references (RULES12).
19. No secrets in the repository or in run records.
20. Population experiments run through borg-zoo and are started by the
    owner (they hold the account's Actions capacity for hours).
    **Every comparison of settings or builds over a set of starts goes to
    borg-zoo** (owner, 2026-11-20: "add a rule to always use the zoo for such
    tasks"). The session pushes the code (a scratch branch is fine), then
    files a request issue in diegoami/borg-zoo with the exact commit, the
    arms as `borg_param_*` overrides on the shipped `harness/pborg.yaml`, the
    runs and what it wants back (borg-zoo#510 is a model); a zoo session
    dispatches it. Local games are for checking named cases (a death
    replayed by seed, before and after a switch), builds and smoke, not for
    cohorts: no local arm of more than a few dozen games without the
    owner's word. A local number given for direction says so, and never
    replaces the zoo's.

## Moving sources

21. **Every source moves** (owner, 2026-11-08): angband, the C Borgs,
    borg-rs, borg-runner, the specification, the zoo and the death reports.
    Every session starts with `python3 scripts/refresh-sources.py` and reads
    what it reports, new deaths first. Each milestone starts with a
    `--update` PR that moves the pins and refreshes `reference/` and the
    death index; a task may also do one when it needs a newer source. Pin
    moves are their own PRs, never mixed with other work. Since 2026-11-21
    (owner, #816) this repository is the central place for our Borg
    documentation. Our documents, including those moved from our other
    repositories (the strategy manual, the C Borg documents and fixes, the
    core's design), live in `docs/` and are ours to change; only copies of
    what a live tool still produces or reads stay in `reference/`, never
    edited (`scripts/check-reference.py`). Other authors' documents (the
    game's manual, the original C Borg's) stay untouched where they are
    (docs/DOCUMENTATION-MAP.md).
22. **Baselines are exact.** A comparison names exact zoo specimens and
    builds, never "latest"; comparisons are borg-zoo's (docs/SPEC.md §6). A
    change to the engine's patch series, the frontend or the build is a
    dedicated PR, reproduces the references or explains every difference
    (docs/SPEC.md §10), and starts a new measurement baseline; results stay
    with the build they ran on.
23. **Lifted knowledge is watched.** Formulas, tables and key sequences
    lifted from a C Borg cite `file:function:lines` in the form the
    refresh report recognises, so a later fix to that function in
    better-borg-c or borg-rs is reported and reviewed.

## The query surface (secondary goal Q, owner 2026-11-11)

24. **The measured Borg plays without a model.** The Borg's code never
    calls a model, and the zoo specimen is always the model-free Borg. The
    core never depends on `borg-mcp` (docs/QUERY-SURFACE.md), and nothing of
    it is linked into a game build the harness or the zoo measures (ours or
    the zoo's) or reaches the zoo contract; Q5's live host, if built, is its
    own binary and never a measured build. Query
    mode never sends keys, and a live query never changes `keys.log`. A
    game played by a model through play mode is a **separate arm**: never
    named or reported as the Borg, with the model, its effort and every
    tool call in the run record, and replayable key for key.
25. **The server has no judgement of its own.** Every answer comes from a
    function the Borg plays with, through the versioned `query` facade.
    A new computation goes into the core first, with its own task and
    tests. A change to a report type or a tool schema bumps
    `query::VERSION`. In play mode the model chooses only among executor
    actions; keys and prompts are the executor's, and rules 11 (fair
    information) and 15 (no exploits) bind the model as they bind the
    Borg. A model-played death is recorded like any other (rule 12),
    under its own arm.

## Owner recorder integration, 2026-11-14

Task #210 permits the standalone angband-recorder crate and its versioned
BORG_RECORDING hooks on the generated engine copy. This supplements rule 9's
guard list for the optional recorder only; engine/angband remains pristine,
and the normal harness explicitly disables the recorder. The dependency is
sealed in recorder-pin.json and linked through our existing Rust library.
No strategy, default frontend flags or measured baseline changes are implied.

## Guided debugging sessions (owner, 2026-11-15)

26. **Debug reported play from preserved runtime evidence.** For an
    owner-requested guided session, the agent prepares and starts a
    recorder-enabled game with a named character, private session files,
    the exact executable/settings/starting save preserved and a core
    decision trace. Follow
    [docs/GUIDED-DEBUGGING.md](docs/GUIDED-DEBUGGING.md). The owner reports
    the unexpected behaviour and saves if the game responds; the agent
    finds and verifies the save, preserves the incident, and attempts
    reproduction itself. A save alone does not preserve the Borg's
    in-memory state or the actions leading to the problem. Keep the
    recording and original evidence intact, reproduce in a separate
    directory with the original build first, and state whether replay
    actually verified. If saving fails or the game hangs, capture the live
    evidence before closing it; do not require a successful save to begin
    diagnosis. Never claim a character was recovered or a cause established
    from a filename, an old save, or static code inspection alone. Fixes
    get a bounded reproduction/regression check. Recorder defects are
    fixed through PRs in `diegoami/angband-recorder`, not by silently
    patching the vendored recorder or adding consumer engine workarounds;
    adopting a recorder update here is a separate pin-update change.
    For supported recorded builds, retain recent living native checkpoints
    and periodic older saves with the run in player-cemetery; record the
    actual retention settings/capability. Never claim an older recorder
    supports rolling saves just because environment variables were set.
    Use recorded-frame viewing and the nearest earlier copied checkpoint
    for fast incident work, proving original-build reproduction separately
    from a fresh-Borg counterfactual. A save does not restore Borg memory.
    Watched sessions retain rule 12's distinction from measured runs;
    publishing recordings is a
    separate owner request.

## Inventory and shopping

27. **Use reserves for minimum readiness and curves for additional supplies.**
    A reserve can protect enough stock for a trip. Keep valuing useful
    copies above it at diminishing rates. The Borg may buy and carry
    more when the extra supply is worth the gold, pack space, and weight
    and fits the applicable limits. Apply this to torches, healing, Phase
    Door, food, and other replenishable supplies. When investigating an
    inventory problem, check offers, purchases, and departure stock at
    both low and ample budgets before proposing a new reserve.

## Shipping

28. **A fix ships on, in the PR that makes it** (owner, 2026-11-28: "we do
    not have time to wait for zoo ... we have no customers or rollouts").
    A change that fixes an observed defect sets its switch on in
    `harness/pborg.yaml` in the same PR. A session does not ship it off
    until a zoo comparison, and does not open a follow-up to turn it on
    later. This overrides the "shipped off" gate for such fixes in PLAN.md
    (P8, P9). Rule 14 still governs what the PR *claims*: it says the
    effect is not measured, and claims no improvement. Compile the switch
    at its shipped value and document the setting for the earlier play
    so the Zoo can compare both values (rule 20). A new behaviour that fixes no observed defect
    still waits for the owner's word.
