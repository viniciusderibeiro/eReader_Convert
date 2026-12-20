# Formatos

[← Voltar ao README](../README.md)

Qualquer formato da tabela pode ser convertido em qualquer outro.

| Formato | Saída gerada |
| --- | --- |
| PDF | Paginado; texto pesquisável quando a origem tem texto |
| XTC | Várias páginas em preto e branco (1 bit, páginas XTG) |
| XTCH | Várias páginas em 4 tons de cinza (páginas XTH) |
| EPUB | EPUB 3 refluível, com capa, metadados, sumário e imagens |
| TXT | UTF-8, na ordem de leitura |
| BMP | Uma imagem por página (`nome_001.bmp`…), 8 bits em tons de cinza |

## O que esperar de cada conversão

- **Páginas para texto** (PDF, XTC, XTCH ou BMP para TXT ou EPUB): usa o texto do PDF; páginas sem
  texto passam por OCR.
- **Texto para páginas** (EPUB ou TXT para os demais): o texto é paginado para a tela do aparelho. O
  layout do EPUB pode ser simplificado.
- **XTC para XTCH:** os tons de cinza já perdidos não são recuperados.
- **Formatos Xteink e BMP:** não guardam cores.

O aplicativo avisa sobre essas perdas antes de converter.

A especificação usada para os formatos Xteink está em
[XTC, XTG, XTH e XTCH](formatos/XTC-XTG-XTH-XTCH.md).
