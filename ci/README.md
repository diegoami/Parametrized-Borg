# ci/

*The CI container: one image, pinned, that every Linux job of
`.github/workflows/ci.yml` runs in and that runs locally with one command.*

## One GCC, one Rust

CI, the release and the zoo build with the same compilers:

| What | Version | Where it is pinned |
| --- | --- | --- |
| GCC (`cc`, `gcc`, `g++`, `cpp`) | 13.3.0, package `13.3.0-6ubuntu2~24.04.1` | `GCC_PACKAGE_VERSION` in `ci/Dockerfile`: the exact package the zoo's Ubuntu 24.04 runners have, and the release's (`release.yml`, job `linux`) |
| Rust (`rustc`, `cargo`, `rustfmt`, `clippy`) | 1.100.0 | `rust-toolchain.toml`, which rustup follows for every build in this repository (CI, the release, the zoo's runners, a local machine), and `RUST_VERSION` in `ci/Dockerfile` |

`ci/check-toolchain.sh` fails when `ci/Dockerfile` and
`rust-toolchain.toml` disagree; with `--tools` also when the `cc` and
`rustc` on PATH are not these. CI runs it in the container (jobs `rust`
and `engine`) and the release on its runner, so a runner image that moves
its GCC stops the release instead of shipping other games.

**The compiler decides the game** (harness/README.md, #855): the engine
draws random numbers inside function arguments, and GCC on x86-64
evaluates them right to left. GCC 16.2 with Rust 1.100.1 on Ubuntu 26.10
was checked to play the same games as every reference (2026-12-02), so
other versions are not known to play differently; but the zoo's games are
pinned to this GCC, and one toolchain leaves nothing to check.

## The rest of the image

| What | Version | Pinned by |
| --- | --- | --- |
| Ubuntu | 24.04, as the zoo's and the release's runners | the base image's digest |
| Ubuntu packages (cmake, X11, OpenSSL, libclang and clang 18, MinGW-w64 headers, python3, git, bc, gawk, ...) | as in the archive on 2026-12-01 | `APT_SNAPSHOT` (snapshot.ubuntu.com) |
| rustup | 1.29.3 | `RUSTUP_VERSION` (checksum checked) |
| bindgen | 0.73.2 | `BINDGEN_VERSION` (the version the bindings are generated with) |

The distribution's default `gcc` package is not installed; `clang` is
there only because bindgen needs it to find clang's own headers, and
`harness/build.sh` refuses it as the game's compiler (#855). The image
prints its tools, and every CI run logs them (job `image`):

```sh
ci/run.sh cat /etc/borg-ci-toolchain
```

## Reproducing CI locally

Docker on an x86-64 machine:

```sh
ci/run.sh cargo test --workspace --exclude borg-core
ci/run.sh harness/build.sh
ci/run.sh bash -c 'harness/suite.sh smoke harness/out/smoke && harness/diff --suite smoke --expect-impl rust harness/out/smoke harness/reference/smoke-borg-rs'
ci/run.sh            # a shell in the container
```

`ci/run.sh` mounts the checkout at its own path and runs as the calling
user. It builds CI's image from `ci/Dockerfile` on its first run, tagged
`borg-reborn-rs-ci:<tag>` (the tag is `ci/image-tag.sh`, the hash of the
file), and reuses it after; `CI_IMAGE_BUILD=1` always builds it, even over
an existing one; `CI_IMAGE=<name>` runs another image (a local test build).
`build/`, `target/` and `harness/out/` are the checkout's:
`harness/build.sh` starts a build directory over when the C compiler
differs from the one that configured it (CMake would keep the first), so
the host and the container each rebuild after the other. For a clean
reproduction, as CI starts from a clean checkout, use a fresh worktree;
`ci/run.sh` also mounts the repository's git directory, at its own path,
so that git (and `harness/identity.sh`, which `harness/build.sh` calls)
works in it:

```sh
git worktree add .worktrees/ci HEAD
.worktrees/ci/ci/run.sh harness/build.sh
```

## How CI uses it

There is no registry. Each job builds the image from `ci/Dockerfile`
with its layers from the Actions cache, then starts it as container `ci`
with the runner's work directory mounted at its own path
(`.github/actions/ci-container`). Job `image` runs first and writes the
layers to the cache, so the other jobs find all of them there; only a
changed `ci/Dockerfile` builds anything (about 3 minutes, once per run).
The jobs' run steps go through `ci/gha-shell.sh`, which runs each step's
script in the container with the runner's default `bash -e` (no pipefail)
in the step's directory; it passes on every variable the step sees (the
job's and step's `env:`, `GITHUB_ENV`'s, GitHub's), except the host's
`PATH`, `HOME`, user, shell and Rust toolchain location (`CARGO_HOME`,
`RUSTUP_*`). Actions (`uses:`) run on the runner, on the same files:
rust-cache and the ccache action keep working, because the container's
cargo downloads go to the runner's `~/.cargo` (mounted) and `CCACHE_DIR`
is under the mounted temp directory; ccache is in the image. No write
permission is needed, so a
fork's pull request runs the same checks, its own Dockerfile included.

## Moving a pin

GCC and Rust move together with the zoo, never on their own: a new GCC or
Rust here and not on the zoo's runners (or the reverse) builds other
binaries than the ones the zoo measures. Rust: `rust-toolchain.toml` and
`RUST_VERSION`, in one PR. GCC: `GCC_PACKAGE_VERSION` (and `GCC_MAJOR`),
with the snapshot that has it. The other pins: edit the `ARG` (or the
digest) in `ci/Dockerfile`; the tag changes with the file. Where to find
the versions:

- the Ubuntu image digest: `docker pull ubuntu:24.04` and
  `docker inspect --format '{{json .RepoDigests}}' ubuntu:24.04`;
- the snapshot: any `YYYYMMDDTHHMMSSZ` instant
  (`apt-get update --snapshot <it>`, then `apt-cache policy gcc-13`);
- Rust: `curl -s https://static.rust-lang.org/dist/channel-rust-stable.toml | grep -A1 '^\[pkg.rustc\]'`;
- rustup: `curl -s https://static.rust-lang.org/rustup/release-stable.toml`.

The PR runs the full CI in the new image. If the references differ, the
new toolchain plays other games: say so in the PR and keep the old pin
unless the owner decides to re-record (AGENTS.md, *Which core a run plays*).

## When the snapshot is down

`snapshot.ubuntu.com` can answer 502/503 for hours (2026-12-04, #1745). The
image build tries the snapshot three times, then falls back to the regular
archive and says `SNAPSHOT UNREACHABLE` in its log; the image records which
it used in `/etc/borg-ci-apt-source`. GCC's exact package version is still
demanded (the build fails if the archive no longer has it) and
`check-toolchain.sh` still checks the compilers, but the other packages are
then the archive's of the day, not the snapshot's. Once the layers are in the
Actions cache the build does not touch either again until `ci/Dockerfile`
changes. To rebuild from the snapshot only, re-run the `image` job when it is
up and clear the `ci-image` cache.

## Not in this image

- `release.yml` builds on its runner (Ubuntu 24.04, as the image), checked
  by `ci/check-toolchain.sh --tools`; its macOS (clang) and Windows (MSYS2
  GCC and Rust) packages use their platforms' compilers by design
  (docs/RELEASING.md).
- `pr-base.yml` runs only a Python script on the runner.
- borg-zoo builds on its own Ubuntu 24.04 runners, with this GCC; when it
  builds this repository, rustup follows `rust-toolchain.toml`.
