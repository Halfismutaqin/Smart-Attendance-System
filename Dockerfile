# Stage 1: Build Frontend Assets (Inertia + React + TypeScript + Tailwind)
FROM node:22-alpine AS frontend
WORKDIR /app
COPY package.json package-lock.json vite.config.ts tsconfig.json ./
RUN npm ci
COPY resources ./resources
RUN npm run build

# Stage 2: Build Laravel Rust Backend Binary
FROM rust:1.100-bookworm AS backend
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock build.rs ./
COPY database ./database
COPY src ./src
COPY resources/views ./resources/views
COPY --from=frontend /app/public ./public
RUN cargo build --release --bin smart-attendance-system

# Stage 3: Minimal Runtime Image
FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libssl3 curl \
    && rm -rf /var/lib/apt/lists/*

# Install ONNX Runtime shared library for Face Recognition
ARG ORT_VERSION=1.22.0
RUN curl -fsSL "https://github.com/microsoft/onnxruntime/releases/download/v${ORT_VERSION}/onnxruntime-linux-x64-${ORT_VERSION}.tgz" \
    | tar -xz -C /tmp \
    && cp /tmp/onnxruntime-linux-x64-${ORT_VERSION}/lib/libonnxruntime.so* /usr/local/lib/ \
    && ldconfig \
    && rm -rf /tmp/onnxruntime-linux-x64-${ORT_VERSION}

COPY --from=backend /app/target/release/smart-attendance-system /usr/local/bin/smart-attendance-system
COPY --from=frontend /app/public ./public
COPY resources/views ./resources/views
COPY scripts/download-models.sh ./scripts/download-models.sh

RUN mkdir -p storage/app/private storage/app/public storage/logs storage/models

ENV APP_ENV=production
ENV APP_DEBUG=false
ENV ORT_DYLIB_PATH=/usr/local/lib/libonnxruntime.so
EXPOSE 8000

CMD ["smart-attendance-system", "serve", "--host", "0.0.0.0", "--port", "8000"]
