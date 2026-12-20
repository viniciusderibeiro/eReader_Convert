# Segurança e dados

[← Voltar ao README](../README.md)

## Validação dos arquivos

- O formato é identificado pela assinatura e pela estrutura, não pela extensão.
- Limites configuráveis: 500 MB, 5.000 páginas e tempo por arquivo, além de dimensões de renderização.
- **EPUB:** proteção contra zip bomb e caminhos maliciosos; scripts e recursos externos são ignorados;
  arquivos com DRM são recusados.
- **PDF:** JavaScript nunca é executado (PDFium sem V8); a senha fica só em memória.

## Gravação

- A saída é gravada em arquivo temporário e renomeada após o sucesso.
- O original nunca é alterado, nem quando escolhido como destino: a saída recebe outro nome.

## Interface

- Sem recursos remotos (Content Security Policy) e com permissões mínimas.
- O comando que abre arquivos convertidos aceita apenas arquivos existentes dos formatos suportados;
  não inicia programas nem scripts.

## O que o aplicativo guarda

Arquivos JSON locais em `%APPDATA%\dev.ereaderconvert.app` (Windows) ou
`~/.local/share/dev.ereaderconvert.app` (Linux):

| Arquivo | Conteúdo |
| --- | --- |
| `settings.json` | Preferências |
| `presets.json` | Opções de conversão salvas |
| `profiles.json` | Aparelhos; edite para incluir outros |
| `history.json` | Origem, saídas, data, resultado e SHA-256 |

Senhas e conteúdo de documentos nunca são gravados. Arquivos corrompidos são copiados para `.broken` e
substituídos pelos padrões.

Temporários ficam em `%TEMP%\ereader-convert` (Windows) ou `~/.cache/dev.ereaderconvert.app/tmp`
(Linux, permissão 700) e são apagados ao fim de cada tarefa e na inicialização.
