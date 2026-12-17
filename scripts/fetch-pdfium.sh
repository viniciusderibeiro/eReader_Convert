#!/usr/bin/env bash
# Baixa o PDFium (bblanchon/pdfium-binaries) em versão fixa e confere o SHA-256.
# Uso: scripts/fetch-pdfium.sh [linux-x64|win-x64] [destino]
set -euo pipefail

PDFIUM_BUILD="8179"
PLATFORM="${1:-linux-x64}"
DEST="${2:-vendor/pdfium/${PLATFORM}}"

case "$PLATFORM" in
  linux-x64) SHA256="b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b"; LIB="lib/libpdfium.so" ;;
  win-x64)   SHA256="836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6"; LIB="bin/pdfium.dll" ;;
  *) echo "plataforma não suportada: $PLATFORM" >&2; exit 1 ;;
esac

if [ -f "$DEST/$LIB" ]; then
  echo "PDFium já presente em $DEST/$LIB"
  exit 0
fi

URL="https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/${PDFIUM_BUILD}/pdfium-${PLATFORM}.tgz"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Baixando $URL"
curl -fsSL --retry 3 -o "$TMP/pdfium.tgz" "$URL"
echo "$SHA256  $TMP/pdfium.tgz" | sha256sum -c -

mkdir -p "$DEST"
tar -xzf "$TMP/pdfium.tgz" -C "$DEST"
echo "PDFium instalado em $DEST/$LIB"
echo "Defina PDFIUM_DYNAMIC_LIB_PATH=$(cd "$DEST" && pwd)/$(dirname "$LIB")"
