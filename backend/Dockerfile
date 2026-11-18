# syntax=docker/dockerfile:1
# Built from the repository root, the backend needs the shared crate of the workspace
FROM lukemathwalker/cargo-chef:latest-rust-1-alpine AS chef

# install build dependencies
# curl downloads the Swagger UI while building utoipa-swagger-ui
RUN apk add --no-cache libpq-dev curl

# build dynamically linked binary
ENV RUSTFLAGS="-C target-feature=-crt-static"

WORKDIR /usr/src/paceless

# compute dependency recipe
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder

# build dependencies, cached until a Cargo.toml or Cargo.lock changes
COPY --from=planner /usr/src/paceless/recipe.json recipe.json
RUN cargo chef cook --release --locked --package backend --recipe-path recipe.json

# build from source
COPY . .
RUN cargo build --release --locked --package backend \
    && cp target/release/backend /usr/local/bin/backend

# run the tests, only built with `--target test`
FROM builder AS test
RUN cargo test --release --locked --package backend --package shared

# create minimal image
FROM alpine:3.22

# install runtime dependencies and the Docker Compose health check dependency
RUN apk add --no-cache libpq libgcc curl

COPY --from=builder /usr/local/bin/backend /usr/local/bin/backend

ENV RUST_LOG=info
CMD ["backend"]
