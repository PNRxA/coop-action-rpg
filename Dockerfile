# syntax=docker/dockerfile:1
# Relay server image (only the `coop-server` binary; the game client is not built here).
#
#   docker build -t coop-server .
#   docker run --rm -p 7777:7777 coop-server
#
# Configuration: COOP_BIND (default 0.0.0.0), COOP_PORT (default 7777), RUST_LOG (default info).
# See docs/HOSTING.md.

FROM rust:1-bookworm AS build
WORKDIR /src
# rust-toolchain.toml is left out on purpose: it would make rustup download another toolchain
# (+ clippy/rustfmt) instead of using the image's.
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p coop-server \
    && cp target/release/coop-server /coop-server

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /coop-server /usr/local/bin/coop-server
ENV COOP_BIND=0.0.0.0 \
    COOP_PORT=7777 \
    RUST_LOG=info
EXPOSE 7777
# `docker stop` sends SIGTERM: the server closes every connection cleanly and exits.
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/coop-server", "--healthcheck"]
ENTRYPOINT ["/usr/local/bin/coop-server"]
