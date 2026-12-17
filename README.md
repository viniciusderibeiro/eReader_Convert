# eReader Convert

Aplicativo desktop de código aberto (MIT) para **Windows e Linux** que converte documentos entre
`.pdf`, `.xtc`, `.xtch`, `.epub`, `.txt` e `.bmp`, em qualquer direção, otimizando a saída para
leitores e-ink da linha **Xteink** (X4 Classic e X4 Pro, 480 × 800). Todo o processamento é local
e offline: sem conta, servidor ou telemetria.

- Arrastar e soltar, conversão em lote, fila com progresso por página e cancelamento.
- Pré-visualização lado a lado: página original × simulação e-ink (mesmo código da conversão).
- Recorte de margens, rotação, contraste e dithering Floyd-Steinberg ajustáveis.
- Texto (EPUB, TXT) paginado conforme o aparelho, com fonte, tamanho, margens e hifenização.
- OCR local (Tesseract, português e inglês) para transformar páginas sem texto em TXT/EPUB.
- Histórico com hashes SHA-256 da origem e da saída; presets de opções.

## Formatos

| Formato | Saída |
| --- | --- |
| PDF | Paginado; texto pesquisável quando a origem tem texto |
| XTC | Várias páginas em 1 bit (XTG) |
| XTCH | Várias páginas em 4 tons de cinza (XTH) |
| EPUB | EPUB 3 refluível, com capa, metadados, sumário e imagens |
| TXT | UTF-8, na ordem de leitura |
| BMP | Uma imagem por página (`nome_001.bmp`…), 8 bits em tons de cinza |

Vários BMPs adicionados juntos formam um documento (ordem natural, reordenável). A especificação
usada para XTG/XTH/XTC/XTCH está em [docs/formatos/XTC-XTG-XTH-XTCH.md](docs/formatos/XTC-XTG-XTH-XTCH.md).

## Estrutura

```
core/         crate de conversão (sem Tauri): leitores, escritores, modelo intermediário,
              validação, processamento de imagem, paginação (typst) e OCR
src-tauri/    comandos Tauri, armazenamento JSON, permissões
src/          interface Vue 3 + TypeScript + Pinia + Tailwind
scripts/      downloads verificados (PDFium, EPUBCheck), fixtures, lançador do Vitest
fuzz/         alvos de cargo-fuzz
e2e/          testes ponta a ponta com tauri-driver
docs/         decisões (DECISOES.md), formatos e roteiro de teste no aparelho
```

## Requisitos (sem Docker)

- Rust estável ≥ 1.90 (`rustup`), Node.js ≥ 20 (testado com 24).
- **Windows:** Visual Studio Build Tools (C++), WebView2 (já incluso no Windows 10/11).
- **Linux:** `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`.
- **PDFium** (obrigatório para PDF): `scripts/fetch-pdfium.sh linux-x64` ou
  `powershell -File scripts/fetch-pdfium.ps1` (Windows). Baixa a build 8179 de
  bblanchon/pdfium-binaries e confere o SHA-256. O app procura a biblioteca nesta ordem:
  `PDFIUM_DYNAMIC_LIB_PATH` → recursos do pacote → pasta do executável → sistema.
- **Tesseract** (opcional, para OCR) com os idiomas `por` e `eng`:
  - Debian/Ubuntu: `sudo apt install tesseract-ocr tesseract-ocr-por tesseract-ocr-eng`
  - Fedora: `sudo dnf install tesseract tesseract-langpack-por tesseract-langpack-eng`
  - Windows: instalador da UB Mannheim (marque Portuguese). Caminho alternativo: `TESSERACT_PATH`.
- **EPUBCheck** (opcional, para os testes): `scripts/fetch-epubcheck.sh` (requer Java 11+).

## Comandos

```bash
npm ci                      # dependências do frontend
npm run tauri dev           # app em modo desenvolvimento
npm run lint                # ESLint
npm run typecheck           # vue-tsc
npm test                    # Vitest (use sempre o script: ver docs/DECISOES.md, D-U8)
npm run build               # build do frontend
npm run tauri build         # instaladores (.exe/.msi no Windows, .deb/.rpm no Linux)
npm run test:e2e            # ponta a ponta (após `npm run tauri build -- --debug --no-bundle`)

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CLI de desenvolvimento (mesmo código do app):

```bash
cargo run -p ereader-core --bin xconv -- livro.pdf --to xtch
cargo run -p ereader-core --bin xconv -- livro.epub --to xtc --font-size 10 --margin 4
cargo run -p ereader-core --bin xconv -- livro.pdf --inspect
cargo run -p ereader-core --bin xconv -- livro.pdf --preview 0 --preview-out previa.png
```

## Ambiente local com Docker (Linux)

O Docker oferece a cada desenvolvedor um ambiente pronto (Rust, Node, WebKitGTK, Tesseract, Java)
sem instalar cada tecnologia. Cobre apenas Linux; os pacotes de Windows são gerados pelo CI.

| Comando | Função |
| --- | --- |
| `docker compose build` | Monta a imagem |
| `docker compose run --rm setup` | Baixa as dependências (crates, npm, PDFium, EPUBCheck) |
| `docker compose run --rm test` | Lint, tipos, testes e build do frontend, **sem rede** |
| `docker compose run --rm build` | Gera os pacotes `.deb` e `.rpm` (copiados para `dist-packages/`) |
| `docker compose run --rm audit` | Verifica vulnerabilidades (`cargo audit`, `npm audit`) |
| `docker compose run --rm dev` | Abre um terminal no ambiente |
| `docker compose run --rm gui` | Abre o aplicativo (Linux com X11; rode `xhost +local:` antes) |
| `docker compose down -v` | Remove caches e volumes |

Controles: contêiner sem root (`uid 1000`), `no-new-privileges`, todas as capabilities removidas,
testes e interface com `network_mode: none`, imagem base fixada por digest e downloads com SHA-256.
Limites ajustáveis: `APP_CPUS` (padrão 4) e `APP_MEM` (padrão 8g), por exemplo
`APP_MEM=6g docker compose run --rm test`.

## Dados do aplicativo

No diretório de dados do usuário (`%APPDATA%\dev.ereaderconvert.app` ou
`~/.local/share/dev.ereaderconvert.app`): `settings.json`, `presets.json`, `profiles.json`
(edite para incluir aparelhos) e `history.json`. Gravação atômica; arquivos corrompidos são
copiados para `.broken` e substituídos pelos padrões. Senhas e conteúdo de documentos nunca são
gravados. Temporários: `%TEMP%\ereader-convert` (Windows) ou `~/.cache/dev.ereaderconvert.app/tmp`
(Linux, permissão 700), apagados ao fim de cada tarefa e na inicialização.

## Segurança

- Formato identificado pela assinatura e estrutura, não pela extensão.
- Limites configuráveis: 500 MB, 5.000 páginas, dimensões de renderização e tempo por arquivo.
- EPUB: proteção contra zip bomb e caminhos maliciosos; scripts e recursos externos ignorados;
  DRM recusado. PDF: JavaScript nunca é executado (PDFium sem V8); senha só em memória.
- Saída gravada em temporário e renomeada após o sucesso; o original nunca é alterado.
- Interface com CSP sem recursos remotos e capabilities mínimas.

## Licença

MIT — veja [LICENSE](LICENSE). Licenças de terceiros em [docs/LICENCAS.md](docs/LICENCAS.md).
O projeto não contém código do xtctool (GPL-3.0); os formatos foram implementados a partir da
especificação pública.
