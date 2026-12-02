#!/usr/bin/env bash
# The CI image's tag: the first 16 hex digits of ci/Dockerfile's SHA-256.
# The workflow and ci/run.sh both use it, so one file names one image.
set -euo pipefail
sha256sum "$(cd "$(dirname "$0")" && pwd)/Dockerfile" | cut -c1-16
