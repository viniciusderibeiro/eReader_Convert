# Licenças de terceiros

O eReader Convert é MIT. Dependências GPL, LGPL e AGPL são proibidas (verificado pelo
`cargo deny check licenses`, configuração em `deny.toml`). MuPDF (AGPL) não é usado.

| Componente | Uso | Licença |
| --- | --- | --- |
| PDFium (bblanchon/pdfium-binaries, build 8179) | Leitura e renderização de PDF, distribuído no pacote | BSD-3-Clause / Apache-2.0 (licenças das bibliotecas internas em `vendor/pdfium/*/licenses`) |
| pdfium-render | Ligação Rust com o PDFium | MIT / Apache-2.0 |
| typst, typst-pdf, typst-render, typst-layout | Paginação de texto | Apache-2.0 |
| typst-assets (Libertinus Serif, New Computer Modern, DejaVu Sans Mono) | Fontes embutidas | OFL-1.1 / GUST / Bitstream Vera |
| Atkinson Hyperlegible (Braille Institute) | Fonte sem serifa embutida | OFL-1.1 (`core/assets/fonts/OFL.txt`) |
| Tesseract OCR | OCR (executável externo, não distribuído no pacote) | Apache-2.0 |
| image, zip, quick-xml, sha2, rayon, serde, thiserror, tracing, encoding_rs, flate2, natord, tempfile | Núcleo | MIT e/ou Apache-2.0 (encoding_rs: + BSD-3) |
| Tauri, tauri-plugin-dialog, tauri-plugin-opener, webview2-com | Aplicativo desktop | MIT / Apache-2.0 |
| Vue, Pinia, vue-i18n, @tanstack/vue-virtual, Tailwind CSS | Interface | MIT |
| Lucide (@lucide/vue) | Ícones | ISC |
| EPUBCheck (W3C) | Validação nos testes (não distribuído) | BSD-3-Clause |

## Referências estudadas

- **xtctool** (GPL-3.0): apenas o README e a especificação pública dos formatos foram lidos;
  nenhum código foi copiado nem traduzido.
- **Filee** (MIT): referência de experiência (arrastar e soltar, lote, histórico em JSON).
- **Obsidian** (proprietário): apenas referência visual; nenhum código, CSS, ícone ou marca foi
  usado.
