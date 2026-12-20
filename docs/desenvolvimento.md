# Desenvolvimento

[← Voltar ao README](../README.md)

## Pré-requisitos

- Rust estável ≥ 1.90 ([rustup](https://rustup.rs)) e Node.js ≥ 20 (testado com 24).
- **Windows:** Visual Studio Build Tools (C++) e WebView2, já incluso no Windows 10/11.
- **Linux (Debian/Ubuntu):**

  ```bash
  sudo apt install build-essential libwebkit2gtk-4.1-dev libgtk-3-dev \
    libayatana-appindicator3-dev librsvg2-dev libxdo-dev patchelf rpm
  ```

### PDFium

Obrigatório para PDF. Os scripts baixam uma versão fixa e conferem o SHA-256:

```bash
scripts/fetch-pdfium.sh linux-x64                                        # Linux
powershell -ExecutionPolicy Bypass -File scripts/fetch-pdfium.ps1        # Windows
```

O aplicativo procura a biblioteca nesta ordem: `PDFIUM_DYNAMIC_LIB_PATH`, recursos do pacote, pasta do
executável e sistema. Os testes usam a pasta `vendor/` automaticamente. Para `npm run tauri dev`, ela é
copiada como recurso do aplicativo.

### Tesseract (OCR)

Opcional, com os idiomas português e inglês:

- Debian/Ubuntu: `sudo apt install tesseract-ocr tesseract-ocr-por tesseract-ocr-eng`
- Fedora: `sudo dnf install tesseract tesseract-langpack-por tesseract-langpack-eng`
- Windows: instalador da UB Mannheim, marcando *Portuguese*. Para outro local, defina `TESSERACT_PATH`.

### EPUBCheck

Opcional, usado só nos testes: `scripts/fetch-epubcheck.sh` (requer Java 11 ou mais recente).

## Executar

```bash
npm ci
npm run tauri dev
```

## Verificar

Na raiz, para o frontend:

```bash
npm run lint
npm run typecheck
npm test
npm run build
```

Na pasta `backend/`, para o Rust:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Ponta a ponta, na raiz, com o `tauri-driver` instalado:

```bash
npm run tauri build -- --debug --no-bundle
npm run test:e2e
```

No Windows, o `msedgedriver` deve ter a mesma versão do WebView2; informe o caminho em
`TAURI_NATIVE_DRIVER` se ele não estiver no `PATH`.

## Gerar o setup

```bash
npm run setup
```

O resultado vai para `setup/`: `.exe` no Windows, `.deb` e `.rpm` no Linux. Cada sistema gera
apenas os seus. Veja como [numerar versões e atualizar](instalacao.md#gerar-um-setup-novo).

Para gerar também o `.msi` no Windows: `npm run tauri build -- --bundles nsis,msi`.

## Converter pela linha de comando

A CLI de desenvolvimento usa o mesmo código do aplicativo. Na pasta `backend/`:

```bash
cargo run -p ereader-core --bin xconv -- livro.pdf --to xtch
cargo run -p ereader-core --bin xconv -- livro.epub --to xtc --font-size 10 --margin 4
cargo run -p ereader-core --bin xconv -- livro.pdf --inspect
cargo run -p ereader-core --bin xconv -- livro.pdf --preview 0 --preview-out previa.png
```
