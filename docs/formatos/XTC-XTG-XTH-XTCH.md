# Formatos XTG, XTH, XTC e XTCH — resumo usado pela implementação

Fonte: especificação pública "XTC/XTG/XTH/XTCH Format Technical Specification (for Xteink X4)"
(https://gist.github.com/CrazyCoder/b125f26d6987c0620058249f59f1327d), referenciada pelo README do
xtctool. O próprio documento avisa que pode conter imprecisões. **Nenhum código do xtctool foi lido.**

Este arquivo é um resumo escrito para este projeto. Escolhas feitas onde a fonte é ambígua estão em
`docs/DECISOES.md` (seção "Formatos Xteink").

## Convenções gerais
- Inteiros em little-endian. Offsets absolutos a partir do início do arquivo.
- Campos reservados preenchidos com zero. Compressão não implementada (`0`).
- Strings UTF-8, terminadas em NUL, restante preenchido com zero.

## XTG — página 1 bit
Cabeçalho de 22 bytes:

| Offset | Tam. | Tipo | Campo | Valor |
|---|---|---|---|---|
| 0x00 | 4 | u32 | mark | `XTG\0` (0x00475458) |
| 0x04 | 2 | u16 | width | |
| 0x06 | 2 | u16 | height | |
| 0x08 | 1 | u8 | colorMode | 0 |
| 0x09 | 1 | u8 | compression | 0 |
| 0x0A | 4 | u32 | dataSize | `ceil(w/8) * h` |
| 0x0E | 8 | u64 | md5 | opcional; gravamos 0 |

Dados: linhas de cima para baixo, 8 pixels por byte, MSB = pixel mais à esquerda, linha completada
até o byte. **Bit 1 = branco, bit 0 = preto** (ver decisão D-F1).

## XTH — página 4 tons
Mesmo cabeçalho, mark `XTH\0` (0x00485458). Dois planos de bits gravados em sequência
(plano 1 = bit alto, plano 2 = bit baixo). Ordem vertical: colunas da direita para a esquerda
(x = w-1 … 0); em cada coluna, grupos de 8 pixels de cima para baixo, MSB = pixel de cima.
Tamanho de cada plano: `w * ceil(h/8)`; `dataSize = 2 * w * ceil(h/8)`.

| Valor (b1 b2) | Tom |
|---|---|
| 0 (00) | Branco |
| 1 (01) | Cinza escuro |
| 2 (10) | Cinza claro |
| 3 (11) | Preto |

## XTC / XTCH — contêiner
Mark `XTC\0` (0x00435458) para páginas XTG, `XTCH` (0x48435458) para páginas XTH.

Cabeçalho de 56 bytes:

| Offset | Tam. | Tipo | Campo |
|---|---|---|---|
| 0x00 | 4 | u32 | mark |
| 0x04 | 2 | u16 | version (0x0100) |
| 0x06 | 2 | u16 | pageCount |
| 0x08 | 1 | u8 | readDirection (0 = esq→dir, 1 = dir→esq, 2 = cima→baixo) |
| 0x09 | 1 | u8 | hasMetadata |
| 0x0A | 1 | u8 | hasThumbnails |
| 0x0B | 1 | u8 | hasChapters |
| 0x0C | 4 | u32 | currentPage |
| 0x10 | 8 | u64 | metadataOffset |
| 0x18 | 8 | u64 | indexOffset |
| 0x20 | 8 | u64 | dataOffset |
| 0x28 | 8 | u64 | thumbOffset |
| 0x30 | 8 | u64 | chapterOffset |

Metadados (256 bytes): title[128], author[64], publisher[32], language[16], createTime u32,
coverPage u16 (0xFFFF = nenhuma), chapterCount u16, reserved u64.

Capítulo (96 bytes): name[80], startPage u16, endPage u16 (inclusivo, base 0), 3 × u32 reservados.

Índice de páginas (16 bytes por página): offset u64, size u32 (inclui o cabeçalho de 22 bytes),
width u16, height u16.

Ordem típica: cabeçalho → metadados → capítulos → índice → páginas.
