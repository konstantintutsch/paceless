# syntax=docker/dockerfile:1
# Built from the repository root, the backend needs the shared crate of the workspace
# Cross-compiled with xx on the builder's own platform for the target platform, without emulation
FROM --platform=$BUILDPLATFORM tonistiigi/xx:1.6.1 AS xx

FROM --platform=$BUILDPLATFORM lukemathwalker/cargo-chef:latest-rust-1-alpine AS chef

COPY --from=xx / /

# install build dependencies
# clang and lld cross-compile, curl downloads the Swagger UI while building utoipa-swagger-ui
RUN apk add --no-cache clang lld pkgconf curl

# build dynamically linked binary
ENV RUSTFLAGS="-C target-feature=-crt-static"

WORKDIR /usr/src/paceless

# compute dependency recipe
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder

# install the build dependencies of the target platform
ARG TARGETPLATFORM
RUN xx-apk add --no-cache musl-dev gcc libpq-dev

# build dependencies, cached until a Cargo.toml or Cargo.lock changes
COPY --from=planner /usr/src/paceless/recipe.json recipe.json
RUN xx-cargo chef cook --release --locked --package backend --recipe-path recipe.json

# build from source
COPY . .
RUN xx-cargo build --release --locked --package backend \
    && cp "target/$(xx-cargo --print-target-triple)/release/backend" /usr/local/bin/backend \
    && xx-verify /usr/local/bin/backend

# run the tests, only built with `--target test` on the platform the tests run on
FROM builder AS test
RUN xx-cargo test --release --locked --package backend --package shared

# create minimal image
FROM alpine:3.22

# install runtime dependencies and the Docker Compose health check dependency
RUN apk add --no-cache libpq libgcc curl

COPY --from=builder /usr/local/bin/backend /usr/local/bin/backend

ENV RUST_LOG=info
CMD ["backend"]
