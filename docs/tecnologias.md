# Tecnologias

[← Voltar ao README](../README.md)

O aplicativo tem duas partes, cada uma em seu contêiner: uma **API em Rust**, que lê, valida e converte os
arquivos, e uma **interface em Vue**, que cuida apenas da interação.

## Contêineres

| Contêiner | Conteúdo | Rede |
| --- | --- | --- |
| `web` | nginx com a interface; repassa `/api` | `http://localhost:8480`, só neste computador |
| `api` | Servidor Rust, PDFium e Tesseract | Só fala com o `web`; sem internet |

Preferências, histórico e arquivos ficam no volume `data`. Os contêineres rodam sem root, sem privilégios
adicionais e com o sistema de arquivos somente leitura.

## Backend

| Tecnologia | Papel |
| --- | --- |
| Rust (edição 2024, ≥ 1.90) | Linguagem do núcleo e do servidor |
| Axum e Tokio | API HTTP |
| PDFium (`pdfium-render`) | Leitura e renderização de PDF |
| Typst | Paginação de texto e geração de PDF pesquisável |
| Tesseract | OCR em português e inglês |
| `image`, `rayon` | Processamento de imagem e paralelismo |
| `zip`, `quick-xml` | Leitura e escrita de EPUB; pacotes de download |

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
| Playwright | Testes de ponta a ponta em Chromium e Firefox |
| EPUBCheck | Validação dos EPUBs gerados |
| Clippy, rustfmt, ESLint, `vue-tsc` | Análise estática e formatação |
| `cargo-audit`, `cargo-deny`, `npm audit` | Vulnerabilidades e licenças |

Os motivos de cada escolha estão em [decisões](projeto/DECISOES.md) e as licenças em
[licenças de terceiros](LICENCAS.md).
