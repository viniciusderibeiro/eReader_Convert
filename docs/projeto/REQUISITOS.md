# Central de conversão de PDF para XTC

Você é um desenvolvedor sênior em Rust e Vue. Construa um aplicativo web de código aberto, executado em contêineres do Docker na máquina de cada pessoa, que converta arquivos entre os formatos `.pdf`, `.xtc`, `.xtch`, `.epub`, `.txt` e `.bmp`, em qualquer direção, validando cada entrada com segurança e otimizando a saída para telas e-ink. Todo o processamento é local: os documentos não saem do computador.

### Formatos de entrada e saída

Qualquer formato pode ser convertido em qualquer outro.

| Formato | Conteúdo esperado na saída                                    |
| ------- | ------------------------------------------------------------- |
| `.pdf`  | Documento paginado, com texto pesquisável quando houver texto |
| `.xtc`  | Documento de várias páginas em 1 bit (páginas XTG)            |
| `.xtch` | Documento de várias páginas em 4 tons de cinza (páginas XTH)  |
| `.epub` | Texto refluível, com capa, metadados, sumário e imagens       |
| `.txt`  | Texto em UTF-8, na ordem de leitura                           |
| `.bmp`  | Uma imagem por página, numerada em sequência                  |

Regras de conversão:

- **Entrada paginada ou em imagem** (PDF sem texto, XTC, XTCH, BMP) para `.txt` ou `.epub` refluível: usar OCR local, em português e inglês, avisando que o resultado pode conter erros.
- **Entrada em texto** (EPUB, TXT) para PDF, XTC, XTCH ou BMP: paginar conforme o perfil do dispositivo, com fonte, tamanho e margens ajustáveis. A diagramação do EPUB pode ser simplificada.
- **Vários BMPs** podem formar um único documento, em ordem natural dos nomes e reordenáveis pelo usuário.
- XTC ↔ XTCH: converter entre 1 bit e 4 tons não recupera tons já perdidos.

### Dispositivos

| Perfil            | Formatos                        | Resolução                         |
| ----------------- | ------------------------------- | --------------------------------- |
| Xteink X4 Classic | Todos, com XTC/XTCH como padrão | 480 × 800                         |
| Xteink X4 Pro     | Todos, com XTC/XTCH como padrão | 480 × 800 (confirmar no aparelho) |

O MVP atende apenas a linha Xteink. Kobo e Kindle ficam fora do escopo; se voltarem, XTC e XTCH não devem ser oferecidos para eles. Os perfis ficam em arquivos de configuração, para incluir aparelhos sem alterar o código (cada perfil declara os formatos que aceita).

### Fidelidade da conversão

- O arquivo original nunca é alterado.
- Nenhuma página é perdida, duplicada ou reordenada.
- Priorizar a legibilidade na resolução do aparelho: recorte de margens, rotação, contraste e dithering (Floyd-Steinberg) ajustáveis.
- Informar ao usuário as perdas inerentes ao formato (cores, layout, imagens).
- Antes de converter, avisar quando o resultado depender de OCR ou simplificar o layout.

### Referências

Estude antes de implementar:

- https://github.com/chazeon/xtctool: ferramenta em Python (GPL-3.0). Referência para os formatos XTG, XTH e XTC (leitura e escrita) e para o dithering. Ver o documento `XTC-XTG-XTH-XTCH.md`.
- https://github.com/KnifeLemon/Filee: conversor offline em C#/.NET (MIT). Referência para a experiência de arrastar e soltar, conversão em lote e histórico.

Licença do projeto: MIT. Não copie nem traduza código do xtctool. Se isso for necessário, o projeto passa a ser GPL-3.0. Verifique a licença de cada dependência.

## Tecnologias

### Backend

Algoritmo em Rust (edição estável atual), seguindo as boas práticas de:

- https://doc.rust-lang.org/book/
- https://rust-lang.org/pt-BR/learn/

#### Arquitetura

- `core`: crate de conversão, sem dependência do servidor.
- `server`: API HTTP (Axum), armazenamento, envios e downloads.
- Cada formato tem um leitor e um escritor que passam por um modelo intermediário comum (páginas, texto, imagens e metadados). Não criar um conversor para cada par de formatos.

#### Bibliotecas sugeridas

`pdfium-render` (leitura, renderização e geração de PDF), `image` (BMP e processamento), `zip` e `quick-xml` (leitura de EPUB), `typst` (paginação de texto), Tesseract pela linha de comando (OCR), `serde`, `thiserror`, `tracing`, `rayon`. Evite MuPDF, por causa da licença AGPL.

#### Validação e segurança

- Conferir a assinatura e a estrutura do arquivo, não apenas a extensão. TXT: validar a codificação.
- EPUB: proteger contra zip bomb e caminhos maliciosos; bloquear scripts e recursos externos. Recusar arquivos com DRM.
- Rejeitar arquivos corrompidos, com mensagem clara. Para PDF protegido, pedir a senha, sem armazená-la.
- Limites configuráveis de tamanho (padrão 500 MB), número de páginas (padrão 5.000), dimensões de renderização e tempo de processamento.
- Nunca executar JavaScript, anexos ou links contidos nos arquivos.
- Calcular SHA-256 da origem e da saída.
- Gravar em arquivo temporário e renomear somente após o sucesso. Cada conversão grava em uma pasta própria.
- Sanitizar nomes e caminhos de saída.
- Sem `unwrap()` em entrada externa e sem `unsafe` sem justificativa documentada.

#### Desempenho

- Processar página a página, sem carregar o documento renderizado inteiro na memória.
- Paralelismo limitado conforme o hardware.
- Progresso por página e cancelamento a qualquer momento.

### Design

A interface se inspira na experiência do Obsidian (https://obsidian.md). O Obsidian **não é de código aberto**: use-o apenas como referência visual, sem copiar código, CSS, ícones ou marca.

- Tema escuro como padrão, com opção clara e de sistema.
- Barra lateral estreita, painel central e painel de opções à direita.
- Visual sóbrio, denso e sem excesso de bordas, com uma cor de destaque.
- Paleta de comandos (`Ctrl/Cmd + P`) e atalhos de teclado.
- Estados vazios, de carregamento, de sucesso e de erro em todas as telas.
- Navegação por teclado, foco visível e contraste adequado.
- Textos em português do Brasil, preparados para tradução.

### Frontend

Vue 3 (Composition API, `<script setup>`) e TypeScript, com Vite.

- https://vuejs.org/

#### Responsabilidades

O frontend cuida apenas da interação. Leitura, validação e conversão são exclusivas do backend.

#### Bibliotecas

- **Pinia:** fila de conversão e preferências.
- **Tailwind CSS:** estilização, com variáveis CSS para os temas.
- **Lucide:** ícones.

#### Telas e componentes

- **Barra lateral:** Conversão, Histórico e Configurações.
- **Área de importação:** arrastar e soltar ou selecionar, um ou vários arquivos dos formatos suportados.
- **Fila:** nome, tamanho, páginas, status, progresso, cancelar e tentar de novo.
- **Painel de opções:** formato, perfil do dispositivo, orientação, margens, contraste e dithering. Exibir somente o que se aplica à escolha.
- **Pré-visualização:** página original ao lado da simulação e-ink, gerada pelo mesmo código da conversão.

#### Comunicação

- API HTTP na mesma origem (`/api`); progresso linha a linha (NDJSON).
- O arquivo é enviado uma vez, com progresso, e depois referido por um identificador. O navegador nunca informa caminhos do servidor.
- Erros retornam com código e mensagem. A interface explica quando o servidor está parado e permite tentar de novo.

#### Desempenho e segurança

- Virtualização de listas longas e pré-visualizações sob demanda.
- Envios e downloads em fluxo, sem carregar o arquivo inteiro na memória.
- Sem login, por atender só o próprio computador: porta publicada em `127.0.0.1`, verificação de `Host` e de origem.
- Content Security Policy ativa, sem scripts ou recursos remotos.

### Contêineres

- Cada tecnologia em seu contêiner: `web` (nginx com a interface) e `api` (Rust, PDFium e Tesseract). Um único comando inicia tudo: `docker compose up -d --build`.
- Desenvolvimento e testes também em contêineres; só o Docker é exigido no computador.
- O contêiner que converte não tem acesso à internet.
- Imagens em versões fixas (digest), usuário sem root, sem capabilities, sistema de arquivos somente leitura e limites de CPU e memória.

### Testes

- **Unitários (Rust):** validação, processamento de imagem, leitura e escrita de cada formato.
- **Integração:** todos os pares de conversão, com arquivos de exemplo de cada formato (texto, escaneado, imagens, senha, corrompido, muito grande), sem material protegido por direitos autorais.
- **Arquivos de referência:** comparar cabeçalho, número de páginas e pixels das saídas. Validar EPUB com o EPUBCheck.
- **Robustez:** `proptest` e `cargo-fuzz` na leitura de entradas.
- **Frontend:** Vitest e Vue Test Utils.
- **Ponta a ponta:** Playwright em Chromium e Firefox, contra os contêineres como são entregues.
- **Antes de publicar (manual; CI removido, ver D-C3):** os serviços `test-backend`, `test-frontend`, `e2e` e `audit` do `compose.test.yaml`.
- **Aparelho real:** roteiro manual para abrir os arquivos no Xteink.

### Armazenamento

Seguir o modelo do Filee: arquivos locais em JSON, sem banco de dados, conta ou telemetria.

#### Arquivos enviados e convertidos

- Ficam no volume de dados do Docker, por 24 horas (ajustável). Envios são apagados antes, ao sair da fila.
- O resultado é baixado pelo navegador: um arquivo direto, vários em um ZIP. O nome é o do original.
- Resultados podem ser baixados de novo pelo Histórico enquanto existirem. Limpar o histórico também os apaga.
- Em falha, cancelamento ou fechamento da página, apagar o que a conversão começou a gravar.

#### Dados do aplicativo

No volume de dados:

- `settings.json`: tema, opções, limites e tamanho do histórico.
- `presets.json`: opções de conversão salvas.
- `profiles.json`: perfis de dispositivo.
- `history.json`: origem, saídas, data, status, erros e hashes.

Regras:

- Gravação atômica: escrever em `.tmp` e renomear.
- Arquivo ausente usa os valores padrão. Arquivo corrompido é copiado para `.broken` antes disso.
- Versão do esquema em `settings.json`, com migração entre versões.
- Histórico limitado a 200 itens por padrão (ajustável de 50 a 2.000), podendo ser limpo.
- Não guardar senhas. O conteúdo dos documentos só existe nos envios e resultados temporários.

#### Arquivos temporários

- Pasta privada no volume de dados, com permissão 700.
- Apagar após sucesso, erro ou cancelamento, e na inicialização se sobrarem.

## Decisões de escopo

- **Plataforma principal (2026-12-21): web**, em contêineres do Docker, executada localmente por cada pessoa. O aplicativo desktop (Tauri) e os instaladores foram removidos. Não há versão hospedada em servidor público.
- Dispositivos: apenas a linha **Xteink**.
- Formatos XTG/XTH/XTC/XTCH: seguir a especificação pública `XTC-XTG-XTH-XTCH.md` (gist de CrazyCoder, referenciada pelo README do xtctool). Divergências e escolhas ficam registradas em `docs/projeto/DECISOES.md`.
- Docker (2026-12-21): obrigatório, para uso, desenvolvimento e testes. Substitui a remoção decidida em 2026-12-17.
- Repositório: GitHub, branch `main`.
- Pastas: `backend`, `frontend` e `assets` separados; ver `docs/estrutura.md`.
- Testes: cada arquivo com lógica tem um arquivo irmão de teste na mesma pasta.
- Organização: tarefas em cards de responsabilidade única (`docs/projeto/KANBAN.md`), implementadas de forma incremental (implementar, executar, testar).
- Registro: decisões e processos executados ficam em `docs/projeto/DECISOES.md`. Novas funcionalidades pedidas são incorporadas a este documento.

## Forma de trabalho

Antes de codar, apresente o plano e as dúvidas. Depois, implemente em etapas, cada uma compilando e com testes:

1. Estrutura do projeto, modelo intermediário e validação.
2. Leitura e escrita de PDF, BMP, XTC e XTCH.
3. Interface, fila e pré-visualização.
4. TXT e EPUB, com paginação de texto.
5. OCR.
6. Histórico, configurações, empacotamento e README.
7. Migração para web em contêineres.

Não invente detalhes de formato. Se a especificação for ambígua, pergunte.
