# Instalar e atualizar

[← Voltar ao README](../README.md)

## Instalar

O único requisito é o Docker com o Compose 2.24 ou mais recente: [Docker Desktop](https://docs.docker.com/get-started/get-docker/)
no Windows, ou Docker Engine no Linux. PDFium, Tesseract (OCR) e as demais ferramentas já vêm nos contêineres.

Na pasta do projeto:

```bash
docker compose up -d --build
```

Abra **http://localhost:8480**. A primeira montagem baixa as imagens e compila o servidor, o que leva vários minutos.

## Parar e iniciar

| Comando | Efeito |
| --- | --- |
| `docker compose down` | Para o aplicativo; preferências, presets, histórico e resultados são mantidos |
| `docker compose up -d` | Inicia de novo, sem recompilar |
| `docker compose logs -f` | Mostra os registros do servidor |
| `docker compose down -v` | Para e **apaga todos os dados** do aplicativo |

## Atualizar

Baixe a versão nova do código (por exemplo, com `git pull`) e execute `docker compose up -d --build`. Os dados são
mantidos. A versão em uso aparece em **Configurações → Sobre**.

## Ajustar

Copie `.env.example` para `.env`, altere o que precisar e execute `docker compose up -d`.

| Variável | Padrão | Para que serve |
| --- | --- | --- |
| `ERC_PORT` | `8480` | Porta no navegador, se a 8480 já estiver em uso |
| `ERC_RETENTION_HOURS` | `24` | Horas até apagar do servidor os arquivos enviados e convertidos |
| `ERC_CPUS`, `ERC_MEMORY` | `4`, `4g` | Limites do contêiner que converte |
| `ERC_ALLOWED_HOSTS` | `localhost,127.0.0.1,[::1]` | Nomes pelos quais o aplicativo aceita ser acessado |

O aplicativo atende só o próprio computador. Ele não tem login: não o exponha à rede ou à internet.

## Vinha do aplicativo desktop?

A versão instalável para Windows e Linux foi descontinuada. Você pode desinstalá-la normalmente; os arquivos já
convertidos não são afetados. Preferências, presets e histórico antigos não são importados.
