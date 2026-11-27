# syntax=docker/dockerfile:1
# Built from the repository root by `just cross`, which writes the archives of the Linux and the
# Windows app of `just linux-release` and `just windows-release` to target/release

# The stages build in parallel, each with its own cache of the downloaded crates

# Windows app, cross-compiled with MinGW on the builder's own platform, without emulation
FROM --platform=$BUILDPLATFORM rust:1 AS windows

# MinGW also builds SQLite for Windows
RUN apt-get update \
    && apt-get install --yes --no-install-recommends gcc-mingw-w64-x86-64 zip \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-gnu

WORKDIR /usr/src/paceless
COPY . .

# Sync server the app uses, e.g. `sync.example.com`
ARG PACELESS_SERVER=sync.paceless.one
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=cargo-windows \
    --mount=type=cache,target=/usr/src/paceless/target,id=paceless-windows \
    cargo build --release --locked --package paceless --target x86_64-pc-windows-gnu \
    && version=$(cargo pkgid --package paceless | sed 's/.*@//') \
    && mkdir /out \
    && zip --junk-paths "/out/Paceless-$version-windows-x86_64.zip" target/x86_64-pc-windows-gnu/release/paceless.exe

# Linux app for the target platform, on Debian 12, so it runs with glibc 2.36 and newer
FROM rust:1-bookworm AS linux

# Slint needs them on Linux
RUN apt-get update \
    && apt-get install --yes --no-install-recommends libfontconfig1-dev libxkbcommon-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/paceless
COPY . .

ARG PACELESS_SERVER=sync.paceless.one
ARG TARGETPLATFORM
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=cargo-$TARGETPLATFORM \
    --mount=type=cache,target=/usr/src/paceless/target,id=paceless-$TARGETPLATFORM \
    cargo build --release --locked --package paceless \
    && version=$(cargo pkgid --package paceless | sed 's/.*@//') \
    && mkdir /out \
    && tar --create --gzip --file "/out/Paceless-$version-linux-$(uname -m).tar.gz" --directory target/release paceless

# only the archives
FROM scratch
COPY --from=windows /out/ /
COPY --from=linux /out/ /
