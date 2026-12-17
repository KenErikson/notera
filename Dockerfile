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
ARG CARGO_BUILD_JOBS=1
RUN cargo build --locked --release --jobs "$CARGO_BUILD_JOBS"

FROM debian:trixie-slim AS omr
ENV PATH="/opt/homr/bin:${PATH}" HOME=/home/notera OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl python3-venv libgtk-3-0t64 libxtst6 libasound2t64 \
    fonts-dejavu-core tesseract-ocr-eng libgomp1 && rm -rf /var/lib/apt/lists/* \
    && mkdir -p "$HOME" && chown 10001:10001 "$HOME"
RUN curl -fsSL --retry 3 https://github.com/Audiveris/audiveris/releases/download/5.11.0/Audiveris-5.11.0-ubuntu24.04-x86_64.deb -o /tmp/aud.deb \
    && echo 'f20113aaa33b3149ec8d6a09b2a7963360e65fafd92d69389987a85bbc3ec7a3  /tmp/aud.deb' | sha256sum -c - \
    && dpkg-deb -x /tmp/aud.deb / && rm /tmp/aud.deb \
    && sed -i 's/-Xms512m/-Xms32m/;s/-Xmx8G/-Xmx320m/' /opt/audiveris/lib/app/Audiveris.cfg \
    && ln -s /opt/audiveris/bin/Audiveris /usr/local/bin/audiveris
RUN python3 -m venv /opt/homr && pip install --no-cache-dir 'homr[cpu]==1.0.0' \
    && sed -i 's/batch_size: int = 8,/batch_size: int = 1,/' /opt/homr/lib/python*/site-packages/homr/segmentation/inference_segnet.py \
    && python -c 'from homr.main import download_weights; download_weights(False, False, False)'

FROM omr
WORKDIR /app
RUN mkdir -p storage/app public && chown -R 10001:10001 storage
COPY --from=builder /build/target/release/notera /usr/local/bin/notera
COPY resources/views resources/views
COPY --from=assets /assets/public public
USER 10001:10001
CMD ["sh", "-ec", "notera migrate --force && exec notera"]
