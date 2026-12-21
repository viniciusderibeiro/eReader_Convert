# Estrutura do projeto

[← Voltar ao README](../README.md)

```
assets/             fontes embutidas e perfis de aparelho
backend/
  core/             núcleo de conversão, sem dependência do servidor
    src/
      formats/      leitores e escritores: pdf/, epub/, xtc/, bmp, txt e detecção de formato
      conversion/   modelo intermediário, pipeline, opções, perfis e progresso
      processing/   imagem, paginação de texto e OCR
      support/      erros, limites, hash, gravação segura e temporários
      bin/xconv/    CLI de desenvolvimento
    tests/          testes de integração entre formatos
  server/           API HTTP: rotas, envios, conversões, armazenamento e proteção de origem
  fuzz/             alvos de cargo-fuzz
  Dockerfile        imagem da API e dos testes em Rust
frontend/
  src/
    views/          telas: Conversão, Histórico e Configurações
    components/     componentes da interface
    composables/    comportamento compartilhado entre componentes
    stores/         estado (Pinia)
    lib/            chamadas à API e utilidades
    i18n/           textos
  e2e/              testes de ponta a ponta (Playwright)
  nginx.conf        entrega da interface e repasse de /api
  Dockerfile        imagem da interface e dos testes do frontend
docs/               documentação
scripts/            downloads verificados e arquivos de teste
compose.yaml        aplicativo
compose.dev.yaml    desenvolvimento
compose.test.yaml   verificações
```

## Como uma conversão acontece

1. O navegador envia o arquivo à API uma vez e passa a se referir a ele por um identificador.
2. Um leitor de `formats/` valida o arquivo e o transforma no modelo intermediário.
3. `processing/` aplica imagem, paginação ou OCR, conforme o caso.
4. Um escritor de `formats/` grava em arquivo temporário, renomeado só após o sucesso.
5. O progresso chega ao navegador linha a linha (NDJSON); ao fim, o resultado pode ser baixado.

Não há um conversor para cada par de formatos: um formato novo precisa de um leitor e um escritor.

## Testes

Cada arquivo com lógica tem um **arquivo irmão de teste** na mesma pasta:

| Código | Teste |
| --- | --- |
| `writer.rs` | `writer_test.rs` |
| `queue.ts` | `queue.test.ts` |
| `QueueRow.vue` | `QueueRow.test.ts` |

Em Rust, o arquivo de código aponta para o irmão:

```rust
#[cfg(test)]
#[path = "writer_test.rs"]
mod tests;
```

Não têm irmão os arquivos sem lógica própria (`mod.rs`, `lib.rs`, `main.ts`) nem o `main.rs` do servidor, que só lê
a configuração e inicia; os testes de ponta a ponta passam por ele. O `main.rs` da CLI tem lógica
e, por isso, tem teste.
