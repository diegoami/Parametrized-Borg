#!/usr/bin/env bash
# The shell of CI's run steps (ci.yml: shell: bash ci/gha-shell.sh {0}):
# runs the step's script with `bash -e` (the runner's own default: no
# pipefail) in container `ci`, started by .github/actions/ci-container, in
# the step's directory. The workspace and the runner's temp directory are
# mounted at the same paths. The variables a step can see are passed on by
# name: GitHub's (GITHUB_*, RUNNER_*, CI) and the ones the steps set
# (BORG_*, ENGINE_*, ANGBAND_*); the host's PATH, HOME, CARGO_HOME and the
# like stay outside, so the image's own apply.
set -euo pipefail
pass=()
while IFS= read -r name; do
    pass+=(-e "$name")
done < <(compgen -e | grep -E '^(GITHUB_|RUNNER_|BORG_|ENGINE_|ANGBAND_|CI$)' || true)
exec docker exec -w "$PWD" "${pass[@]}" ci bash -e "$1"
