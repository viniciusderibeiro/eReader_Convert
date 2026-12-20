# eReader Convert

Aplicativo desktop de código aberto para **Windows e Linux** que converte documentos entre PDF, XTC,
XTCH, EPUB, TXT e BMP, em qualquer direção, com saída otimizada para os leitores e-ink **Xteink**
(X4 Classic e X4 Pro, 480 × 800). Tudo acontece no seu computador: sem internet, conta, servidor ou telemetria.

## Documentação

| Tópico | O que você encontra |
| --- | --- |
| [Instalar e atualizar](docs/instalacao.md) | Instalar no Windows ou Linux e passar para uma versão nova |
| [Como utilizar](docs/como-utilizar.md) | Converter, salvar, abrir arquivos, atalhos e problemas comuns |
| [Formatos](docs/formatos.md) | O que cada formato gera e o que se perde em cada conversão |
| [Tecnologias](docs/tecnologias.md) | Linguagens, bibliotecas e o papel de cada uma |
| [Desenvolvimento](docs/desenvolvimento.md) | Preparar o ambiente, executar, testar e gerar o setup |
| [Estrutura do projeto](docs/estrutura.md) | Onde fica cada parte do código e as convenções de teste |
| [Segurança e dados](docs/seguranca.md) | Validações, limites e o que o aplicativo guarda |
| [Licenças de terceiros](docs/LICENCAS.md) | Componentes usados e suas licenças |

Para quem acompanha o projeto: [requisitos](docs/projeto/REQUISITOS.md),
[decisões](docs/projeto/DECISOES.md), [quadro de tarefas](docs/projeto/KANBAN.md) e
[roteiro de teste no aparelho](docs/ROTEIRO-APARELHO.md).

## Início rápido para desenvolvedores

Com Rust, Node.js e os [pré-requisitos do sistema](docs/desenvolvimento.md#pré-requisitos) instalados:

```bash
npm ci
scripts/fetch-pdfium.sh linux-x64   # Windows: powershell -ExecutionPolicy Bypass -File scripts/fetch-pdfium.ps1
npm run tauri dev
```

## Licença

[MIT](LICENSE). Os formatos Xteink foram implementados a partir da especificação pública.
