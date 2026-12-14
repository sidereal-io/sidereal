# syntax=docker/dockerfile:1
# The build context is the repo root. .dockerignore sends server/, web/ and
# sidereal.example.toml only.

# ---- web stage: build the web shell ----
FROM node:26-bookworm-slim AS web
WORKDIR /build/web
# pnpm 12 switches itself to the release that web/package.json pins, and the
# frozen install checks that release against the lockfile.
RUN npm install --global pnpm@12
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm --version && pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

# ---- server stage: compile the server binaries in release mode ----
FROM rust:1-slim-bookworm AS server
WORKDIR /build
# `rustup toolchain install` installs the toolchain that rust-toolchain.toml
# names (the stable channel). It shares a step with the build, so a cached
# layer never keeps an older compiler apart from the build it made.
COPY server/ ./
RUN rustup toolchain install && cargo build --release -p sidereal-server

# ---- runtime stage: slim image with the binaries and the web shell ----
FROM debian:bookworm-slim AS runtime
# curl backs the HEALTHCHECK; ca-certificates for future outbound TLS.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
# Unprivileged user. It owns the storage folder, so a new named volume
# mounted there starts out writable.
# /etc/sidereal is made here: COPY --chmod would give a folder it creates
# the file's mode 644, which the app user cannot enter.
RUN useradd --uid 10001 --user-group --no-create-home app \
    && install -d -o app -g app /var/lib/sidereal/storage \
    && install -d -m 755 /etc/sidereal
COPY --from=server /build/target/release/sidereal-server /usr/local/bin/sidereal-server
# The operator's recovery command runs beside the server with its settings.
COPY --from=server /build/target/release/siderealctl /usr/local/bin/siderealctl
# The server starts the preview helper from its own folder (ADR-020).
COPY --from=server /build/target/release/sidereal-preview-worker /usr/local/bin/sidereal-preview-worker
# Root owns the web shell, so the app user cannot change what the server serves.
COPY --from=web /build/web/dist /usr/share/sidereal/web
# The default config file. Compose mounts the operator's sidereal.toml over
# it. Root owns it, and the app user can read it but not change it.
COPY --chmod=644 sidereal.example.toml /etc/sidereal/sidereal.toml
USER app
# The server listens on 5000, the default of http.port. The image sets no
# setting in its environment.
EXPOSE 5000
HEALTHCHECK --interval=10s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -fsS http://localhost:5000/readyz || exit 1
CMD ["sidereal-server"]
