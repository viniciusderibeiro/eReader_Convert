#!/usr/bin/env bash
# Baixa o EPUBCheck (W3C, BSD-3) em versão fixa e confere o SHA-256. Requer Java 11+ para rodar.
# Uso: scripts/fetch-epubcheck.sh [destino]
set -euo pipefail
VERSION="5.4.0"
SHA256="33350c61038e71dfb3d45a76aed04bf5481e6d5500cb780f6e98db8bbd15a28c"
DEST="${1:-vendor/epubcheck}"
JAR="$DEST/epubcheck-$VERSION/epubcheck.jar"
if [ -f "$JAR" ]; then echo "EPUBCheck já presente: $JAR"; exit 0; fi
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
curl -fsSL --retry 3 -o "$TMP/epubcheck.zip" "https://github.com/w3c/epubcheck/releases/download/v$VERSION/epubcheck-$VERSION.zip"
echo "$SHA256  $TMP/epubcheck.zip" | sha256sum -c -
mkdir -p "$DEST"
unzip -q "$TMP/epubcheck.zip" -d "$DEST"
echo "EPUBCheck instalado. Defina EPUBCHECK_JAR=$(cd "$DEST" && pwd)/epubcheck-$VERSION/epubcheck.jar"
