# ci/

*The CI container: one image, pinned, that every Linux job of
`.github/workflows/ci.yml` runs in and that runs locally with one command.*

## What it holds

| What | Version | Pinned by |
| --- | --- | --- |
| Ubuntu | 26.10, the latest release | the base image's digest |
| Ubuntu packages (cmake, X11, OpenSSL, libclang and clang 22, MinGW-w64 headers, python3, git, ...) | as in the archive on 2026-12-01 | `APT_SNAPSHOT` (snapshot.ubuntu.com) |
| GCC (`cc`, `gcc`, `g++`, `cpp`) | 16.2.0, the latest release | `GCC_VERSION` and the snapshot; the distribution's default `gcc` package is not installed; `clang` is there only for bindgen, and `harness/build.sh` refuses it (#855) |
| Rust (`rustc`, `cargo`, `rustfmt`, `clippy`) | 1.100.1, the latest stable | `RUST_VERSION`, through rustup `RUSTUP_VERSION` (checksum checked) |
| bindgen | 0.73.2 | `BINDGEN_VERSION` (the version the bindings are generated with) |

The image prints them, and every CI run logs them (job `image`):

```sh
ci/run.sh cat /etc/borg-ci-toolchain
```

**The compiler decides the game** (harness/README.md, #855): GCC on
x86-64 evaluates call arguments right to left, as the references and the
zoo's games assume, whatever its version. A change of compiler or Rust
version is still checked like any change of play: CI's smoke diffs against
`harness/reference/` fail if the games differ.

## Reproducing CI locally

Docker on an x86-64 machine:

```sh
ci/run.sh cargo test --workspace --exclude borg-core
ci/run.sh harness/build.sh
ci/run.sh bash -c 'harness/suite.sh smoke harness/out/smoke && harness/diff --suite smoke --expect-impl rust harness/out/smoke harness/reference/smoke-borg-rs'
ci/run.sh            # a shell in the container
```

`ci/run.sh` mounts the checkout at `/work` and runs as the calling user.
It uses CI's own image, `ghcr.io/diegoami/borg-reborn-rs-ci:<tag>` (the tag
is `ci/image-tag.sh`, the hash of `ci/Dockerfile`), and builds it from
`ci/Dockerfile` when it cannot pull it (`CI_IMAGE_BUILD=1` always builds).
`build/`, `target/` and `harness/out/` are the checkout's: the container
rebuilds what the host built and the reverse. For a clean reproduction, as
CI starts from a clean checkout, use a fresh worktree:

```sh
git worktree add .worktrees/ci HEAD
```

## How CI uses it

Job `image` computes the tag; when ghcr.io has no image with it (a PR that
changed `ci/Dockerfile`), it builds and pushes it. Jobs `rust`, `engine` and
`recorder` then run in it (`container:`). Nothing is installed at run time.

## Moving a pin

Edit the `ARG` (or the digest) in `ci/Dockerfile`, with the date in its
comment; the tag changes with the file. Latest versions:

- the Ubuntu image digest: `docker pull ubuntu:<release>` and
  `docker inspect --format '{{json .RepoDigests}}' ubuntu:<release>`;
- the snapshot: any `YYYYMMDDTHHMMSSZ` instant
  (`apt-get update --snapshot <it>`);
- Rust: `curl -s https://static.rust-lang.org/dist/channel-rust-stable.toml | grep -A1 '^\[pkg.rustc\]'`;
- rustup: `curl -s https://static.rust-lang.org/rustup/release-stable.toml`.

The PR runs the full CI in the new image. If the smoke references differ,
the new toolchain plays other games: say so in the PR and keep the old pin
unless the owner decides to re-record (AGENTS.md, *Which core a run plays*).

## Not in this image

- `release.yml` keeps the runner's Ubuntu 24.04: its Linux package must
  run on Ubuntu 24.04 (job `linux-clean`), and a binary built against
  26.10's glibc would not.
- `pr-base.yml` runs only a Python script on the runner.
- borg-zoo builds with its own runners' compiler (docs/ZOO-INTERFACE.md).
