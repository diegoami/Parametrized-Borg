#!/usr/bin/env python3
"""Fail a pull request into `main` that belongs on a track branch (#1382).

Track R work goes to `feature/track-r` (AGENTS.md); a P task PR merged into
`main` by mistake (#1370) had to be carried back by a sync PR. Track P's
integration branch `track-p` was retired on 2026-12-20 (#1802): P work has
no branch until the owner opens `track-p2` for a next release, so a P PR
into `main` is flagged with that, not with a retarget. A PR into `main` is
flagged when it changes `borg-core/`, or when the issue it closes is
labelled `track:P` or `track:R` (closed, or named as "Part of #N", "Refs
#N" and the like), unless its head is itself a track branch of this
repository (a promotion or a sync) or it carries the `base-main-ok` label.

    check-pr-base.py PR_NUMBER      # reads the PR with the gh CLI; exit 1 when flagged
"""
import json
import re
import subprocess
import sys

TRACK_BRANCHES = {'track-p2': 'track-p2', 'feature/track-r': 'feature/track-r'}
TRACK_LABEL_BASE = {'track:P': 'track-p2', 'track:R': 'feature/track-r'}
# `track-p` was retired on 2026-12-20 (#1802). `track-p2` exists only once
# the owner opens the next release's Track P work, so no PR is told to
# retarget to it before then.
UNOPENED_BASES = {'track-p2'}
CORE_PREFIX = 'borg-core/'
ESCAPE_LABEL = 'base-main-ok'
# "Closes #N", "Part of #N", "Refs #N", "Task #N": the issue the PR works on.
ISSUE_REF = re.compile(r'\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|part of|refs?|task|issue)\s+#(\d+)', re.I)


def referenced_issues(body):
    return sorted({int(n) for n in ISSUE_REF.findall(body or '')})


def violation(base, head, pr_labels, files, issue_labels, cross_repo=False):
    """The message that explains what is wrong, or None when the PR may go to `base`."""
    # a fork's branch named track-p is not the track branch
    if base != 'main' or (head in TRACK_BRANCHES and not cross_repo) or ESCAPE_LABEL in pr_labels:
        return None
    wanted = sorted({TRACK_LABEL_BASE[l] for l in issue_labels if l in TRACK_LABEL_BASE})
    reasons = []
    if wanted:
        reasons.append('the issue it closes is labelled ' + ', '.join(
            l for l in sorted(issue_labels) if l in TRACK_LABEL_BASE))
    if any(f.startswith(CORE_PREFIX) for f in files):
        reasons.append('it changes ' + CORE_PREFIX)
        wanted = wanted or ['track-p2', 'feature/track-r']
    if not reasons:
        return None
    advice = []
    open_bases = [b for b in wanted if b not in UNOPENED_BASES]
    if open_bases:
        advice.append('retarget it to ' + ' or '.join(open_bases)
                      + ' (gh pr edit <n> --base <branch>)')
    if any(b in UNOPENED_BASES for b in wanted):
        advice.append('Track P work has no branch to retarget to (`track-p` was retired '
                      'on 2026-12-20, #1802; `track-p2` opens only when the owner starts '
                      "the next release's work), so ask the owner first")
    return (f'This PR targets main, but {" and ".join(reasons)}: '
            + '; '.join(advice)
            + f'; or add the `{ESCAPE_LABEL}` label if main is intended.')


def gh(*args):
    return subprocess.run(['gh', *args], check=True, capture_output=True, text=True).stdout


def main(argv):
    pr = argv[1]
    info = json.loads(gh('pr', 'view', pr, '--json',
                         'baseRefName,headRefName,labels,closingIssuesReferences,isCrossRepository,body'))
    base, head = info['baseRefName'], info['headRefName']
    labels = [l['name'] for l in info['labels']]
    if base != 'main':
        return 0
    files = gh('api', '--paginate', f'repos/{{owner}}/{{repo}}/pulls/{pr}/files',
               '--jq', '.[].filename').split()
    issue_labels = set()
    numbers = {r['number'] for r in info['closingIssuesReferences']}
    numbers.update(referenced_issues(info['body']))
    for number in sorted(numbers):
        try:
            issue = json.loads(gh('issue', 'view', str(number), '--json', 'labels'))
        except subprocess.CalledProcessError as exc:
            if 'Could not resolve to an issue' not in (exc.stderr or ''):
                raise  # a network, rate-limit or auth error must not pass the PR
            continue  # a number that is no issue of this repository
        issue_labels.update(l['name'] for l in issue['labels'])
    message = violation(base, head, labels, files, issue_labels, info['isCrossRepository'])
    if message:
        print(f'::error::{message}')
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
