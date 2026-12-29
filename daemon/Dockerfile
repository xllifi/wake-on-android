FROM rust:1-slim-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src

RUN cargo build --release

FROM debian:bookworm-slim

COPY --from=builder /app/target/release/wol-daemon /usr/local/bin/wol-daemon

ENV WOL_CONFIG=/etc/wol-daemon/config.toml
ENTRYPOINT ["/usr/local/bin/wol-daemon"]
