## 2026-12-02: CI in a pinned container (owner request, no issue)

The owner asked for a standard, reproducible CI container (Ubuntu, Rust,
GCC), preferring the latest versions, so that a CI result reproduces
directly.

### What was done

- `ci/Dockerfile`, all pinned at the latest release when pinned: Ubuntu
  26.10 by digest, the packages by an Ubuntu archive snapshot
  (2026-12-01), GCC 16.2.0 as `cc`/`gcc`/`g++` (the default `gcc` package
  is not installed), Rust 1.100.1 with rustfmt and clippy (rustup 1.29.3,
  checksum checked), bindgen 0.73.2. `clang` is in it only because bindgen
  needs it to find clang's headers (the Windows layouts fail on
  `stdbool.h` without it); `bc` and `gawk` because the runner image had
  them and `harness/suite.sh` uses `bc`.
- `ci.yml`: a job `image` tags the image with the hash of `ci/Dockerfile`
  (`ci/image-tag.sh`), builds and pushes it to ghcr.io only when that tag
  does not exist; `rust`, `engine` and `recorder` run in it (`container:`).
  The rust-toolchain, apt-install and bindgen-cache steps are gone. Steps
  keep the runner's default shell (`bash -e`, no pipefail). In a container
  `runner.temp` is the host's path, so artifact paths use `CI_TEMP`.
- `ci/run.sh` runs any command locally in the same image; `ci/README.md`
  says how to reproduce CI and how to move a pin.

### What was found

Checked locally in the image (built from the same Dockerfile, but against
the live archive instead of the snapshot, which was too slow through this
session's proxy; the same release a day later):

- the rust job's commands: fmt, clippy, both test commands, the unit tests
  of scripts/ and tools/, citations, `import-deaths --check`,
  `generate.sh --check` (libclang 22 generates the committed bindings
  byte for byte) and engine/tests with `ENGINE_UPSTREAM_REQUIRED=1`;
- the engine job's play checks: the build (`cc=` GCC 16.2.0,
  `arg_order=rtl`), smoke twice, and `harness/diff` against `smoke-rust`,
  `smoke-borg-rs`, `smoke-exact-rust` and, with the test build, the full
  suite against `full-rust`: **no difference**, and `check-perception.py`
  0 differences over 45 full runs. The new toolchain plays the same games.

Not checked locally: the rest of the engine job (fixtures from
borg-cemetery, reconcile-deaths, the rerun, the zoo contract) and the
recorder job; and on GitHub: the ghcr.io push and pull, the container
credentials and the `CI_TEMP` artifact paths. The first PR run checks them.

### What is left, and owner decisions

- `release.yml` keeps Ubuntu 24.04 runners: its Linux package must run on
  24.04 (`linux-clean`), which a binary linked against 26.10's glibc would
  not. Building releases in the container needs an older base for them.
- Ubuntu 26.10 is an interim release (supported to mid-2027); the pins
  keep it reproducible after that (digest, snapshot), but moving to the
  next release is a pin change. 26.04 LTS with GCC 15.2 is the
  conservative alternative.
- The zoo builds with its own runners' toolchain; whether it should use
  this image is the zoo's decision.
- A GHCR package created by a workflow is private by default: the jobs pull
  it with the workflow token, but `ci/run.sh` can only pull it if the
  owner makes the package public (otherwise it builds the image locally).
