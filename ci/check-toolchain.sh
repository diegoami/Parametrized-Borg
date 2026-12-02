#!/usr/bin/env bash
# One GCC and one Rust (ci/README.md): fail unless ci/Dockerfile and
# rust-toolchain.toml name the same Rust, and, with --tools, unless the
# compilers on PATH (cc, rustc) are exactly the pinned ones. CI runs it in
# its container and on the release's Linux runner.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
arg() { sed -n "s/^ARG $1=//p" "$ROOT/ci/Dockerfile"; }
gcc_pkg=$(arg GCC_PACKAGE_VERSION)
rust_docker=$(arg RUST_VERSION)
rust_file=$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$ROOT/rust-toolchain.toml")
fail=0
[ -n "$gcc_pkg" ] && [ -n "$rust_docker" ] || { echo "check-toolchain: no GCC_PACKAGE_VERSION or RUST_VERSION in ci/Dockerfile" >&2; exit 2; }
if [ "$rust_docker" != "$rust_file" ]; then
    echo "check-toolchain: ci/Dockerfile has Rust $rust_docker, rust-toolchain.toml $rust_file" >&2; fail=1
fi
if [ "${1:-}" = --tools ]; then
    cc_line=$(cc --version | head -1)
    rustc_line=$(cd "$ROOT" && rustc --version)
    # e.g. "cc (Ubuntu 13.3.0-6ubuntu2~24.04.1) 13.3.0"
    case "$cc_line" in *"($gcc_pkg)"* | *"(Ubuntu $gcc_pkg)"*) ;; *)
        echo "check-toolchain: cc is '$cc_line', not GCC $gcc_pkg" >&2; fail=1 ;; esac
    case "$rustc_line" in "rustc $rust_file "*) ;; *)
        echo "check-toolchain: rustc is '$rustc_line', not $rust_file" >&2; fail=1 ;; esac
    [ "$fail" = 1 ] || echo "check-toolchain: $cc_line; $rustc_line"
fi
exit "$fail"
