# Tecnologias

[← Voltar ao README](../README.md)

O aplicativo tem duas partes: um **backend em Rust**, que lê, valida e converte os arquivos, e um
**frontend em Vue**, que cuida apenas da interação. O **Tauri 2** une as duas em um programa desktop.

## Backend

| Tecnologia | Papel |
| --- | --- |
| Rust (edição 2024, ≥ 1.90) | Linguagem do núcleo e do aplicativo |
| Tauri 2 | Janela, comandos, permissões e setup |
| PDFium (`pdfium-render`) | Leitura e renderização de PDF |
| Typst | Paginação de texto e geração de PDF pesquisável |
| Tesseract | OCR; programa externo e opcional |
| `image`, `rayon` | Processamento de imagem e paralelismo |
| `zip`, `quick-xml` | Leitura e escrita de EPUB |

A escrita de PDF a partir de imagens, de EPUB e dos formatos Xteink é própria do projeto.

## Frontend

| Tecnologia | Papel |
| --- | --- |
| Vue 3 e TypeScript | Interface |
| Vite | Servidor de desenvolvimento e build |
| Pinia | Estado: fila, preferências e histórico |
| Tailwind CSS 4 | Estilos e temas |
| vue-i18n | Textos em português, prontos para tradução |
| TanStack Virtual, Lucide | Listas longas e ícones |

## Qualidade

| Ferramenta | Uso |
| --- | --- |
| `cargo test`, `proptest`, `cargo-fuzz` | Testes do backend e robustez com entradas aleatórias |
| Vitest, Vue Test Utils | Testes do frontend |
| `tauri-driver`, Selenium | Testes de ponta a ponta |
| EPUBCheck | Validação dos EPUBs gerados |
| Clippy, rustfmt, ESLint, `vue-tsc` | Análise estática e formatação |
| `cargo-audit`, `cargo-deny`, `npm audit` | Vulnerabilidades e licenças |

Os motivos de cada escolha estão em [decisões](projeto/DECISOES.md) e as licenças em
[licenças de terceiros](LICENCAS.md).
