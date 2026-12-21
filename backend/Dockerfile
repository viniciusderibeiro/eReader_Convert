# syntax=docker/dockerfile:1.7
# API do eReader Convert (Rust, PDFium e Tesseract). O contexto é a raiz do projeto.

FROM rust:1.100.1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS base
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl unzip \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /workspace

# PDFium em versão fixa, com SHA-256 conferido pelo script.
FROM base AS pdfium
COPY scripts/fetch-pdfium.sh /tmp/
RUN bash /tmp/fetch-pdfium.sh linux-x64 /opt/pdfium

# Desenvolvimento e testes: o código entra por volume (ver compose.dev.yaml e compose.test.yaml).
FROM base AS dev
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      openjdk-21-jre-headless tesseract-ocr tesseract-ocr-eng tesseract-ocr-por \
 && rm -rf /var/lib/apt/lists/* \
 && rustup component add clippy rustfmt
COPY scripts/fetch-epubcheck.sh /tmp/
RUN bash /tmp/fetch-epubcheck.sh /opt/epubcheck
COPY --from=pdfium /opt/pdfium /opt/pdfium
ENV PDFIUM_DYNAMIC_LIB_PATH=/opt/pdfium/lib \
    EPUBCHECK_JAR=/opt/epubcheck/epubcheck-5.4.0/epubcheck.jar \
    CARGO_TARGET_DIR=/cache/target
RUN mkdir -p /cache /data
WORKDIR /workspace/backend

FROM base AS audit
ARG CARGO_BUILD_JOBS=4
RUN cargo install cargo-audit --version 0.23.0 --locked \
 && cargo install cargo-deny --version 0.22.3 --locked
WORKDIR /workspace/backend

FROM base AS build
# Limita a memória usada na compilação; aumente em máquinas com mais de 8 GB para o Docker.
ARG CARGO_BUILD_JOBS=4
COPY assets assets
COPY backend backend
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/workspace/backend/target \
    cd backend \
 && CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} cargo build --release --locked -p ereader-server \
 && cp target/release/ereader-server /usr/local/bin/

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS runtime
RUN apt-get update \
 && apt-get install -y --no-install-recommends tesseract-ocr tesseract-ocr-eng tesseract-ocr-por \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin app \
 && install -d -o app -g app -m 700 /data
COPY --from=pdfium /opt/pdfium/lib/libpdfium.so /opt/pdfium/
COPY --from=pdfium /opt/pdfium/LICENSE* /opt/pdfium/licenses* /opt/pdfium/licenses/
COPY --from=build /usr/local/bin/ereader-server /usr/local/bin/
ENV ERC_ADDR=0.0.0.0:8000 \
    ERC_DATA_DIR=/data \
    PDFIUM_DYNAMIC_LIB_PATH=/opt/pdfium
USER app
VOLUME /data
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=4s --start-period=20s --start-interval=1s \
  CMD ["ereader-server", "healthcheck"]
CMD ["ereader-server"]
