# Sesh as a container image: one static binary and nothing else.
#
# The build stage compiles Sesh against musl, so the binary carries everything it links to and
# runs on an empty base. CSS, JS, and icons are compiled in, outgoing HTTPS carries its own root
# certificates, and India time is a fixed offset in code, so the image needs no shell, no
# certificate bundle, and no time zone data. It runs as a non-root user and keeps its state in
# /data, which the host mounts. See docs/engineering/operations.md.

FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY src src
COPY assets assets
RUN cargo build --release --locked && install -d -m 700 /data

FROM scratch
COPY --from=build /src/target/release/sesh /sesh
COPY --from=build --chown=10001:10001 /data /data
USER 10001:10001
ENV HOST=0.0.0.0 \
    PORT=3000 \
    SESH_DAILY_TOTALS_PATH=/data/daily_totals.json \
    SESH_SNAPSHOT_PATH=/data/board_snapshot.json
EXPOSE 3000
ENTRYPOINT ["/sesh"]
