## 2026-12-02: CI in a pinned container, one GCC and one Rust (owner request, no issue)

The owner asked for a standard, reproducible CI container (Ubuntu, Rust,
GCC) so that a CI result reproduces directly, first preferring the latest
versions, then (after the Ubuntu version turned out not to matter for
play) asking that GCC and Rust be the same everywhere.

### What was done

- `ci/Dockerfile`: Ubuntu 24.04 by digest, the packages by an Ubuntu
  archive snapshot (2026-12-01), **GCC 13.3.0 at the exact package the
  zoo's runners and the release build with** (`13.3.0-6ubuntu2~24.04.1`,
  borg-zoo's fullgame-watch skill) as `cc`/`gcc`/`g++` (the default `gcc`
  package is not installed), **Rust 1.100.0**, the zoo's pinned Rust
  (13 of its workflows use `dtolnay/rust-toolchain@1.100.0`), rustup
  1.29.3 (checksum checked), bindgen 0.73.2. `clang` is in it only because
  bindgen needs it to find clang's headers (the Windows layouts fail on
  `stdbool.h` without it); `bc` and `gawk` because the runner image had
  them and `harness/suite.sh` uses `bc`.
- `rust-toolchain.toml` pins Rust 1.100.0 for every rustup build of the
  repository: CI, the release, the zoo's runners (also its
  `rust-toolchain@stable` workflows), a local machine.
- `ci/check-toolchain.sh` fails when `ci/Dockerfile` and
  `rust-toolchain.toml` disagree, and with `--tools` when the `cc` or
  `rustc` on PATH are not the pinned ones. CI runs it in the container
  (`rust`, `engine`); the release's `linux` job on its runner, so a runner
  image that moves its GCC stops the release.
- `ci.yml`: a job `image` tags the image with the hash of `ci/Dockerfile`
  (`ci/image-tag.sh`), builds and pushes it to ghcr.io only when that tag
  does not exist; `rust`, `engine` and `recorder` run in it (`container:`).
  The rust-toolchain, apt-install and bindgen-cache steps are gone. Steps
  keep the runner's default shell (`bash -e`, no pipefail). In a container
  `runner.temp` is the host's path, so artifact paths use `CI_TEMP`.
- `ci/run.sh` runs any command locally in the same image; `ci/README.md`
  says how to reproduce CI and how to move a pin (GCC and Rust only
  together with the zoo).

### What was found

Checked locally in the image (built from the same Dockerfile, against the
live archive instead of the snapshot, which was too slow through this
session's proxy; the same packages, GCC at the pinned exact version):

- the rust job's commands: fmt, clippy, both test commands, the unit tests
  of scripts/ and tools/, citations, `import-deaths --check`,
  `generate.sh --check` and engine/tests with `ENGINE_UPSTREAM_REQUIRED=1`;
- the engine job's play checks: the build, smoke twice, and `harness/diff`
  against `smoke-rust`, `smoke-borg-rs`, `smoke-exact-rust` and, with the
  test build, the full suite against `full-rust`: no difference, and
  `check-perception.py` 0 differences over 45 full runs.
- The first version of the image (Ubuntu 26.10, GCC 16.2.0, Rust 1.100.1)
  passed the same checks: those versions play the same games too. The pin
  is the zoo's toolchain because the zoo's games are pinned to it, not
  because another plays differently.

Not checked locally: the rest of the engine job (fixtures from
borg-cemetery, reconcile-deaths, the rerun, the zoo contract) and the
recorder job; and on GitHub: the ghcr.io push and pull, the container
credentials, the `CI_TEMP` artifact paths and rustup following
`rust-toolchain.toml` on the release's runner. The first PR run checks
the CI part; the release part is checked at the next release.

### What is left, and owner decisions

- The zoo: its `rust-toolchain@stable` workflows build this repository
  with 1.100.0 now (rustup follows `rust-toolchain.toml`); its other
  builds (C Borg, borg-rs) are its own. Building in this image there too
  would pin its GCC as well; the zoo's decision.
- Windows packages build with MSYS2's own Rust, which ignores
  `rust-toolchain.toml`; macOS follows it through rustup.

### Review fixes (PR #1717, review of bb2c4135)

- The image did not build on GitHub: the snapshot is HTTPS only and the
  base image has no CA certificates (my local check had injected a CA,
  which hid it). `ca-certificates` and `openssl` now come first from the
  image's own archive (HTTP, signature-checked) at the release pocket's
  versions, which never change; verification stays on.
- `ci/run.sh` mounts the checkout at its own path and, in a linked
  worktree, the repository's git directory too (git, and so
  `harness/identity.sh`, failed in one before); `CI_IMAGE_BUILD=1` now
  rebuilds over an existing image; `CI_IMAGE` runs a local test image.

### Codex review fixes (PR #1717, review of 1a1b967e)

- No registry any more: a fork's pull request could not push a changed
  Dockerfile's image, and a private package made pulling depend on access.
  Each job builds the image from the Actions cache
  (`.github/actions/ci-container`; job `image` fills the cache) and runs
  its steps in it through `ci/gha-shell.sh` (`docker exec`, the step's
  directory, GitHub's and the steps' variables passed on by name). The
  work directory is mounted at its own path, so `runner.temp` is right
  again and `CI_TEMP` is gone. `ci/run.sh` builds the image locally.
- `release.yml` runs `ci/check-toolchain.sh` only at a ref that has it, so
  a dispatch of an older tag or commit builds as before.
- `harness/build.sh` starts a build directory over when the C compiler
  (path and version, `compiler.txt`) differs from the one that configured
  it: CMake keeps the first compiler, so a host build followed by a
  container build (or the reverse) built with the wrong one while
  BUILD_ID named the other. Checked: host, container, host again in one
  worktree reconfigure with `/usr/bin/cc`, `/usr/local/bin/cc`,
  `/usr/bin/cc`. A build directory from before this change is rebuilt
  once.
- Checked locally: `ci/gha-shell.sh` against the image (variables passed
  and kept out, multi-line values, `GITHUB_ENV` writes, exit codes, no
  pipefail). The release change is checked at the next release.
