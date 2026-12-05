#!/usr/bin/env bash
# Build the Rust Borg on our own integration (docs/SPEC.md §3.6; task TE.4).
#   BORG_IMPL=rust harness/build.sh       -> build/rust/game/angband
#   BORG_TEST_FEATURES=F harness/build.sh -> build/rust-test/ (test builds)
#   BORG_X11=ON / BORG_GCU=ON also build the X11 / curses frontend (watching)
# The zoo calls this script by name and reads build/<impl>/game/angband and
# build/<impl>/BUILD_ID (docs/ZOO-INTERFACE.md). BORG_IMPL defaults to rust,
# the only implementation built here (docs/SPEC.md §6). Prints the binary.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMPL="${BORG_IMPL:-rust}"
[ "$IMPL" = rust ] || { echo "build.sh: BORG_IMPL must be rust (docs/SPEC.md §6), not '$IMPL'" >&2; exit 2; }
BUILD="$ROOT/build/$IMPL"
TEST_FEATURES="${BORG_TEST_FEATURES:-}"
[ -z "$TEST_FEATURES" ] || BUILD="$ROOT/build/$IMPL-test"
mkdir -p "$ROOT/build"
ID="$ROOT/harness/identity.sh"
rm -f "$BUILD/BUILD_ID"
# A build directory configured from another source (borg-rs's tree before
# TE.4) is replaced, not reused.
if [ -f "$BUILD/CMakeCache.txt" ] && ! grep -qx "CMAKE_HOME_DIRECTORY:INTERNAL=$ROOT/engine" "$BUILD/CMakeCache.txt"; then
    rm -rf "$BUILD"
fi
# ... and so is one configured with another C compiler (#1717 review): CMake
# keeps the compiler it first found, whatever cc is now, while BUILD_ID
# records the current one. A build in the CI container (ci/run.sh) and one
# on the host share build/: each replaces the other's.
COMPILER="$(command -v "${CC:-cc}" 2>/dev/null || true) $("${CC:-cc}" --version 2>/dev/null | head -1)"
if [ -f "$BUILD/CMakeCache.txt" ] && [ "$(cat "$BUILD/compiler.txt" 2>/dev/null)" != "$COMPILER" ]; then
    rm -rf "$BUILD"
fi
# #855: the compiler decides the game. The engine draws random numbers in
# function arguments, whose order C leaves to the compiler: the references
# and the zoo's games are right to left's (GCC on x86-64); a left-to-right
# build (clang, any arm64 compiler) plays other games from the same seed.
# Refused unless BORG_ALLOW_OTHER_GAMES=1 says that is what is wanted (the
# macOS release); BUILD_ID records the order either way.
ARG_ORDER=$("$ROOT/harness/arg-order.sh") || { echo "build.sh: cannot probe the C compiler's argument order (harness/arg-order.sh)" >&2; exit 1; }
if [ "$ARG_ORDER" != rtl ] && [ "${BORG_ALLOW_OTHER_GAMES:-0}" != 1 ]; then
    echo "build.sh: ${CC:-cc} evaluates call arguments $ARG_ORDER (left to right): this build would play other games than" >&2
    echo "  harness/reference/ and the zoo from the same seed (#855). Use GCC on x86-64, or set BORG_ALLOW_OTHER_GAMES=1." >&2
    exit 2
fi
SRC_BEFORE=$("$ID" source-hash "$IMPL")
cmake -S "$ROOT/engine" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    -DSUPPORT_BORG_RECORDING=OFF -DBORG_FEATURES="$TEST_FEATURES" -DSUPPORT_X11="${BORG_X11:-OFF}" \
    -DSUPPORT_GCU="${BORG_GCU:-OFF}" >"$BUILD.cmake.log" 2>&1 || {
    cat "$BUILD.cmake.log"; exit 1; }
printf '%s\n' "$COMPILER" > "$BUILD/compiler.txt"
# #823/#824: whichever generator CMake chose (Make here, Ninja under MSYS2),
# with as many jobs as the machine has (no nproc on macOS).
JOBS=$(nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 2)
cmake --build "$BUILD" -j"$JOBS" >"$BUILD.make.log" 2>&1 || {
    tail -50 "$BUILD.make.log"; exit 1; }
BIN="$BUILD/game/angband"
# Windows: the executable is angband.exe (MSYS2 also answers for the name
# without .exe, which other tools then cannot open).
[ ! -e "$BIN.exe" ] || BIN="$BIN.exe"
SRC_AFTER=$("$ID" source-hash "$IMPL")
if [ "$SRC_BEFORE" != "$SRC_AFTER" ]; then
    echo "build inputs changed during the build; no BUILD_ID written" >&2; exit 1
fi
ELF_IMPL=$("$ID" binary-impl "$BIN")
if [ "$ELF_IMPL" != rust ]; then
    echo "$BIN reads as implementation '$ELF_IMPL', expected 'rust'" >&2; exit 1
fi
if [ -n "$(git -C "$ROOT" status --porcelain 2>/dev/null)" ]; then DIRTY=yes; else DIRTY=no; fi
{
    echo "impl=$IMPL"
    echo "pborg_config=yaml"
    echo "git_rev=$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || echo unknown)"
    echo "git_dirty=$DIRTY"
    echo "inputs_dirty=$("$ID" inputs-dirty "$IMPL")"
    echo "source_sha256=$SRC_AFTER"
    echo "engine_upstream=$(sed -n 's/^commit=//p' "$ROOT/engine/UPSTREAM")"
    echo "binary=$BIN"
    echo "binary_sha256=$(sha256sum < "$BIN" | cut -d' ' -f1)"
    # The compiler is part of what plays (#824: clang and GCC order the
    # engine's random draws in function arguments differently).
    echo "cc=$(${CC:-cc} --version 2>/dev/null | head -1)"
    echo "arg_order=$ARG_ORDER"
    echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"
    echo "built_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    [ -z "$TEST_FEATURES" ] || echo "test_features=$TEST_FEATURES"
} > "$BUILD/BUILD_ID.tmp"
mv "$BUILD/BUILD_ID.tmp" "$BUILD/BUILD_ID"
echo "$BIN"
