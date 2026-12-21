# syntax=docker/dockerfile:1
# Build from the repository root: docker build -f server/Dockerfile .
FROM rust:1-slim-trixie AS build
WORKDIR /dwell
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/dwell/target \
    cargo build --release --locked -p dwell-server && cp target/release/dwell-server /dwell-server

FROM debian:trixie-slim
# Certificates of the login services.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /dwell-server /usr/local/bin/dwell-server
USER nobody
ENTRYPOINT ["dwell-server"]
