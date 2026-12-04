## 2026-12-04: The CI container on track-p (owner request, follows #1717)

#1717 (the pinned CI container, one GCC and one Rust) merged into `main`;
the owner asked for it on `track-p` too. This note covers the sync; the
design is in [2026-12-02-ci-container.md](2026-12-02-ci-container.md).

### What was done

- `main` merged into a branch from `track-p` (only #1717 was missing).
  `release.yml`, `harness/build.sh` and `AGENTS.md` merged cleanly.
- `ci.yml` conflicted: `track-p` has its own CI (rust-cache, ccache, the
  engine split into `engine-reborn`, `engine-borg-rs`, sharded
  `engine-full-shard` and the aggregators `engine`, `engine-full`, a
  scoped `recorder`). Its file was kept and the container applied to it:
  job `image`; `rust`, `engine-reborn`, `engine-borg-rs`,
  `engine-full-shard` and `recorder` run in the container
  (`needs: image`, `ci/gha-shell.sh`), without their Rust-toolchain and
  apt steps or the bindgen cache; `ci/check-toolchain.sh --tools` before
  the rust checks and before both engine builds. `engine-scope` and the
  aggregators stay on the runner (Python and git only).
- For `track-p`'s caches: ccache is in the image; the container's cargo
  registry and git directories are the runner's `~/.cargo/registry` and
  `~/.cargo/git` (mounted), which rust-cache restores and saves; and
  `ci/gha-shell.sh` now passes every variable except the host's own
  (`PATH`, `HOME`, user, shell, `CARGO_HOME`, `RUSTUP_*`, ...), since
  `track-p`'s steps set `SHARD`, `CCACHE_*`, `CMAKE_C_COMPILER_LAUNCHER`
  and `CARGO_*`. Checked locally against the image.

### What is left, and owner decisions

- These three changes (ccache, the cargo mounts, the wider variable pass)
  are `track-p`'s until its next promotion to `main`, where they replace
  `main`'s narrower versions; `main`'s CI does not need them.
- rust-cache computes its key on the runner, with the runner's rustup
  following `rust-toolchain.toml` (1.100.0, the container's).
