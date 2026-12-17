# Central de conversão de PDF para XTC

Você é um desenvolvedor sênior em Rust, Tauri e Vue. Construa um aplicativo desktop de código aberto, para Windows, Linux e macOS, que converta arquivos entre os formatos `.pdf`, `.xtc`, `.xtch`, `.epub`, `.txt` e `.bmp`, em qualquer direção, validando cada entrada com segurança e otimizando a saída para telas e-ink. Todo o processamento é local e offline.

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

- `core`: crate de conversão, sem dependência do Tauri.
- `src-tauri`: comandos, permissões e integração com a interface.
- Cada formato tem um leitor e um escritor que passam por um modelo intermediário comum (páginas, texto, imagens e metadados). Não criar um conversor para cada par de formatos.

#### Bibliotecas sugeridas

`pdfium-render` (leitura, renderização e geração de PDF), `image` (BMP e processamento), `zip` e `quick-xml` (leitura de EPUB), `epub-builder` (escrita de EPUB), `typst` (paginação de texto), `leptess` com Tesseract (OCR), `serde`, `thiserror`, `tracing`, `rayon`. Evite MuPDF, por causa da licença AGPL.

#### Validação e segurança

- Conferir a assinatura e a estrutura do arquivo, não apenas a extensão. TXT: validar a codificação.
- EPUB: proteger contra zip bomb e caminhos maliciosos; bloquear scripts e recursos externos. Recusar arquivos com DRM.
- Rejeitar arquivos corrompidos, com mensagem clara. Para PDF protegido, pedir a senha, sem armazená-la.
- Limites configuráveis de tamanho (padrão 500 MB), número de páginas (padrão 5.000), dimensões de renderização e tempo de processamento.
- Nunca executar JavaScript, anexos ou links contidos nos arquivos.
- Calcular SHA-256 da origem e da saída.
- Gravar em arquivo temporário e renomear somente após o sucesso. Conflitos de nome seguem a regra definida em Armazenamento.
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

Tauri 2, Vue 3 (Composition API, `<script setup>`) e TypeScript, com Vite.

- https://v2.tauri.app/
- https://vuejs.org/

#### Responsabilidades

O frontend cuida apenas da interação. Leitura, validação e conversão são exclusivas do backend.

#### Bibliotecas

- **Pinia:** fila de conversão e preferências.
- **Tailwind CSS:** estilização, com variáveis CSS para os temas.
- **Lucide:** ícones.
- **Plugin dialog do Tauri:** seleção de arquivos e pasta de destino.

#### Telas e componentes

- **Barra lateral:** Conversão, Histórico e Configurações.
- **Área de importação:** arrastar e soltar ou selecionar, um ou vários arquivos dos formatos suportados.
- **Fila:** nome, tamanho, páginas, status, progresso, cancelar e tentar de novo.
- **Painel de opções:** formato, perfil do dispositivo, orientação, margens, contraste e dithering. Exibir somente o que se aplica à escolha.
- **Pré-visualização:** página original ao lado da simulação e-ink, gerada pelo mesmo código da conversão.

#### Comunicação

- Ações chamam comandos Rust por `invoke`; progresso chega por `Channel`.
- Arquivos são passados pelo caminho, sem trafegar o conteúdo pela interface.
- Erros retornam com código e mensagem.

#### Desempenho e segurança

- Virtualização de listas longas e pré-visualizações sob demanda.
- Capabilities restritas ao mínimo.
- Content Security Policy ativa, sem scripts ou recursos remotos.

### Testes

- **Unitários (Rust):** validação, processamento de imagem, leitura e escrita de cada formato.
- **Integração:** todos os pares de conversão, com arquivos de exemplo de cada formato (texto, escaneado, imagens, senha, corrompido, muito grande), sem material protegido por direitos autorais.
- **Arquivos de referência:** comparar cabeçalho, número de páginas e pixels das saídas. Validar EPUB com o EPUBCheck.
- **Robustez:** `proptest` e `cargo-fuzz` na leitura de entradas.
- **Frontend:** Vitest e Vue Test Utils.
- **Ponta a ponta:** `tauri-driver` em Windows e Linux.
- **CI (GitHub Actions):** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo audit`, lint, checagem de tipos e build nos três sistemas.
- **Aparelho real:** roteiro manual para abrir os arquivos no Xteink, Kobo e Kindle.

### Armazenamento

Seguir o modelo do Filee: arquivos locais em JSON, sem banco de dados, servidor, conta ou telemetria.

#### Arquivos convertidos

- Salvar, por padrão, na mesma pasta do original. O usuário pode escolher outra.
- Nunca sobrescrever o original.
- Se o nome já existir: renomear com ` (2)`, ` (3)` (padrão), substituir ou pular, conforme a configuração.
- Em falha ou cancelamento, apagar o que a própria conversão começou a gravar, sem tocar em arquivos que já existiam.

#### Dados do aplicativo

No diretório de dados do usuário fornecido pelo Tauri:

- `settings.json`: tema, pasta de saída, regra de conflito e limite do histórico.
- `presets.json`: opções de conversão salvas.
- `profiles.json`: perfis de dispositivo.
- `history.json`: origem, saídas, preset, data, status, erros e hashes.

Regras:

- Gravação atômica: escrever em `.tmp` e renomear.
- Arquivo ausente usa os valores padrão. Arquivo corrompido é copiado para `.broken` antes disso.
- Versão do esquema em `settings.json`, com migração entre versões.
- Histórico limitado a 200 itens por padrão (ajustável de 50 a 2.000), podendo ser limpo.
- Não guardar o conteúdo dos documentos nem senhas.

#### Arquivos temporários

- Pasta privada: `%TEMP%` no Windows e o cache do usuário no Linux (`~/.cache`) e no macOS (`~/Library/Caches`), com permissão 700 nesses dois.
- Apagar após sucesso, erro ou cancelamento, e na inicialização se sobrarem.

### Ambiente local com Docker

O projeto usa os arquivos `Dockerfile` e `docker-compose.yml`, na raiz, para desenvolvimento, testes e build. Eles já existem: use-os como base e ajuste somente o necessário.

#### O que deve ser feito

- Criar um `Cargo.toml` de workspace na raiz, incluindo `core` e `src-tauri`.
- Criar o `package.json` com os scripts `lint`, `typecheck`, `test`, `build` e `tauri`.
- Versionar `Cargo.lock` e `package-lock.json`.
- Carregar o PDFium pelo caminho da variável `PDFIUM_DYNAMIC_LIB_PATH` e incluir a biblioteca nos pacotes gerados.
- Declarar nos pacotes a dependência do Tesseract e dos idiomas português e inglês.
- Validar a imagem e todos os serviços, corrigindo o que falhar.
- Documentar o uso no README.

#### Serviços

| Comando                         | Função                                            |
| ------------------------------- | ------------------------------------------------- |
| `docker compose build`          | Monta a imagem                                    |
| `docker compose run --rm setup` | Baixa as dependências                             |
| `docker compose run --rm test`  | Lint, tipos, testes e build do frontend, sem rede |
| `docker compose run --rm build` | Gera os pacotes `.deb` e `.rpm`                   |
| `docker compose run --rm audit` | Verifica vulnerabilidades                         |
| `docker compose run --rm dev`   | Abre um terminal no ambiente                      |
| `docker compose run --rm gui`   | Abre o aplicativo (Linux com X11)                 |
| `docker compose down -v`        | Remove caches e volumes                           |

#### Critérios de controle

- Contêiner sem usuário root e sem privilégios extras.
- Limites de CPU e memória ajustáveis por `APP_CPUS` e `APP_MEM`.
- Testes e interface sem acesso à rede.
- Versões fixas e verificação de integridade nos downloads.
- O Docker cobre apenas Linux; os pacotes de Windows e macOS são gerados pelo CI.

## Decisões de escopo (2026-12-17)

- Plataformas do MVP: **Windows e Linux**. macOS fica fora do MVP (o código não deve impedi-lo).
- Dispositivos: apenas a linha **Xteink**.
- Formatos XTG/XTH/XTC/XTCH: seguir a especificação pública `XTC-XTG-XTH-XTCH.md` (gist de CrazyCoder, referenciada pelo README do xtctool). Divergências e escolhas ficam registradas em `docs/DECISOES.md`.
- Docker: ambiente para que cada desenvolvedor rode o projeto localmente (desenvolvimento, testes e build Linux) sem instalar cada tecnologia. Os arquivos serão criados do zero.
- Repositório git: ainda não criar.
- Organização: tarefas em cards de responsabilidade única (`KANBAN.md`), implementadas de forma incremental (implementar, executar, testar).
- Registro: decisões e processos executados ficam em `docs/DECISOES.md`. Novas funcionalidades pedidas são incorporadas a este documento.

## Forma de trabalho

Antes de codar, apresente o plano e as dúvidas. Depois, implemente em etapas, cada uma compilando e com testes:

1. Estrutura do projeto, modelo intermediário e validação.
2. Leitura e escrita de PDF, BMP, XTC e XTCH.
3. Interface, fila e pré-visualização.
4. TXT e EPUB, com paginação de texto.
5. OCR.
6. Histórico, configurações, empacotamento e README.

Não invente detalhes de formato. Se a especificação for ambígua, pergunte.
