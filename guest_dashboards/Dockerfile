# Stage 1: Build React + TypeScript + Tailwind frontend
FROM node:22-bookworm-slim AS frontend-builder
WORKDIR /build/frontend

COPY frontend/package.json frontend/package-lock.json* ./
RUN if [ -f package-lock.json ]; then npm ci; else npm install --no-audit --no-fund; fi

COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust Axum backend (bundled SQLite)
FROM rust:1-bookworm AS backend-builder
WORKDIR /build/backend

RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake \
  && rm -rf /var/lib/apt/lists/*

COPY backend/Cargo.toml backend/Cargo.lock* ./
RUN mkdir -p src \
  && echo "" > src/lib.rs \
  && echo "fn main() {}" > src/main.rs \
  && cargo build --release \
  && cargo clean --release -p ha-guest-dashboards \
  && rm -rf src
COPY backend/src ./src
RUN find src -type f -exec touch {} + && cargo build --release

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
