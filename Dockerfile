FROM node:24-slim AS assets
WORKDIR /assets
COPY package.json package-lock.json build-assets.mjs ./
COPY fixtures/rehearsal.musicxml fixtures/rehearsal.musicxml
RUN npm ci --ignore-scripts --omit=optional --omit=dev && npm run build
COPY public/ public/

FROM rust:1.100.1-slim-trixie AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY music music
COPY database database
RUN cargo build --locked --release --jobs 1

FROM debian:trixie-slim
WORKDIR /app
RUN mkdir -p storage/app public && chown -R 10001:10001 storage
COPY --from=builder /build/target/release/notera /usr/local/bin/notera
COPY resources/views resources/views
COPY --from=assets /assets/public public
USER 10001:10001
CMD ["sh", "-ec", "notera migrate --force && exec notera"]
