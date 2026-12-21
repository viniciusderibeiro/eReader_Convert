# Segurança e dados

[← Voltar ao README](../README.md)

## Validação dos arquivos

- O formato é identificado pela assinatura e pela estrutura, não pela extensão.
- Limites configuráveis: 500 MB, 5.000 páginas e tempo por arquivo, além de dimensões de renderização.
- **EPUB:** proteção contra zip bomb e caminhos maliciosos; scripts e recursos externos são ignorados;
  arquivos com DRM são recusados.
- **PDF:** JavaScript nunca é executado (PDFium sem V8); a senha fica só em memória.

## Acesso

O aplicativo não tem login, porque atende só o computador em que roda. Para isso valer mesmo com outros sites
abertos no navegador:

- a porta é publicada apenas em `127.0.0.1`; outros aparelhos da rede não a alcançam;
- o servidor só responde a nomes conhecidos (`ERC_ALLOWED_HOSTS`), o que evita *DNS rebinding*;
- pedidos que alteram algo são recusados se vierem de outra origem, o que evita CSRF;
- o contêiner que converte não tem acesso à internet.

Não exponha o aplicativo à rede ou à internet: quem o alcançar poderá usá-lo e ver o histórico.

## Arquivos

- Cada envio e cada resultado tem uma pasta com nome aleatório. O navegador informa o identificador, nunca um
  caminho.
- A saída é gravada em arquivo temporário e renomeada após o sucesso. Falhas e cancelamentos não deixam sobras.
- Downloads são sempre entregues como anexo, para nenhum documento ser aberto na origem do aplicativo.

## Interface

Sem recursos remotos nem scripts embutidos (Content Security Policy), e sem poder ser carregada dentro de outra página.

## O que o aplicativo guarda

Tudo fica no volume `data` do Docker:

| Item | Conteúdo | Até quando |
| --- | --- | --- |
| `settings.json` | Preferências | Até você apagar |
| `presets.json` | Opções de conversão salvas | Até você apagar |
| `profiles.json` | Aparelhos; edite para incluir outros | Até você apagar |
| `history.json` | Nomes, data, resultado e SHA-256 | Até **Limpar histórico** ou o limite de itens |
| `files/uploads` | **Cópia dos arquivos enviados** | Ao sair da fila, ao reiniciar ou em 24 horas |
| `files/outputs` | **Arquivos convertidos** | **Limpar histórico** ou 24 horas |
| `files/archives` | Pacotes ZIP de download | 1 hora |
| `tmp` | Temporários do OCR | Ao fim de cada tarefa |

O prazo de 24 horas pode ser alterado em [`ERC_RETENTION_HOURS`](instalacao.md#ajustar). Senhas nunca são gravadas.
Arquivos JSON corrompidos são copiados para `.broken` e substituídos pelos padrões. `docker compose down -v` apaga tudo.
