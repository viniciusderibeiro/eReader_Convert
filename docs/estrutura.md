# Estrutura do projeto

[← Voltar ao README](../README.md)

```
assets/             ícones, fontes embutidas e perfis de aparelho
backend/
  core/             núcleo de conversão, sem dependência do Tauri
    src/
      formats/      leitores e escritores: pdf/, epub/, xtc/, bmp, txt e detecção de formato
      conversion/   modelo intermediário, pipeline, opções, perfis e progresso
      processing/   imagem, paginação de texto e OCR
      support/      erros, limites, hash, gravação segura e temporários
      bin/xconv/    CLI de desenvolvimento
    tests/          testes de integração entre formatos
  app/              aplicativo Tauri: comandos, armazenamento e permissões
  fuzz/             alvos de cargo-fuzz
frontend/
  src/
    views/          telas: Conversão, Histórico e Configurações
    components/     componentes da interface
    composables/    comportamento compartilhado entre componentes
    stores/         estado (Pinia)
    lib/            chamadas ao backend, janelas do sistema e utilidades
    i18n/           textos
  e2e/              testes de ponta a ponta
docs/               documentação
scripts/            geração do setup, downloads verificados e arquivos de teste
setup/              arquivos de setup gerados (fora do git)
```

O `package.json` fica na raiz porque seus comandos abrangem as duas partes.

## Como uma conversão acontece

1. O frontend pergunta onde salvar e envia ao backend **caminhos e opções**, nunca o conteúdo.
2. Um leitor de `formats/` valida o arquivo e o transforma no modelo intermediário.
3. `processing/` aplica imagem, paginação ou OCR, conforme o caso.
4. Um escritor de `formats/` grava em arquivo temporário, renomeado só após o sucesso.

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

Não têm irmão os arquivos sem lógica própria (`mod.rs`, `lib.rs`, `main.rs` e `main.ts`) nem
`platform.rs`, que só configura o WebView2 e depende de uma janela real. O `main.rs` da CLI tem lógica
e, por isso, tem teste.
