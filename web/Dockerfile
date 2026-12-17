FROM rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock *.html *.js ./
COPY src/ src/
RUN cargo build --locked --release --bin chart-race --bin chart-web
RUN target/release/chart-race time-zones > zones.txt

FROM node:24.18.0-bookworm-slim
RUN npm install -g hyperframes@0.10.44 --no-audit --no-fund
RUN apt-get update && apt-get install -y --no-install-recommends chromium ffmpeg fonts-liberation ca-certificates \
    && rm -rf /var/lib/apt/lists/*
ENV HYPERFRAMES_BROWSER_PATH=/usr/bin/chromium
COPY --from=builder /build/target/release/chart-race /build/target/release/chart-web /usr/local/bin/
WORKDIR /app
COPY --from=builder /build/zones.txt ./
COPY web/*.mjs web/index.html ./
CMD ["node", "server.mjs"]
