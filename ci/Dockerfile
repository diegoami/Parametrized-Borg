# The CI container (ci/README.md): every Linux CI job of ci.yml runs in
# this image, and `ci/run.sh` runs any command in it locally, so a CI
# result reproduces with one command on any x86-64 machine with Docker.
#
# Everything is pinned, at the latest release of each when pinned
# (2026-12-02): the base image by digest, the Ubuntu packages by an
# archive snapshot (snapshot.ubuntu.com), the compiler by its major
# version, Rust and bindgen by exact version. Changing a pin changes the
# image's tag (the hash of this file) and is checked by CI like any other
# change; a new compiler can play other games (harness/README.md, #855),
# which the smoke references catch.

# Ubuntu 26.10, the latest release.
ARG UBUNTU_IMAGE=docker.io/library/ubuntu:26.10@sha256:29ac5e68db830ab61b7d77c1ffdb78c73f0631de88a5d77bf4399868f64f38dd
FROM ${UBUNTU_IMAGE}

# The package lists as they were at this instant, whenever the image is built.
ARG APT_SNAPSHOT=20261201T000000Z
# GCC 16 (16.2.0 at the snapshot), the latest GCC release; cc, gcc, g++ and cpp are it.
ARG GCC_VERSION=16
# The latest stable Rust, through the latest rustup.
ARG RUST_VERSION=1.100.1
ARG RUSTUP_VERSION=1.29.3
# The bindgen CI's bindings check uses (engine/bindings/generate.sh).
ARG BINDGEN_VERSION=0.73.2

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8 \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

# gcc-N and g++-N only, never the distribution's default `gcc` package,
# so that cc, gcc and g++ are one GCC. The rest: the engine build (cmake,
# X11, OpenSSL), the bindings check (libclang; clang, from which bindgen
# learns clang's own headers, without which the Windows layouts lack
# stdbool.h; the MinGW-w64 headers), the harness and its checks (python3,
# git, curl, xz, bc, gawk as on the runner image, ...).
RUN apt-get update -qq --snapshot "${APT_SNAPSHOT}" \
 && apt-get install -y -qq --no-install-recommends --snapshot "${APT_SNAPSHOT}" \
      gcc-${GCC_VERSION} g++-${GCC_VERSION} cpp-${GCC_VERSION} libc6-dev binutils make cmake pkg-config \
      libx11-dev libssl-dev libncurses-dev \
      libclang-dev clang mingw-w64-x86-64-dev \
      python3 git curl ca-certificates xz-utils zstd gzip bzip2 zip unzip file patch less procps util-linux bc gawk \
 && for t in gcc g++ cpp; do ln -sf "/usr/bin/$t-${GCC_VERSION}" "/usr/local/bin/$t"; done \
 && ln -sf /usr/local/bin/gcc /usr/local/bin/cc \
 && ln -sf /usr/local/bin/g++ /usr/local/bin/c++ \
 && ! dpkg-query -W -f='${Status}' gcc 2>/dev/null | grep -q 'ok installed' \
 && rm -rf /var/lib/apt/lists/*

# Rust, by exact version, with the components CI checks with.
RUN curl -fsSL --retry 3 -o /tmp/rustup-init \
      "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/x86_64-unknown-linux-gnu/rustup-init" \
 && curl -fsSL --retry 3 -o /tmp/rustup-init.sha256 \
      "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/x86_64-unknown-linux-gnu/rustup-init.sha256" \
 && echo "$(cut -d' ' -f1 /tmp/rustup-init.sha256)  /tmp/rustup-init" | sha256sum -c - \
 && chmod +x /tmp/rustup-init \
 && /tmp/rustup-init -y -q --no-modify-path --profile minimal \
      --default-toolchain "${RUST_VERSION}" --component rustfmt,clippy \
 && rm /tmp/rustup-init /tmp/rustup-init.sha256 \
 && cargo install -q bindgen-cli --version "${BINDGEN_VERSION}" --locked \
 && rm -rf "${CARGO_HOME}/registry" "${CARGO_HOME}/git" \
 && chmod -R a+rwX "${CARGO_HOME}" "${RUSTUP_HOME}"

# The checkout is mounted with another owner (the runner's, or the local
# user's): git accepts it.
RUN git config --system --add safe.directory '*'

# What the image holds, for the logs and for ci/README.md.
RUN printf '%s\n' "$(. /etc/os-release && echo "$PRETTY_NAME")" "$(cc --version | head -1)" \
      "$(rustc --version)" "$(cargo --version)" "$(bindgen --version)" "$(cmake --version | head -1)" \
      "$(python3 --version)" > /etc/borg-ci-toolchain \
 && cat /etc/borg-ci-toolchain
