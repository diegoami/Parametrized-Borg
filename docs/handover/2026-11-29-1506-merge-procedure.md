## 2026-11-29: The merge procedure goes into RULES 1a (#1506)

The owner said "merge it when CI is green, but cannot you write that in the
rules of ours" while #1506 was open.

## Found

- The merge of #1506 into `track-p` was refused: "Required status check
  `engine-full` is expected". `track-p` has two required-check rules, and the
  second (`engine-full`) is strict: the branch must be up to date with
  `track-p`, and `engine-full` must pass on that head. The first merge
  attempt was on a head that was green but behind (`mergeable_state:
  behind`).
- Merging `track-p` into the PR branch moved lines in `borg-core/`, so
  `scripts/check-param-citations.py` reported 14 wrong citations, in files
  `track-p` itself changed. `--fix` cleared them, and a restore of
  `track-p`'s own lines kept the diff to the task's parameter.

## Done

- RULES 1a gains the procedure a session follows once the owner has said
  the review is done: merge the base in, quick checks, push, wait for every
  check, merge with a merge commit pinned to the checked head, close the task
  issue after a `track-p` merge, remove the worktree, unsubscribe.
- Rule 1a itself is unchanged: green CI is still not the owner's word. The
  owner chose this form (the procedure only) over making "merge when green" a
  standing instruction or merging on a posted review.

- From a review of the PR: the procedure is scoped to task branches (a
  pinned promotion is the reviewed head and is never updated by a session);
  the commit of the fixer's changes is explicit and limited to the intended
  citation refresh (#1506 needed a separate citation commit, and had to
  restore lines the fixer moved), so CI receives what was tested; and a
  refusal because the base advanced during the wait, which only `track-p`
  enforces, sends the session back to step 1 for the new head, while any
  other refusal is diagnosed.

## Left

- Nothing. There is no task issue for this change; it came from the
  owner's message on #1506.
