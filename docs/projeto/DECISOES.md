# Registro de decisões e processos

Este arquivo registra, em ordem, o que foi decidido, o que foi executado e exatamente o que foi criado.
Novas funcionalidades pedidas pelo usuário também são incorporadas ao `requirementsGathering.md`.

---

## 2026-12-17 — Levantamento inicial

### Situação encontrada
- A pasta continha apenas `requirementsGathering.md`.
- `Dockerfile`, `docker-compose.yml` e `XTC-XTG-XTH-XTCH.md` citados no levantamento **não existiam**.
- Ferramentas na máquina: Node 24.12, npm 11.6, Visual Studio 2022 Community (MSVC), Docker Desktop
  (daemon parado). Rust não instalado. Não é repositório git.

### Respostas do usuário (escopo)
1. Formatos Xteink: estudar a documentação pública.
2. Docker: serve para cada desenvolvedor rodar o projeto na própria máquina.
3. Ambiente local: a critério do desenvolvedor.
4. Plataformas: apenas Windows e Linux.
5–7. Dispositivos: apenas a linha Xteink (Kobo e Kindle fora).
8. Não criar repositório git por enquanto.
9. Trabalho em cards kanban de responsabilidade única (`KANBAN.md`), de forma incremental.

### Processos executados
- Instalado o Rust estável pelo `rustup-init.exe` oficial (perfil mínimo + clippy + rustfmt),
  toolchain `x86_64-pc-windows-msvc`. Versão obtida: rustc 1.100.1.
- Pesquisa da documentação pública dos formatos (apenas README e documentos markdown; nenhum código
  do xtctool foi aberto, para preservar a licença MIT do projeto).
- `requirementsGathering.md` atualizado: tabela de dispositivos e nova seção "Decisões de escopo".

### Arquivos criados
- `KANBAN.md` — quadro de cards.
- `docs/DECISOES.md` — este registro.
- `docs/formatos/XTC-XTG-XTH-XTCH.md` — resumo da especificação usada.

---

## Formatos Xteink

Fonte única encontrada: gist público de CrazyCoder (o arquivo `XTC-XTG-XTH-XTCH.md` citado pelo
xtctool). Ele se declara gerado por IA. Não há documento oficial da Xteink.

- **D-F1 — Polaridade do XTG.** O gist diz bit 0 = preto e 1 = branco; o README do xtctool diz o
  contrário. Adotado **1 = branco**: é a especificação referenciada no levantamento e coincide com
  a RAM preto/branco dos controladores e-paper SSD16xx (comando 0x24, 1 = branco). Item do roteiro
  de teste no aparelho.
- **D-F2 — Tamanho do plano XTH.** O texto descreve empacotamento por colunas, o que dá
  `w * ceil(h/8)` bytes por plano; a fórmula do gist é `ceil(w*h/8)`. São iguais quando a altura é
  múltipla de 8 (caso de 480×800). Adotado `w * ceil(h/8)`, coerente com o layout descrito.
- **D-F3 — MD5 da página.** Campo opcional e sem definição de sobre quais bytes é calculado.
  Gravamos 0; na leitura o campo é ignorado.
- **D-F4 — Capítulos.** O gist descreve a tabela; o autor comenta que o firmware 3.1.0 ainda não a
  usa. Gravamos capítulos quando o documento de origem tem sumário (`hasChapters = 1`); sem sumário,
  `hasChapters = 0` e `chapterOffset = 0`.
- **D-F5 — currentPage.** Gravamos 0 (início do livro).
- **D-F6 — Miniaturas.** Não geradas (`hasThumbnails = 0`, `thumbOffset = 0`); na leitura são ignoradas.
- **D-F7 — Páginas no contêiner.** XTC contém XTG; XTCH contém XTH. Na leitura, cada página é
  decodificada pela própria assinatura, para tolerar arquivos mistos.
- **D-F8 — Orientação.** A especificação não define a orientação física do painel. Páginas são
  geradas em retrato 480×800 (largura × altura), como no exemplo do gist e na configuração padrão
  do xtctool.

---

## Arquitetura e bibliotecas

- **D-A1 — OCR pela linha de comando do Tesseract, não `leptess`.** O `leptess` exige compilar e
  ligar Leptonica e Tesseract nativos (no Windows, via vcpkg), o que complica build e empacotamento.
  Chamar o executável `tesseract` (sem shell, com argumentos fixos) tem o mesmo resultado, usa a
  mesma licença (Apache-2.0) e o instalador pode declarar o Tesseract como dependência.
- **D-A2 — Fontes da paginação.** Usamos as fontes embutidas no `typst-assets` (Libertinus Serif,
  New Computer Modern, DejaVu Sans Mono; licenças OFL/GUST/Bitstream), sem baixar fontes externas.
- **D-A3 — Densidade do X4.** 480×800 em 4,3" ≈ 217 ppi. A paginação usa páginas de
  `px / 217 × 72` pontos e rasteriza a 217/72 px por ponto, gerando exatamente 480×800.
- **D-A4 — Tauri 2.** O crates.io já tem Tauri 3 em alfa; o levantamento pede Tauri 2, então as
  versões ficam fixas em `2.x` estável.
- **D-A5 — Escrita de PDF própria.** O PDFium mantém em memória todas as páginas criadas até
  salvar (bitmaps BGRA), o que viola o requisito de processar página a página. O PDFium continua
  responsável pela **leitura e renderização**; a escrita usa um gerador mínimo próprio
  (`core/src/pdf/writer.rs`) que grava cada página assim que fica pronta: imagem DeviceGray de
  1, 2 ou 8 bits com Flate, camada de texto invisível (Helvetica/WinAnsi, modo 3) quando o texto
  da página é conhecido, metadados (UTF-16) e sumário de um nível.
- **D-A6 — Caminho do PDFium.** Ordem de busca: `PDFIUM_DYNAMIC_LIB_PATH` (pasta ou arquivo) →
  pasta definida pelo app via `pdf::reader::set_library_dir` (recursos do pacote) → pasta do
  executável (`./`, `pdfium/`, `resources/pdfium/`, `lib/`) → biblioteca do sistema. Versão fixa:
  build 8179 de bblanchon/pdfium-binaries (exigida pelo recurso `pdfium_8179` do pdfium-render
  0.9.7), com SHA-256 conferido pelos scripts `scripts/fetch-pdfium.{sh,ps1}`.
- **D-A7 — MSRV.** `rust-version = 1.90` (edição 2024) para usar as versões atuais de `image`
  e `sha2`.
- **D-A8 — Paralelismo.** Pool rayon próprio com `núcleos − 1` threads (1 a 8). As páginas são
  renderizadas em sequência (PDFium é serializado) em blocos do tamanho do pool, processadas em
  paralelo e gravadas em ordem; a memória fica limitada a um bloco de páginas.
- **D-A9 — Renderização.** Origens vetoriais são renderizadas com supersampling 2× (lado máximo
  1600 px para o X4) e reduzidas com Lanczos3 antes da quantização.
- **D-F9 — BMP de saída.** 8 bits com paleta de 256 cinzas (formato mais compatível), contendo os
  níveis já quantizados (2, 4 ou 256 tons). Uma página gera `nome.bmp`; várias geram
  `nome_001.bmp`, `nome_002.bmp`…, e a regra de conflito vale para o grupo inteiro.
- **D-F10 — Vários BMPs.** Só BMPs podem ser combinados num documento; a ordem recebida é
  respeitada (a interface aplica a ordem natural e permite reordenar).
- **D-F11 — TXT.** Aceita UTF-8 (com/sem BOM) e UTF-16 com BOM. Outros textos sem bytes de
  controle são lidos como Windows-1252, com aviso. Saída sempre UTF-8 sem BOM, `\n`.

---

## 2026-12-17 — Etapas 1 e 2 (núcleo)

### Arquivos criados
- `Cargo.toml` (workspace), `rustfmt.toml`, `clippy.toml` (unwrap/expect permitidos só em testes).
- `core/Cargo.toml` — crate `ereader-core` (lib `ereader_core`), `unsafe_code = "forbid"`,
  `clippy::unwrap_used = "deny"`.
- `core/assets/profiles.json` — perfis X4 Classic e X4 Pro (480×800, 217 ppi).
- `core/src/error.rs` — `CoreError` com `code()` estável para a interface.
- `core/src/limits.rs` — limites (500 MB, 5.000 páginas, 8.000 px, 64 MP, 1 h, EPUB 1 GB /
  20.000 entradas / razão 200).
- `core/src/model.rs` — modelo intermediário (`Content::Paged`/`Content::Flow`, `PagedSource`).
- `core/src/format.rs` — detecção por assinatura e conferência da extensão.
- `core/src/hash.rs` — SHA-256 em streaming.
- `core/src/output.rs` — sanitização, regra de conflito, `OutputSet` (temporário + rename).
- `core/src/profile.rs`, `core/src/progress.rs`, `core/src/options.rs`.
- `core/src/imaging.rs` — recorte, rotação, encaixe, contraste, Floyd-Steinberg serpentina.
- `core/src/xtc/page.rs`, `core/src/xtc/container.rs` — XTG/XTH e XTC/XTCH.
- `core/src/bmp.rs`, `core/src/pdf/reader.rs`, `core/src/pdf/writer.rs`, `core/src/txt.rs`.
- `core/src/pipeline.rs` — abertura, inspeção, avisos, conversão e pré-visualização.
- `core/src/bin/xconv.rs` — CLI de desenvolvimento.
- `core/tests/common/mod.rs`, `core/tests/paged_pairs.rs` — integração.
- `core/tests/fixtures/protegido.pdf` — gerado por `scripts/make-fixtures.py` (senha `senha123`).
- `scripts/fetch-pdfium.sh`, `scripts/fetch-pdfium.ps1`; `vendor/pdfium/win-x64` (baixado).

### Verificação
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` sem avisos.
- 60 testes unitários (inclui proptest em `sniff`, decodificador XTG/XTH e leitor XTC) e 11 de
  integração: PDF→XTC/XTCH/PDF/BMP/TXT, XTC→XTCH→PDF→BMP, BMP múltiplo em ordem, entradas mistas,
  arquivos corrompidos e disfarçados, PDF com senha, cancelamento sem sobras, limite de páginas,
  regras de conflito, PDF de saída pesquisável.
- Execução real da CLI (BMP colorido → XTCH e simulação XTC) conferida visualmente.

---

## 2026-12-17 — Etapa 3 (interface) e armazenamento

### Decisões
- **D-U1 — Versões do frontend.** Vue 3.5, Vite 8 (Rolldown/Oxc), Pinia 4, Tailwind 4,
  vue-i18n 11, `@lucide/vue` (o pacote `lucide-vue-next` foi descontinuado), TypeScript 6.0
  (o typescript-eslint ainda não aceita o TS 7), Vitest 5, ESLint 10. Todas fixadas com versão
  exata; `npm audit` sem vulnerabilidades graças a `overrides` de `minimatch` e `glob` (cadeia de
  dev `@vue/test-utils → js-beautify`).
- **D-U2 — Tauri 2.12 (Rust) / 2.13 (npm).** Capabilities: só `core:event:allow-listen`,
  `core:event:allow-unlisten` e `dialog:allow-open`. CSP sem recursos remotos
  (`default-src 'self'`; `style-src` aceita `'unsafe-inline'` por causa de estilos dinâmicos do Vue;
  imagens `data:` para a pré-visualização) e `freezePrototype`.
- **D-U3 — Atalhos do WebView2.** O WebView2 trata Ctrl+P (imprimir), F5, Ctrl+F etc. antes do
  JavaScript. O Tauri não expõe a opção, então `src-tauri/src/platform.rs` chama
  `ICoreWebView2Settings3::SetAreBrowserAcceleratorKeysEnabled(false)`. É o **único `unsafe`** do
  projeto, com justificativa no código; o workspace usa `unsafe_code = "deny"` e o núcleo mantém
  `#![forbid(unsafe_code)]`.
- **D-U4 — Opções globais.** As opções do painel valem para toda a fila (modelo de lote do Filee)
  e são gravadas em `settings.json` automaticamente (com atraso de 400 ms).
- **D-U5 — BMPs adicionados juntos** viram um único item (ordem natural pelo backend), com
  reordenação por botões e ação "Separar BMPs". O nome padrão da saída é o da pasta dos BMPs.
- **D-U6 — Pré-visualização** chama `preview_page`, que usa `pipeline::render_device_page`, a mesma
  função da conversão; as imagens voltam em PNG/base64 (os documentos nunca trafegam pela
  interface, só caminhos).
- **D-U7 — Cópia de opções.** `structuredClone` falha com objetos reativos do Vue (Proxy);
  usamos `plain()` (JSON) antes de enviar ao backend. Bug encontrado pelos testes Vitest.
- **D-U8 — Vitest no Windows.** Com a letra da unidade em minúscula (`c:\dev`), o Vitest 5 carrega
  dois exemplares do próprio módulo e todos os testes falham com "reading 'config'". O script
  `scripts/vitest.mjs` normaliza a pasta para `C:\dev` e inicia o Vitest em um processo filho.
- **D-S1 — Armazenamento** (`src-tauri/src/storage.rs`): `settings.json` (schemaVersion 1, com
  migração da v0), `presets.json`, `profiles.json` (gravado com os padrões na primeira execução,
  para o usuário incluir aparelhos), `history.json` (mais recente primeiro, limite 50–2.000,
  padrão 200). Gravação `.tmp` + rename; arquivo corrompido copiado para `.broken`
  (`.2.broken`…). Senhas nunca são gravadas (`password` tem `skip_serializing`).
- **D-S2 — Temporários** (`core/src/temp.rs`): Windows `%TEMP%\ereader-convert`; Linux
  `<cache do app>/tmp` com permissão 700; subpasta por tarefa apagada ao terminar; limpeza total na
  inicialização.

### Arquivos criados
- `package.json`, `package-lock.json`, `vite.config.ts`, `vitest.config.ts`, `tsconfig*.json`,
  `eslint.config.js`, `index.html`, `scripts/vitest.mjs`, `assets/icon.png` (ícone próprio).
- `src/main.ts`, `src/App.vue`, `src/style.css` (tema escuro/claro por variáveis CSS).
- `src/i18n/` (pt-BR), `src/lib/` (tipos, API, utilidades, diálogos).
- `src/stores/` (settings, queue, ui, history) e testes `*.test.ts`.
- `src/components/` (Sidebar, DropZone, QueueList virtualizada, QueueRow, ItemPanel,
  PreviewPane, OptionsPanel, CommandPalette, StateMessage, fields/*) e `src/views/` (Convert,
  History, Settings).
- `src-tauri/` (Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/,
  src/{main,lib,commands,jobs,storage,platform}.rs).

### Verificação
- `npm run typecheck`, `npm run lint` e `npm test` (14 testes) sem erros; `npm run build` ok.
- `cargo clippy --workspace --all-targets -D warnings` limpo; testes Rust do app (storage, jobs).
- Execução real com `npm run tauri dev` no Windows: importação de 3 BMPs (agrupados em ordem
  natural) e um XTCH pelo diálogo, pré-visualização original × e-ink, conversão em lote com
  progresso, regra de conflito "(2)", SHA-256 exibido e histórico registrado.

---

## 2026-12-17 — Etapa 4 (TXT, EPUB e paginação)

### Decisões
- **D-A10 — Escritor EPUB próprio.** O `epub-builder` traria uma segunda versão do `zip` (ou
  dependeria do comando `zip` do sistema). O escritor em `core/src/epub/mod.rs` gera EPUB 3 com
  `mimetype` sem compressão em primeiro lugar, `nav.xhtml` (sumário + landmarks), `toc.ncx` para
  leitores EPUB 2, capa (`cover-image`), metadados Dublin Core, identificador UUID derivado do
  conteúdo e capítulos divididos em títulos de nível 1–2 ou quebras de página. Validado pelo
  **EPUBCheck 5.4.0** nos testes.
- **D-A11 — Leitor EPUB.** Limites de entradas, tamanho total e razão de compressão; leitura real
  limitada (o cabeçalho pode mentir); caminhos absolutos, com `..`, `\` ou `:` recusados; nada é
  extraído para disco. DRM: `rights.xml` ou `encryption.xml` com algoritmo diferente da
  ofuscação de fontes (IDPF/Adobe). XHTML convertido em blocos (títulos, parágrafos, `<br>`,
  imagens internas); `script`, `style`, formulários, mídia e links externos ignorados, com aviso.
  Entidades HTML comuns resolvidas por tabela própria. XHTML malformado é lido até o erro.
- **D-A12 — Paginação com typst 0.15.** `World` isolado em memória (só o arquivo principal, as
  imagens do documento e as fontes embutidas; acesso a qualquer outro arquivo é negado). O texto
  vai para o typst apenas como literais de string, sem interpretação de marcação. Página =
  resolução do aparelho / ppi; hifenização pelo idioma do documento (padrão `pt`). Títulos de nível
  1–2 iniciam página e viram capítulos (consultados pelo introspector via rótulo), gravados no
  sumário do XTC/XTCH e do PDF. Imagens convertidas para PNG em cinza e reduzidas para caber na
  área útil. Para PDF, `typst-pdf` gera o arquivo direto, com texto pesquisável.
- **D-A13 — Fonte sem serifa.** O `typst-assets` não tem sans-serif utilizável (as Foxit são
  Type1). Embutida a **Atkinson Hyperlegible** (OFL-1.1, Braille Institute), baixada de
  google/fonts e registrada em `core/assets/fonts/SHA256SUMS`.
- **D-A14 — Paginado → texto.** Usa o texto embutido de cada página (PDF) e OCR só nas páginas sem
  texto; capítulos da origem viram títulos.
- **D-A15 — Refluxo de PDF com texto (issue #6).** Por padrão (`pdfLayout: reflow`), um PDF com
  texto em pelo menos metade das páginas é extraído para o modelo refluível e diagramado de novo
  para a tela; "Página inteira" (`page`) mantém o comportamento anterior, e PDFs digitalizados
  continuam como imagem. A extração (`core/src/formats/pdf/flow.rs`) usa os caracteres do PDFium:
  - **linhas** pelas quebras do PDFium e pela posição; **parágrafos** por espaçamento maior que o
    típico, recuo da primeira linha, mudança de tamanho, item de lista ou linha curta com ponto
    final; hifenização de fim de linha desfeita; parágrafo que continua na página seguinte é unido;
  - **títulos** pelo tamanho da fonte acima de 1,15× o corpo (o tamanho mais usado), com níveis
    pela ordem dos tamanhos; linha isolada em negrito vira o nível mais baixo. O corpo é a moda,
    não a média: a média é puxada pelos títulos, a moda não. Capítulos (`chapters.rs`), em ordem
    de confiança:
    1. **marcadores do PDF**, quando existem;
    2. **sumário impresso**: uma linha só com "Sumário", "Sumario", "Sumary", "Summary", "Índice",
       "Contents" ou "Conteúdo", seguida de entradas numeradas ou com número de página, em uma ou
       mais páginas. Entrada que é só número ("III ....... 19", como em *A Revolução dos Bichos*)
       vale e é comparada por igualdade. Com duas entradas ou mais encontradas entre os títulos
       (pelo tamanho ou negrito, depois do sumário, com tolerância a erros de OCR), o sumário
       **confirma o estilo**: todos os títulos do nível com mais entradas encontradas viram
       capítulo, mesmo os que não batem com uma entrada; acima desse nível, só os que batem (o
       nome do livro não vira capítulo). A primeira versão aceitava só os títulos encontrados e,
       com entradas romanas descartadas por terem menos de 3 letras, deixou *A Revolução dos
       Bichos* com 3 dos 10 capítulos. Entradas sem título encontrado abrem capítulo na página
       impressa, corrigida pela diferença entre a numeração do livro e a do arquivo;
    3. **cabeçalhos corridos** "Capítulo N: Título", repetidos em duas páginas ou mais (três
       capítulos ou mais): abrem o capítulo na página de abertura, que não tem cabeçalho, quando
       ela não tem título reconhecível (no *Código Limpo*, "Funções" só existe no desenho);
    4. sem nada disso, pelo tamanho: o primeiro nível que aparece três vezes ou mais. Títulos que
       aparecem uma ou duas vezes no alto (nome do livro, autor) não ocupam o lugar dos capítulos.
       Se nenhum tamanho se repete e há linhas isoladas em negrito (do tamanho do corpo) três vezes
       ou mais, elas são os capítulos; senão, o nível 1 (ou também o 2, se o 1 aparecer uma ou duas
       vezes). Número de capítulo grande no alto da página ("IV") não é descartado como número de
       página;
  - **alinhamento** por parágrafo (centralizado, à direita, justificado, à esquerda) comparando as
    linhas com a coluna de texto da página;
  - **cabeçalhos, rodapés repetidos e números de página** (faixa de 9% no alto e embaixo) saem;
    texto girado é ignorado;
  - **imagens** e desenhos vetoriais (grupos de 8 ou mais traços próximos,
    com as legendas pequenas ao redor e no máximo 400 caracteres dentro) são recortados
    da página renderizada a 216 ppi e inseridos pela posição vertical; o texto dentro de um desenho
    sai do fluxo. Pedaços de imagem que se tocam (tiras, mosaicos) são unidos. Imagem da página
    inteira sob o texto é fundo (descartada) se tiver menos de 12% de tinta fora das linhas; com
    mais, é ilustração com texto por cima (livro infantil) e sai recortada acima ou abaixo do
    texto, se a parte livre tiver 45% da altura. Na primeira página, vira a capa. Não se usa a extração de imagens do
    pdfium-render (`get_processed_image*`): ela altera a página aberta, que depois sai em branco;
  - **código-fonte** (fonte de largura fixa) mantém quebras de linha e recuo, em fonte mono;
  - **digitalização com OCR** (`scan.rs`; texto invisível sobre foto da página inteira): o OCR acerta
    a prosa, mas erra símbolos (`{` vira `(`), não marca estilo e não traz figuras. A foto completa:
    capa e figuras recortadas pela densidade de tinta fora do texto; código detectado pelo passo
    constante entre palavras e **recortado linha a linha**, sem redigitar, e quebrado entre palavras
    na largura da tela (`processing/facsimile.rs`); negrito pela espessura do traço; tamanhos de
    letra reduzidos a poucas faixas, porque os do OCR oscilam 15%;
  - cabeçalhos que mudam a cada seção saem pela posição: isolados na mesma altura em 40% das páginas.
  **A fonte do livro não é preservada**; vale a do menu. A primeira versão a reaproveitava e, numa
  digitalização do Internet Archive, usou a `GlyphLessFont` do OCR, em que toda letra é um retângulo:
  o livro saiu ilegível. Fontes embutidas não são confiáveis o bastante para ser o padrão.
  Títulos têm
  tamanho por nível (1,7 / 1,45 / 1,25 / 1,12 / 1,05 × o corpo), não hifenizam, mantêm a quebra de linha escolhida pelo autor e ficam
  junto do parágrafo seguinte. O alinhamento (`align`: original, justify, left) muda só o corpo do
  texto; centralizado e à direita da origem são mantidos. Migração de preferências v3: `justify:
  false` vira `align: left`.
  Limitações: tabelas com muito texto viram parágrafos (as pequenas, com grade, viram imagem), colunas
  dependem da ordem de leitura do PDFium, fórmulas saem como texto corrido.

### Arquivos criados
- `core/src/epub/{mod.rs,html.rs}`, `core/src/layout.rs`, `core/assets/fonts/*` (4 TTF + OFL.txt +
  SHA256SUMS), `core/tests/text_pairs.rs`, `scripts/fetch-epubcheck.sh`.

### Verificação
- Pares TXT→XTC/XTCH/PDF/BMP/EPUB, EPUB→TXT/XTCH/PDF/EPUB, PDF com texto→EPUB; opções de fonte e
  margem alteram a paginação; TXT binário e EPUB falso recusados; DRM, zip bomb e caminhos
  maliciosos recusados; proptest no leitor de EPUB e no parser XHTML.
- Inspeção visual de páginas diagramadas (justificação e hifenização em português corretas).

---

## 2026-12-17 — Etapa 5 (OCR)

- **D-O1** — `core/src/ocr.rs` localiza o Tesseract (`TESSERACT_PATH` → caminho configurado →
  `Program Files\Tesseract-OCR` → `PATH`), lista os idiomas instalados e usa apenas os pedidos que
  existem (`por+eng`). Executa sem shell, sem janela de console no Windows, com prazo e
  cancelamento (o processo é encerrado). A imagem vai para a pasta temporária privada da tarefa.
- **D-O2** — Antes de converter, a interface mostra o aviso "O texto será reconhecido por OCR…".
  Com o OCR desligado e origem sem texto, a conversão falha com `ocr_unavailable`.
- **D-O3** — PDF de origem só com imagens convertido para PDF continua sem camada de texto (OCR para
  PDF pesquisável fica fora do MVP); o aviso `pdf_image_only` informa isso.
- **Pendência:** o Tesseract não está instalado nesta máquina Windows (o instalador exige
  administrador). Os testes de OCR real rodam onde ele existe (Docker/CI Linux); no Windows, são
  pulados com aviso.

---

## 2026-12-17 — Etapa 6 (empacotamento, Docker, CI, documentação)

### Decisões
- **D-P1 — Instaladores Windows:** NSIS (instalação por usuário, pt-BR/en) e MSI (pt-BR e en-US).
  PDFium e sua licença vão como recurso em `pdfium/`; o app aponta para essa pasta na
  inicialização. WebView2 instalado pelo bootstrapper, se faltar.
- **D-P2 — Pacotes Linux:** `.deb` (depende de `tesseract-ocr`, `-por`, `-eng`) e `.rpm`
  (`tesseract`, `tesseract-langpack-por`, `-eng`), com PDFium em recursos.
- **D-P3 — Versões do Tauri alinhadas:** crates 2.12/2.8 exigem `@tauri-apps/api` 2.12.x e
  `@tauri-apps/plugin-dialog` 2.8.x (o build recusa versões diferentes).
- **D-D1 — Docker:** imagem `rust:1.100.1-slim-trixie` fixada por digest; Node 24.24.0 com
  SHA-256; WebKitGTK 4.1, Tesseract (por/eng) e Java 21 (EPUBCheck) via apt; `cargo-audit` 0.23.0.
  Usuário `dev` (uid 1000), `no-new-privileges`, `cap_drop: ALL`, `test` e `gui` sem rede, caches
  em volumes nomeados, limites `APP_CPUS`/`APP_MEM`. O contexto de build é vazio (`.dockerignore`).
- **D-C1 — CI (GitHub Actions):** ações fixadas por SHA; verificações (fmt, clippy, testes, lint,
  tipos, Vitest, build) em Ubuntu 24.04 e Windows 2025; pacotes `.deb/.rpm` e `.exe/.msi` como
  artefatos; ponta a ponta com `tauri-driver` 2.1.0 (WebKitWebDriver + Xvfb no Linux, msedgedriver
  da versão do Edge no Windows); auditoria (`cargo audit`, `cargo deny` de licenças, `npm audit`);
  fuzzing de 60 s por alvo com nightly.
- **D-C2 — macOS** fica fora do CI por decisão de escopo (o código não depende de Windows/Linux).

### Arquivos criados
- `src-tauri/tauri.windows.conf.json`, `src-tauri/tauri.linux.conf.json`.
- `Dockerfile`, `docker-compose.yml`, `.dockerignore`, `.gitignore`.
- `.github/workflows/ci.yml`, `deny.toml`.
- `e2e/app.test.mjs` (selenium-webdriver + `node:test`), script `npm run test:e2e`.
- `fuzz/` (6 alvos: sniff, xtc_reader, xtg_xth_decode, epub_reader, xhtml_parse, txt_decode).
- `README.md`, `LICENSE`, `docs/LICENCAS.md`, `docs/ROTEIRO-APARELHO.md`.

### Verificação
- `npm run tauri build` no Windows gerou `eReader Convert_0.1.0_x64-setup.exe` (20 MB) e dois MSI
  (29 MB), com `pdfium/pdfium.dll` incluído.

### Validação do Docker (Docker Desktop 29.4, Compose 5.1)
- `docker compose build`: imagem montada.
- `setup`: crates, npm, PDFium Linux (SHA-256 conferido) e EPUBCheck baixados.
- `test` (sem rede): fmt, clippy, 107 testes Rust (inclui **OCR real com Tesseract** e
  **EPUBCheck**), ESLint, vue-tsc, 14 testes Vitest e build do frontend — todos passando.
  Observação: rodar builds no Windows e no contêiner **ao mesmo tempo** falha com
  "Operation not permitted" porque ambos gravam `src-tauri/gen/schemas` pela pasta compartilhada.
- `build`: `eReader Convert_0.1.0_amd64.deb` e `eReader Convert-0.1.0-1.x86_64.rpm` (31 MB cada),
  copiados para `dist-packages/`.
- `audit`: 0 vulnerabilidades após a exceção D-SEC1; 9 avisos de crates sem manutenção
  (transitivos do Tauri/GTK e do typst, sem correção disponível). `npm audit`: 0.
- `dev`: terminal funcional. `docker compose config -q`: válido.
- `gui`: **não validado** nesta máquina (exige host Linux com X11).

### Segurança
- **D-SEC1 — Exceção no cargo-audit** (`.cargo/audit.toml`): RUSTSEC-2026-0194/0195 em
  `quick-xml 0.38.4`, que chega só por `typst → hayagriva → citationberg` (estilos CSL de
  bibliografia embutidos). O app não gera bibliografias e o `World` do typst nega acesso a
  arquivos; nenhum XML do usuário passa por essa versão. O projeto usa `quick-xml 0.42`
  (corrigida). Remover quando o typst atualizar a dependência.

### Ponta a ponta (Windows)
- `tauri-driver` 2.1.0 + `msedgedriver` 159.0.4402.55 (mesma versão do WebView2): 4 testes
  passando (tela inicial, perfil Xteink, navegação pela barra lateral, paleta de comandos).
- O teste aceita `TAURI_NATIVE_DRIVER` para indicar o driver nativo fora do PATH.

### Pendências conhecidas
- Instalar o Tesseract no Windows (UB Mannheim, idioma Portuguese) para usar OCR nesta máquina.
- Roteiro no aparelho real (`docs/ROTEIRO-APARELHO.md`), em especial a polaridade do XTC (D-F1)
  e a resolução do X4 Pro.
- Serviço `gui` do Docker e CI no GitHub (o repositório ainda não foi criado, por decisão do
  usuário).

## 2026-12-17 — Repositório

- A pedido do usuário, o projeto foi versionado com git (branch `main`) e enviado para
  https://github.com/viniciusderibeiro/eReader_Convert. Commit inicial `846b00a`: 135 arquivos;
  `target/`, `node_modules/`, `vendor/`, `dist-packages/` e `src-tauri/gen/` ficam fora pelo `.gitignore`.
- O workflow `.github/workflows/ci.yml` passa a rodar a cada push em `main` e em pull requests;
  a primeira execução no GitHub ainda precisa ser conferida.

---

## 2026-12-17 — Etapa 7 (organização e experiência de uso)

Os registros anteriores citam os caminhos da época. Correspondência: `core/` → `backend/core/`,
`src-tauri/` → `backend/app/`, `fuzz/` → `backend/fuzz/`, `src/` e `e2e/` → `frontend/`,
`requirementsGathering.md` → `docs/projeto/REQUISITOS.md`.

### Decisões
- **D-R1 — Docker removido** (substitui D-D1). O aplicativo não dependia dele e o CI já executa as
  mesmas verificações e gera os pacotes Linux. Perde-se o ambiente Linux pronto em máquinas Windows.
- **D-R2 — Outros itens removidos:** ícones `64x64.png` e `icon.icns`; tipos de biblioteca `staticlib`
  e `cdylib` (só para celular); `TAURI_DEV_HOST` no Vite; funções sem uso `page_size_points` e
  `set_tesseract_path` (o "caminho configurado" citado em D-O1 nunca foi usado).
- **D-R3 — Pastas.** Workspace Cargo em `backend/`, interface em `frontend/` e recursos em `assets/`.
  O `package.json` fica na raiz porque o CLI do Tauri precisa enxergar as duas partes. No núcleo, os
  módulos foram agrupados em `formats`, `conversion`, `processing` e `support`; os caminhos curtos
  (`ereader_core::pdf` etc.) continuam válidos por reexportação. O EPUB foi dividido em leitor e
  escritor, como o PDF.
- **D-R4 — Testes irmãos.** `writer.rs` → `writer_test.rs`, `queue.ts` → `queue.test.ts`, na mesma
  pasta. Em Rust, `#[path]` mantém o teste como submódulo, com acesso a itens privados.
- **D-U9 — Destino perguntado a cada conversão.** Um documento abre "Salvar como"; vários, uma única
  escolha de pasta. `outputDir` passou a ser só a pasta sugerida. Cancelar não altera a fila. O destino
  e as opções são fixados no clique: mudar o painel durante a fila não afeta o que já foi pedido
  (ajusta D-U4).
- **D-U10 — Substituição confirmada na janela.** Quando o sistema confirma a substituição, a conversão
  usa `overwrite`. Exceções, em que vale a regra das configurações porque o nome final pode ser outro:
  extensão não digitada e BMP (`nome_001.bmp`…).
- **D-U11 — Abrir o resultado.** Comandos `open_output` e `reveal_output`, com o crate
  `tauri-plugin-opener` chamado só pelo Rust: nenhuma permissão nova para a interface além de
  `dialog:allow-save`. Só abrem arquivos existentes com extensão suportada. Sem programa associado, o
  arquivo é mostrado na pasta.

### Correções encontradas no caminho
- `retry` durante outra conversão deixava o item "Na fila" para sempre.
- `dirname("E:\a.pdf")` devolvia `E:`, que no Windows não é a raiz da unidade (cartão SD).
- `fetch-pdfium.ps1` informava sucesso mesmo se a extração falhasse (ao ser chamado do Git Bash).
- Os scripts `.sh` estavam sem permissão de execução no git, o que impediria o CI no Linux.

### Verificação (Windows)
- Backend: 116 testes passando; `cargo fmt` e Clippy sem avisos. Frontend: 70 testes, lint e tipos.
- `npm run tauri build -- --debug --no-bundle` e 5 testes de ponta a ponta no aplicativo real, além de
  uma conversão TXT → PDF e XTCH com pasta e nome escolhidos.
- Usada a toolchain GNU do Rust. Nela, o executável de testes do app só inicia com o manifesto Common
  Controls v6, incluído à parte; a toolchain do projeto é a MSVC.
- **Não verificado:** pacotes instaladores, Linux, OCR real e EPUBCheck (dependem do CI), nem a
  abertura do arquivo em um programa externo.

### Instalação e atualização
- **D-P4 — Pasta `setup/`.** `npm run setup` gera o pacote do sistema atual e o copia para a
  raiz. No Windows, só o NSIS (`.exe`), que dispensa administrador; o MSI continua no CI. Os binários
  ficam fora do git.
- **D-P5 — Versão única.** O número fica no `package.json`; o `tauri.conf.json` aponta para ele e a tela
  Sobre o lê do aplicativo.
- **D-P6 — Atualização manual.** Executar o setup novo por cima do antigo. A atualização automática
  exigiria rede, chave de assinatura e um local de publicação.

## 2026-12-17 — Motor de conversão (issue #5), pré-visualização e fim do CI

### Decisões
- **D-C3 — CI removido** (substitui D-C1), a pedido do usuário. As verificações passam a ser manuais,
  conforme `docs/desenvolvimento.md`; sem elas, Linux e `.msi` só são testados por quem os gerar.
- **D-I1 — Supersampling efetivo.** O PDF é renderizado com pelo menos 2× a resolução final *depois* do
  recorte e da divisão: se eles ampliam a página, ela é renderizada de novo, maior (até 3×).
- **D-I2 — Recorte ligado por padrão**, deixando no mínimo metade da página em cada direção, para uma
  página quase vazia não virar letras gigantes. A sobra até a proporção da tela é preenchida com a própria
  página, e o texto fica na posição do original (no topo, em fins de capítulo).
- **D-I3 — Divisão em 2 ou 3 faixas**, desligada por padrão porque muda o número de páginas e a posição
  do aparelho. Sobreposição de 8%; os cortes procuram o espaço entre linhas. Páginas largas não são
  divididas. Capítulos apontam para a primeira faixa; em PDF, o texto pesquisável fica nela.
- **D-I4 — Curva de tons local.** Papel (232+) vira branco e cinza-escuro (até 48) vira preto, gama
  1,15, só onde o papel predomina. Aplicada à página inteira, apagava as sombras das fotos.
- **D-I5 — Nitidez** 3×3 depois do redimensionamento; não se aplica a imagens já no tamanho da tela.
- **D-I6 — Atkinson é o padrão**, com intensidade 1,0; Floyd-Steinberg fica para fotografias.
- **D-I7 — Origens prontas.** XTC/XTCH não são recortados nem realçados; EPUB e TXT já saem diagramados
  para a tela e não são recortados, divididos nem girados.
- **D-S1 — Preferências v2.** A v1 gravava os padrões antigos como se fossem escolhas; a migração
  descarta só `cropMargins: false` e `ditherStrength: 0.8`. Presets não mudam.
- **D-U12 — Prévia.** Uma geração por vez; os botões de página não são bloqueados, e o pedido mais novo
  vence. O texto diagramado de EPUB e TXT fica em memória entre uma página e outra.

### Correção
- Salvar as preferências substituía o objeto observado, o que disparava outra gravação e outra prévia,
  em laço (12 gravações em 5 s para uma mudança). Era a causa da pré-visualização piscando.

## 2026-12-21 — Etapa 9 (plataforma web em contêineres)

O usuário mudou a plataforma principal para web, com as tecnologias em contêineres do Docker. Respostas
às perguntas de escopo: cada pessoa executa na própria máquina, sem servidor público nem login; o
aplicativo desktop é removido (continua no histórico do git, até o commit `e551929`).

### Decisões
- **D-W1 — Desktop removido** (substitui D-P1 a D-P6, D-R1 e D-U9 a D-U11): Tauri, instaladores, pasta
  `setup/` e o ponta a ponta com `tauri-driver`. O núcleo de conversão (`backend/core`) foi mantido.
- **D-W2 — Dois contêineres.** `web` (nginx com a interface) repassa `/api` para `api` (Rust, PDFium e
  Tesseract). Só `web` publica porta, e apenas em `127.0.0.1`. A `api` fica em rede interna, sem internet.
- **D-W3 — API em Axum.** Reaproveita o núcleo em Rust no mesmo processo. O progresso segue em NDJSON na
  resposta do próprio pedido de conversão, o que dispensa WebSocket. Fechar a conexão cancela o trabalho.
- **D-W4 — Envio em fluxo.** O arquivo vai no corpo do pedido e é gravado em disco sem passar inteiro pela
  memória. Se o servidor já o apagou, a interface o reenvia sozinha.
- **D-W5 — Resultado por download**, individual ou em ZIP, sempre como anexo. Não há mais pasta de destino
  nem regra de conflito: isso cabe ao navegador.
- **D-W6 — Retenção de 24 h** para resultados (`ERC_RETENTION_HOURS`) e 1 h para ZIPs; os envios são
  apagados ao reiniciar. Preferências e histórico ficam no volume `data`.
- **D-W7 — Proteção contra outros sites.** Um serviço em localhost é alcançável por qualquer página aberta
  no navegador. A API confere `Host` (contra *DNS rebinding*) e `Origin`/`Sec-Fetch-Site`. A rota de saúde
  fica fora dessa conferência porque só informa que o servidor está de pé.
- **D-W8 — Isolamento.** Contêineres sem root, com sistema de arquivos somente leitura, sem *capabilities*
  e com limites de CPU e memória. Imagens fixadas por digest.
- **D-W9 — Porta 8480.** A 8080 é muito disputada: já estava ocupada por outro projeto nesta máquina.
- **D-W10 — Playwright** em Chromium e Firefox, no aplicativo como é entregue. O teste acessa o nginx pelo
  nome `ereader` porque os navegadores promovem o nome `web` a HTTPS.
- **D-W11 — `package.json` em `frontend/`** (ajusta D-R3), pois só a interface usa Node. O
  `package-lock.json` deve ser gerado no Linux: o do Windows omite pacotes opcionais e quebra o `npm ci`.

### Arquivos criados
- `compose.yaml`, `compose.dev.yaml`, `compose.test.yaml`, `.env.example`, `.dockerignore`.
- `backend/Dockerfile`; `frontend/Dockerfile`, `frontend/nginx.conf`, `frontend/.dockerignore`.
- `backend/server/` (antes `backend/app/`): novos `files.rs`, `archive.rs`, `guard.rs` e `error.rs`;
  `api.rs`, `convert.rs`, `jobs.rs`, `storage.rs` e `main.rs` adaptados, com os testes ao lado.
- `frontend/src/composables/useDownload.ts`, `frontend/playwright.config.ts`, `frontend/e2e/app.spec.ts`.

### Correções encontradas no caminho
- Nomes longos passavam do limite de 255 bytes do Linux ao receber sufixo e extensão.
- O título de um grupo de BMPs trazia o número da primeira página.
- O botão "Salvar" das configurações ignorava o clique dado durante a gravação automática, e a tela
  confirmava "Configurações salvas" mesmo quando a gravação falhava. Agora as gravações são feitas uma
  por vez e a confirmação só aparece em caso de sucesso.

### Verificação (contêineres, Docker Desktop no Windows)
- `test-backend`: `cargo fmt`, Clippy e 155 testes, incluindo OCR real e EPUBCheck.
- `test-frontend`: ESLint, tipos, 76 testes e build.
- `e2e`: 6 testes em cada navegador, 12 passando.
- `audit`: `cargo audit` e `cargo deny` sem falhas.
- Manual: `Host` estranho recusado (403), `api` sem internet e sem root, preferências mantidas após
  `docker compose down` e `up`, ambiente de desenvolvimento em `http://localhost:5173`.
- **Não verificado:** Docker em um host Linux, Safari e o roteiro no aparelho Xteink (D-F1, X4 Pro).
