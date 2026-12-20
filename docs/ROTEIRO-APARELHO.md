# Roteiro de teste no aparelho (Xteink X4)

Execute antes de cada versão. Anote o modelo (Classic/Pro), a versão do firmware e o resultado.

## Preparação
1. Gere os arquivos de teste com o app (padrões: X4 Classic, Atkinson, intensidade 1,0):
   - `texto.txt` → XTC e XTCH (fonte 9 pt, margens 3 mm).
   - um EPUB com capa, sumário e imagens → XTC, XTCH, PDF e BMP.
   - um PDF com texto e um PDF escaneado → XTC e XTCH.
   - três BMPs combinados → XTC.
2. Copie para o cartão SD do aparelho.

## Verificações
| # | Verificação | Esperado |
| --- | --- | --- |
| 1 | Abrir cada `.xtc` e `.xtch` | Abre sem erro; título e autor aparecem na biblioteca |
| 2 | **Polaridade do XTC (decisão D-F1)** | Texto preto sobre fundo branco. Se invertido, registre: a especificação pública diverge do xtctool |
| 3 | Tons do XTCH | Quatro tons distintos: branco, cinza claro, cinza escuro, preto (nesta ordem de claridade) |
| 4 | Orientação | Página em retrato ocupando a tela inteira (480 × 800) |
| 5 | Ordem e contagem de páginas | Igual à origem; nenhuma página perdida, duplicada ou fora de ordem |
| 6 | Sumário/capítulos (XTC/XTCH de EPUB) | Se o firmware suportar capítulos, eles levam à página certa; se não, o arquivo abre normalmente |
| 7 | Capa | A primeira página do XTC de EPUB é a capa |
| 8 | PDF | Abre e pagina; texto legível |
| 9 | BMP | Cada página abre como imagem |
| 10 | Legibilidade | Texto nítido sem serrilhado excessivo; teste com e sem dithering |
| 11 | X4 Pro | Confirmar a resolução real; se diferente de 480 × 800, atualizar `profiles.json` |

## Registro
| Data | Modelo | Firmware | Itens com falha | Observações |
| --- | --- | --- | --- | --- |
| | | | | |
