# syntax=docker/dockerfile:1
FROM rust:1-slim-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release && cp /app/target/release/wol-daemon /wol-daemon

FROM debian:bookworm-slim

COPY --from=builder /wol-daemon /usr/local/bin/wol-daemon

ENV WOL_CONFIG=/etc/wol-daemon/config.toml
ENTRYPOINT ["/usr/local/bin/wol-daemon"]
