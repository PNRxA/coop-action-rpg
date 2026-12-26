# syntax=docker/dockerfile:1
# Server image (only the `coop-server` binary; the game client is not built here).
#
#   docker build -t coop-server .
#   docker run -d -p 7777:7777 -v coop-worlds:/data coop-server
#
# The worlds are kept in /data: give it a named volume, or they go with the container.
# Configuration: COOP_BIND (default 0.0.0.0), COOP_PORT (default 7777), COOP_DATA, COOP_NO_STORE,
# COOP_ALLOW_DEV, RUST_LOG (default info).
# See docs/HOSTING.md.

FROM rust:1-bookworm AS build
WORKDIR /src
# rust-toolchain.toml is left out on purpose: it would make rustup download another toolchain
# (+ clippy/rustfmt) instead of using the image's.
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
# (Compiled into crates/sim: levels, data, and what describes the art. .dockerignore leaves only that.)
COPY godot/levels godot/levels
COPY godot/data godot/data
COPY godot/assets godot/assets
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p coop-server \
    && cp target/release/coop-server /coop-server \
    && mkdir /worlds

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /coop-server /usr/local/bin/coop-server
# The image has no shell to make a folder: an empty one, owned by its user (a new volume takes
# both over).
COPY --from=build --chown=65532:65532 /worlds /data
VOLUME /data
# (The *default* folder: if it can't be written to, the server says so and still starts. A
# COOP_DATA you set yourself must work.)
ENV COOP_DATA_DEFAULT=/data \
    COOP_BIND=0.0.0.0 \
    COOP_PORT=7777 \
    RUST_LOG=info
EXPOSE 7777
# `docker stop` sends SIGTERM: the server closes every connection cleanly and exits.
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/coop-server", "--healthcheck"]
ENTRYPOINT ["/usr/local/bin/coop-server"]
