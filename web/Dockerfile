FROM rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock *.html *.js ./
COPY src/ src/
RUN cargo build --locked --release --bin chart-race

FROM python:3.12-slim-bookworm
COPY --from=builder /build/target/release/chart-race /usr/local/bin/
WORKDIR /app
COPY web/*.py web/index.html ./
CMD ["python", "server.py"]
