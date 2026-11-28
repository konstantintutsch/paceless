# syntax=docker/dockerfile:1
# Built from the repository root, the web app is the app crate built for the browser
# WebAssembly runs on every platform, so it is built on the builder's own, without emulation
FROM --platform=$BUILDPLATFORM rust:1 AS builder

# clang builds SQLite for WebAssembly, rsvg-convert renders the icons
RUN apt-get update \
    && apt-get install --yes --no-install-recommends clang librsvg2-bin \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown
RUN curl --proto '=https' --tlsv1.2 -sSfL "https://github.com/trunk-rs/trunk/releases/download/v0.22.1/trunk-$(uname -m)-unknown-linux-gnu.tar.gz" \
    | tar xz -C /usr/local/bin

WORKDIR /usr/src/paceless
COPY . .

# Sync server the web app offers, e.g. `sync.example.com`, none by default
ARG PACELESS_SERVER
ENV TRUNK_SKIP_VERSION_CHECK=true
RUN cd web && trunk build --release=true

# serve the files
FROM caddy:2-alpine

COPY web/Caddyfile /etc/caddy/Caddyfile
COPY --from=builder /usr/src/paceless/web/dist /srv
