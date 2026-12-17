# syntax=docker/dockerfile:1.7
#
# Ambiente Linux de desenvolvimento, testes e build do eReader Convert.
# Imagem base e ferramentas em versões fixas; downloads conferidos por SHA-256.
# Uso: veja docker-compose.yml e o README.

FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578

ARG NODE_VERSION=24.24.0
ARG NODE_SHA256=e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17
ARG CARGO_AUDIT_VERSION=0.23.0
ARG USER_UID=1000
ARG USER_GID=1000

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8 \
    LC_ALL=C.UTF-8

# Bibliotecas do Tauri 2 (WebKitGTK 4.1), empacotamento .deb/.rpm, Tesseract com português e
# inglês, Java para o EPUBCheck e utilitários de download.
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      build-essential pkg-config curl ca-certificates xz-utils unzip file git \
      libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
      libssl-dev libxdo-dev patchelf rpm \
      tesseract-ocr tesseract-ocr-por tesseract-ocr-eng \
      openjdk-21-jre-headless \
      xauth dbus-x11 fonts-dejavu-core \
 && rm -rf /var/lib/apt/lists/*

# Node.js (tarball oficial com SHA-256 conferido).
RUN curl -fsSL -o /tmp/node.tar.xz "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
 && echo "${NODE_SHA256}  /tmp/node.tar.xz" | sha256sum -c - \
 && tar -xJf /tmp/node.tar.xz -C /usr/local --strip-components=1 --no-same-owner \
 && rm /tmp/node.tar.xz \
 && node --version && npm --version

# Ferramentas Rust (versões fixas, compilação travada pelo Cargo.lock delas).
RUN rustup component add rustfmt clippy \
 && cargo install cargo-audit --version "${CARGO_AUDIT_VERSION}" --locked \
 && rm -rf "${CARGO_HOME}/registry" "${CARGO_HOME}/git"

# Usuário sem privilégios. Os caches ficam em volumes nomeados (ver docker-compose.yml).
RUN groupadd --gid "${USER_GID}" dev \
 && useradd --uid "${USER_UID}" --gid "${USER_GID}" --create-home --shell /bin/bash dev \
 && mkdir -p /workspace/node_modules /cache/cargo /cache/target /cache/npm \
 && chown -R dev:dev /workspace /cache

USER dev
WORKDIR /workspace

ENV CARGO_HOME=/cache/cargo \
    CARGO_TARGET_DIR=/cache/target \
    npm_config_cache=/cache/npm \
    PATH=/usr/local/cargo/bin:/cache/cargo/bin:/usr/local/bin:/usr/bin:/bin \
    PDFIUM_DYNAMIC_LIB_PATH=/workspace/vendor/pdfium/linux-x64/lib \
    EPUBCHECK_JAR=/workspace/vendor/epubcheck/epubcheck-5.4.0/epubcheck.jar \
    TESSERACT_PATH=/usr/bin/tesseract

CMD ["bash"]
