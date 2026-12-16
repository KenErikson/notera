FROM rust:1.100.1-slim-trixie AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY database database
RUN cargo build --locked --release --jobs 1

FROM debian:trixie-slim
WORKDIR /app
RUN mkdir -p storage/app public && chown -R 10001:10001 storage
COPY --from=builder /build/target/release/notera /usr/local/bin/notera
COPY resources/views resources/views
USER 10001:10001
CMD ["sh", "-ec", "notera migrate --force && exec notera"]
