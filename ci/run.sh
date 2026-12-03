#!/usr/bin/env bash
# Run a command in the CI container (ci/README.md), with this checkout
# mounted at its own path and as the calling user, so that it sees what CI
# sees:
#   ci/run.sh cargo test --workspace --exclude borg-core
#   ci/run.sh harness/build.sh
#   ci/run.sh                     # a shell
# The image is the one CI uses: tagged with the hash of ci/Dockerfile,
# pulled from ghcr.io when CI has published it, built locally otherwise.
# CI_IMAGE_BUILD=1 always builds it; CI_IMAGE=name runs another image (a
# local test build). In a linked worktree (git worktree add), the
# repository's git directory is mounted too, at its own path, so that git
# works in the container. build/, target/ and harness/out/ are the
# checkout's: a run here rebuilds what the host built and the reverse.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TAG=$("$ROOT/ci/image-tag.sh")
REMOTE="ghcr.io/diegoami/borg-reborn-rs-ci:$TAG"
IMAGE="${CI_IMAGE:-$REMOTE}"
if [ -z "${CI_IMAGE:-}" ]; then
    if [ "${CI_IMAGE_BUILD:-0}" = 1 ]; then
        build=1
    elif docker image inspect "$IMAGE" >/dev/null 2>&1 || docker pull -q "$IMAGE" >/dev/null 2>&1; then
        build=0
    else
        build=1
    fi
    if [ "$build" = 1 ]; then
        echo "ci/run.sh: building $IMAGE from ci/Dockerfile" >&2
        docker build -t "$IMAGE" "$ROOT/ci" >&2
    fi
fi
MOUNTS=(-v "$ROOT:$ROOT")
# A linked worktree's .git is a file naming a directory under the main
# repository's .git: mount that common directory where the file says.
COMMON=$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)
case "$COMMON" in
    "" | "$ROOT"/*) ;;
    *) MOUNTS+=(-v "$COMMON:$COMMON") ;;
esac
TTY=()
[ -t 0 ] && [ -t 1 ] && TTY=(-it)
[ $# -gt 0 ] || set -- bash
exec docker run --rm "${TTY[@]}" --user "$(id -u):$(id -g)" -e HOME=/tmp \
    "${MOUNTS[@]}" -w "$ROOT" "$IMAGE" "$@"
