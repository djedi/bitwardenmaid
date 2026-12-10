# Stage 1: Build Svelte 5 frontend
FROM node:22-slim AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package*.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust backend
FROM rust:1-slim-bookworm AS backend-builder
WORKDIR /app/backend
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY backend/Cargo.toml backend/Cargo.lock* ./
COPY backend/src ./src
RUN cargo build --release

# Stage 3: Slim runtime with Node + official Bitwarden CLI (`bw`)
FROM node:22-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
    && npm install -g @bitwarden/cli \
    && mkdir -p /data

COPY --from=backend-builder /app/backend/target/release/bitwardenmaid /usr/local/bin/bitwardenmaid
COPY --from=frontend-builder /app/frontend/dist /app/static

ENV MAID_BIND=0.0.0.0:3030
ENV MAID_DATA_DIR=/data
ENV MAID_STATIC_DIR=/app/static

LABEL org.opencontainers.image.source="https://github.com/djedi/bitwardenmaid"
LABEL org.opencontainers.image.description="Self-hosted Bitwarden & Vaultwarden vault cleaner"
LABEL org.opencontainers.image.licenses="MIT"

EXPOSE 3030
VOLUME ["/data"]

CMD ["bitwardenmaid"]
