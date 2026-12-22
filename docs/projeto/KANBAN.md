# Quadro de tarefas (MVP)

Estilo GitHub Projects. Cada card tem uma única responsabilidade. Fluxo incremental: implementar → executar → testar → mover para Concluído.

Legenda: `[ ]` Backlog · `[~]` Em andamento · `[x]` Concluído

## Etapa 1 — Estrutura, modelo intermediário e validação
- [x] C01 Workspace Cargo (`core`), rustfmt e clippy
- [x] C02 Erros com código (`CoreError::code`)
- [x] C03 Modelo intermediário (metadados, fluxo de texto, fonte paginada)
- [x] C04 Limites configuráveis (tamanho, páginas, dimensões, tempo)
- [x] C05 Detecção de formato por assinatura (não pela extensão)
- [x] C06 SHA-256 em streaming
- [x] C07 Saída segura: sanitização de nomes, regra de conflito, escrita atômica
- [x] C08 Perfis de dispositivo Xteink (JSON embutido + arquivo do usuário)
- [x] C09 Progresso por página, cancelamento e prazo

## Etapa 2 — PDF, BMP, XTC e XTCH
- [x] C10 Processamento de imagem: escala, rotação, recorte de margens, contraste
- [x] C11 Quantização 1 bit / 4 tons com Floyd-Steinberg ajustável
- [x] C12 Codec XTG (1 bit)
- [x] C13 Codec XTH (4 tons)
- [x] C14 Escritor XTC/XTCH em streaming
- [x] C15 Leitor XTC/XTCH com validação
- [x] C16 Leitor BMP (um ou vários, ordem natural)
- [x] C17 Escritor BMP (uma imagem por página)
- [x] C18 Carregamento do PDFium (`PDFIUM_DYNAMIC_LIB_PATH`) e script de download
- [x] C19 Leitor PDF (renderização, texto, senha)
- [x] C20 Escritor PDF a partir de páginas
- [x] C21 Pipeline paginado → paginado (paralelismo limitado)
- [x] C22 CLI de desenvolvimento (`xconv`) para executar conversões
- [x] C23 Testes de integração dos pares paginados

## Etapa 3 — Interface, fila e pré-visualização
- [x] C24 Projeto Tauri 2 + Vite + Vue 3 + TypeScript
- [x] C25 Tailwind com variáveis de tema (escuro, claro, sistema)
- [x] C26 i18n pt-BR
- [x] C27 Layout: barra lateral, painel central, painel de opções
- [x] C28 Comandos Tauri: inspecionar, converter (Channel), cancelar
- [x] C29 Importação (arrastar e soltar + diálogo) e fila Pinia
- [x] C30 Painel de opções condicional
- [x] C31 Pré-visualização original × simulação e-ink
- [x] C32 Paleta de comandos e atalhos
- [x] C33 Capabilities mínimas e CSP
- [x] C34 Testes Vitest

## Etapa 4 — TXT e EPUB
- [x] C35 Leitor TXT (validação de codificação)
- [x] C36 Escritor TXT
- [x] C37 Leitor EPUB seguro (zip bomb, caminhos, DRM, scripts)
- [x] C38 Escritor EPUB
- [x] C39 Paginação de texto com typst (fontes embutidas)
- [x] C40 Texto → PDF pesquisável (typst-pdf)
- [x] C41 Paginado com texto (PDF) → fluxo de texto

## Etapa 5 — OCR
- [x] C42 OCR com Tesseract (por+eng)
- [x] C43 Paginado sem texto → fluxo via OCR
- [x] C44 Avisos antes da conversão (OCR, perdas de formato)

## Etapa 6 — Histórico, configurações, empacotamento
- [x] C45 settings.json com versão de esquema, migração e `.broken`
- [x] C46 presets.json
- [x] C47 history.json com limite
- [x] C48 Pasta temporária privada e limpeza
- [x] C49 Telas de Histórico e Configurações
- [x] C50 Empacotamento (.msi/.exe, .deb, .rpm) com PDFium — removido em C65
- [x] C51 Docker (Dockerfile + docker-compose) — removido em C55
- [x] C52 CI GitHub Actions — removido em C62
- [x] C53 README e roteiro de teste no aparelho
- [x] C54 Robustez: proptest e alvos de cargo-fuzz

## Etapa 7 — Organização e experiência de uso
- [x] C55 Remover Docker e itens sem uso
- [x] C56 Separar `backend`, `frontend` e `assets`; agrupar os módulos do núcleo
- [x] C57 Arquivo irmão de teste para cada arquivo com lógica
- [x] C58 Perguntar onde salvar a cada conversão — substituído por C70
- [x] C59 Abrir o arquivo convertido com um clique
- [x] C60 README por tópicos, com páginas em `docs/`
- [x] C61 Comando único para gerar o setup em `setup/` — removido em C65

## Etapa 8 — Motor de conversão e pré-visualização
- [x] C62 Remover o CI
- [x] C63 Corrigir a pré-visualização piscando e a troca de página
- [x] C64 Otimizar o motor de conversão (issue #5)

## Etapa 9 — Plataforma web em contêineres
- [x] C65 Remover o aplicativo desktop (Tauri), os instaladores e o setup
- [x] C66 API HTTP em Rust (Axum) no lugar dos comandos do Tauri
- [x] C67 Envio em fluxo, com limite, progresso e retomada após falha
- [x] C68 Proteção contra outros sites (Host e Origin)
- [x] C69 Prazo de retenção e limpeza de envios e resultados
- [x] C70 Download direto, em ZIP e pelo Histórico
- [x] C71 Cancelar a conversão ao fechar a página
- [x] C72 Contêineres `web` e `api` isolados, com um único comando
- [x] C73 Desenvolvimento em contêineres com recarga automática
- [x] C74 Testes em contêineres, com Playwright em Chromium e Firefox
- [x] C75 Documentação da versão web

## Etapa 10 — Fidelidade de dados (issue #6)
- [x] C76 Extrair texto, títulos, alinhamento, imagens e código de PDF com texto
- [x] C77 Hierarquia de títulos por tamanho e capítulos no sumário do aparelho
- [x] C78 Fonte, tamanho e alinhamento no menu lateral; refluxo ou página inteira
- [x] C79 Livro digitalizado com OCR: capa, figuras e código recortados da foto
- [x] C80 Ilustrações de página inteira e em mosaico (livros infantis) e capa do PDF
- [x] C81 Capítulos pelo sumário impresso e pelos cabeçalhos corridos
