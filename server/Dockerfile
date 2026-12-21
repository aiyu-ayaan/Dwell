# syntax=docker/dockerfile:1
# Build from the repository root: docker build -f server/Dockerfile .
FROM rust:1-slim-trixie AS build
WORKDIR /dwell
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/dwell/target \
    cargo build --release --locked -p dwell-server && cp target/release/dwell-server /dwell-server

FROM node:26-slim AS admin
WORKDIR /admin
RUN npm install --global pnpm@12.4.2
COPY admin/package.json admin/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY admin .
RUN pnpm build

FROM debian:trixie-slim
# Certificates of the login services.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /dwell-server /usr/local/bin/dwell-server
COPY --from=admin /admin/dist /srv/admin
ENV ADMIN_FILES=/srv/admin
USER nobody
ENTRYPOINT ["dwell-server"]
