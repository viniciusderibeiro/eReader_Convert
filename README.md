# eReader Convert

Aplicativo **web** de código aberto que converte documentos entre PDF, XTC, XTCH, EPUB, TXT e BMP, em
qualquer direção, com saída otimizada para os leitores e-ink **Xteink** (X4 Classic e X4 Pro, 480 × 800).

Você o executa no seu computador, em contêineres do Docker, e usa pelo navegador. Os documentos não saem da
sua máquina: não há conta nem telemetria, e o contêiner que converte não tem acesso à internet.

## Início rápido

Com o [Docker](https://docs.docker.com/get-started/get-docker/) instalado e em execução, na pasta do projeto:

```bash
docker compose up -d --build
```

Abra **http://localhost:8480**. A primeira montagem compila tudo e demora vários minutos; as seguintes usam
o que já está pronto. Para parar: `docker compose down`.

## Documentação

| Tópico | O que você encontra |
| --- | --- |
| [Instalar e atualizar](docs/instalacao.md) | Iniciar, parar, configurar e passar para uma versão nova |
| [Como utilizar](docs/como-utilizar.md) | Converter, baixar arquivos, atalhos e problemas comuns |
| [Formatos](docs/formatos.md) | O que cada formato gera e o que se perde em cada conversão |
| [Tecnologias](docs/tecnologias.md) | Linguagens, bibliotecas, contêineres e o papel de cada um |
| [Desenvolvimento](docs/desenvolvimento.md) | Executar com recarga automática e testar, só com o Docker |
| [Estrutura do projeto](docs/estrutura.md) | Onde fica cada parte do código e as convenções de teste |
| [Segurança e dados](docs/seguranca.md) | Validações, limites e o que o aplicativo guarda |
| [Licenças de terceiros](docs/LICENCAS.md) | Componentes usados e suas licenças |

Para quem acompanha o projeto: [requisitos](docs/projeto/REQUISITOS.md),
[decisões](docs/projeto/DECISOES.md), [quadro de tarefas](docs/projeto/KANBAN.md) e
[roteiro de teste no aparelho](docs/ROTEIRO-APARELHO.md).

## Licença

[MIT](LICENSE). Os formatos Xteink foram implementados a partir da especificação pública.
