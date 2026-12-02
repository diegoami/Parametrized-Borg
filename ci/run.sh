#!/usr/bin/env bash
# Run a command in the CI container (ci/README.md), with this checkout
# mounted at /work and as the calling user, so that it sees what CI sees:
#   ci/run.sh cargo test --workspace --exclude borg-core
#   ci/run.sh harness/build.sh
#   ci/run.sh                     # a shell
# The image is the one CI uses: tagged with the hash of ci/Dockerfile,
# pulled from ghcr.io when CI has published it, built locally otherwise
# (CI_IMAGE_BUILD=1 always builds it). build/, target/ and harness/out/
# are the checkout's: a run here rebuilds what the host built (another
# compiler), and the reverse. For a clean reproduction, run it in a fresh
# worktree (git worktree add .worktrees/ci HEAD).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TAG=$("$ROOT/ci/image-tag.sh")
REMOTE="ghcr.io/diegoami/borg-reborn-rs-ci:$TAG"
IMAGE="$REMOTE"
if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
    if [ "${CI_IMAGE_BUILD:-0}" = 1 ] || ! docker pull -q "$REMOTE" >/dev/null 2>&1; then
        echo "ci/run.sh: building $IMAGE from ci/Dockerfile" >&2
        docker build -t "$IMAGE" "$ROOT/ci" >&2
    fi
fi
TTY=()
[ -t 0 ] && [ -t 1 ] && TTY=(-it)
[ $# -gt 0 ] || set -- bash
exec docker run --rm "${TTY[@]}" --user "$(id -u):$(id -g)" -e HOME=/tmp \
    -v "$ROOT:/work" -w /work "$IMAGE" "$@"
