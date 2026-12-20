# Stage 1: Build React + TypeScript + Tailwind frontend
FROM node:22-bookworm-slim AS frontend-builder
WORKDIR /build/frontend

COPY frontend/package.json frontend/package-lock.json* ./
RUN if [ -f package-lock.json ]; then npm ci; else npm install --no-audit --no-fund; fi

COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust Axum backend (bundled SQLite)
# cargo-chef caches compiled dependencies in a layer keyed on a "recipe" that
# ignores this crate's own version and source code, so version bumps and code
# changes only recompile the app itself, not every dependency.
FROM rust:1-bookworm AS chef
WORKDIR /build/backend

RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake \
  && rm -rf /var/lib/apt/lists/*

RUN cargo install cargo-chef --locked --version 0.1.78

FROM chef AS planner
COPY backend/ ./
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS backend-builder
COPY --from=planner /build/backend/recipe.json recipe.json
# TODO: add --locked to both commands once backend/Cargo.lock is committed.
RUN cargo chef cook --release --recipe-path recipe.json
COPY backend/ ./
RUN cargo build --release --bin ha-guest-dashboards

# Stage 3: Minimal runtime image
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    tzdata \
  && rm -rf /var/lib/apt/lists/*

COPY --from=backend-builder /build/backend/target/release/ha-guest-dashboards /usr/local/bin/ha-guest-dashboards
RUN /usr/local/bin/ha-guest-dashboards --version | grep -q "^ha-guest-dashboards "
COPY --from=frontend-builder /build/frontend/dist /app/static

RUN mkdir -p /data

ENV STATIC_DIR=/app/static \
    DB_PATH=/data/guest_dashboards.db \
    ADMIN_PORT=8099 \
    GUEST_PORT=8124

LABEL org.opencontainers.image.title="Home Assistant Guest Dashboards" \
      org.opencontainers.image.description="Host-routed guest dashboards for lamps, smart plugs, and Motionblinds (including TDBU)" \
      org.opencontainers.image.source="https://github.com/sumitgouthaman/home-assistant-guest-dashboard" \
      org.opencontainers.image.licenses="MIT"

EXPOSE 8099 8124

CMD ["/usr/local/bin/ha-guest-dashboards"]
