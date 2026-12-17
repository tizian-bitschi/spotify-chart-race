FROM rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock *.html *.js ./
COPY src/ src/
RUN cargo build --locked --release --bin chart-race
RUN target/release/chart-race time-zones > zones.txt

FROM node:24.18.0-bookworm-slim AS renderer
RUN npm install -g hyperframes@0.10.44 --no-audit --no-fund

FROM python:3.12-slim-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends chromium ffmpeg fonts-liberation ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=renderer /usr/local/bin/node /usr/local/bin/
COPY --from=renderer /usr/local/lib/node_modules/hyperframes /usr/local/lib/node_modules/hyperframes
RUN ln -s /usr/local/lib/node_modules/hyperframes/bin/hyperframes.mjs /usr/local/bin/hyperframes
ENV HYPERFRAMES_BROWSER_PATH=/usr/bin/chromium
COPY --from=builder /build/target/release/chart-race /usr/local/bin/
WORKDIR /app
COPY --from=builder /build/zones.txt ./
COPY web/*.py web/index.html ./
CMD ["python", "server.py"]
