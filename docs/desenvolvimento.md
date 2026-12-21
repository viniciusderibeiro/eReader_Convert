# Desenvolvimento

[← Voltar ao README](../README.md)

Só o Docker é necessário. Rust, Node.js, PDFium, Tesseract, Java e navegadores de teste ficam nos contêineres, em
versões fixas. Execute os comandos na raiz do projeto.

## Executar com o código da pasta

```bash
docker compose -f compose.dev.yaml up
```

Abra **http://localhost:5173**. Mudanças na interface aparecem sozinhas. Depois de mudar o Rust, recompile com:

```bash
docker compose -f compose.dev.yaml restart api
```

A primeira compilação demora vários minutos; as seguintes compilam só o que mudou. Os dados deste ambiente são
separados dos do aplicativo. Depois de alterar o `package.json`, use `up --build -V`.

## Verificar

```bash
docker compose -f compose.yaml -f compose.test.yaml run --rm --build test-backend
docker compose -f compose.yaml -f compose.test.yaml run --rm --build test-frontend
docker compose -f compose.yaml -f compose.test.yaml run --rm --build e2e
docker compose -f compose.yaml -f compose.test.yaml run --rm --build audit
```

| Serviço | O que faz |
| --- | --- |
| `test-backend` | `cargo fmt`, Clippy e testes, com OCR real e EPUBCheck |
| `test-frontend` | ESLint, `vue-tsc`, Vitest e build |
| `e2e` | Playwright em Chromium e Firefox contra o aplicativo como é entregue |
| `audit` | Vulnerabilidades e licenças das crates |

Antes do `e2e`, monte o aplicativo com o código atual: `docker compose -f compose.yaml -f compose.test.yaml build api web`.
Ao terminar, `docker compose -f compose.yaml -f compose.test.yaml down -v` remove o ambiente de testes e seus caches.

## Dependências do frontend

O `package-lock.json` deve ser gerado no Linux; no Windows, o npm omite pacotes e o `npm ci` dos contêineres falha:

```bash
docker compose -f compose.dev.yaml run --rm --no-deps web npm install --package-lock-only
```

## Versão

O número fica em `backend/Cargo.toml` (mostrado em **Sobre**), `frontend/package.json` e nas imagens do `compose.yaml`.

## Converter pela linha de comando

A CLI de desenvolvimento usa o mesmo núcleo. Arquivos dentro da pasta do projeto aparecem em `/workspace`:

```bash
docker compose -f compose.dev.yaml run --rm --no-deps api \
  cargo run -p ereader-core --bin xconv -- /workspace/livro.pdf --inspect
```
