# Como utilizar

[← Voltar ao README](../README.md)

## Converter um arquivo

1. **Adicione os arquivos.** Arraste para a janela ou use **Selecionar arquivos** (`Ctrl+O`).
2. **Escolha o aparelho e o formato de saída** no painel à direita. Só aparecem as opções que valem
   para a conversão escolhida.
3. **Confira a pré-visualização**, que mostra a página original ao lado da simulação e-ink.
4. **Clique em Converter tudo** (`Ctrl+Enter`).
5. **Diga onde salvar:**
   - com **um** arquivo, escolha a pasta e o nome;
   - com **vários**, escolha uma pasta para todos; cada um mantém o nome do original.

Fechar a janela de salvar cancela o pedido: nada é convertido e os arquivos continuam na fila.
O arquivo original nunca é alterado.

## Abrir o arquivo convertido

Ao terminar, o nome do arquivo convertido vira um link, na fila e nos detalhes do item.

- **Clique no nome** para abrir no programa padrão do computador.
- **Clique na pasta** ao lado, nos detalhes do item, para ver onde ele está.

As conversões antigas também podem ser abertas pela tela **Histórico**.

> XTC e XTCH são formatos do leitor Xteink e normalmente não têm programa no computador. Nesse caso,
> o Windows pode perguntar qual programa usar, ou o aplicativo mostra o arquivo na pasta. Copie-o
> para o cartão SD do aparelho.

## Deixar PDFs legíveis na tela pequena

Estas opções ficam em **Página**, no painel à direita. A pré-visualização mostra o efeito de cada uma.

| Opção | O que faz | Quando mudar |
| --- | --- | --- |
| Recortar margens | Remove as bordas brancas para o conteúdo ocupar a tela (ligado) | Desligue para ver a página inteira |
| Dividir página | Transforma cada página vertical em 2 ou 3 faixas, para ler com o aparelho deitado | Use em PDFs A4 com letra pequena |
| Realçar texto | Cinza-escuro vira preto e papel amarelado vira branco (ligado) | Desligue em álbuns de fotos |
| Nitidez | Recupera a definição das letras depois da redução | Diminua se aparecerem contornos |
| Tipo de pontilhamento | **Atkinson** para texto, ilustrações e mangás; **Floyd-Steinberg** para fotografias | Conforme o conteúdo |

Ao dividir, um trecho se repete entre uma faixa e outra para nenhuma linha ficar cortada, e o número de
páginas aumenta. Páginas já largas não são divididas. Arquivos XTC e XTCH não são recortados nem
realçados de novo, porque já estão prontos para a tela.

## Casos especiais

- **Vários BMPs** adicionados juntos formam um documento. Reordene as páginas nos detalhes do item ou
  use **Separar BMPs** para convertê-los um a um.
- **PDF com senha:** digite a senha nos detalhes do item. Ela não é armazenada.
- **PDF escaneado para TXT ou EPUB:** o texto é reconhecido por OCR e pode conter erros. É preciso ter
  o [Tesseract](desenvolvimento.md#tesseract-ocr) instalado.
- **Combinações frequentes:** salve as opções atuais como **preset** e aplique-as depois.

## Configurações úteis

| Opção | Efeito |
| --- | --- |
| Pasta sugerida ao salvar | Pasta em que a janela de salvar abre; o padrão é a do original |
| Se o arquivo já existir | Renomear com "(2)", substituir ou pular |
| Limites de segurança | Tamanho, páginas e tempo máximos por arquivo |

Se você confirmar a substituição na própria janela de salvar, ela vale para aquele arquivo, seja qual
for a regra acima.

## Atalhos

| Atalho | Ação |
| --- | --- |
| `Ctrl+O` | Adicionar arquivos |
| `Ctrl+Enter` | Converter tudo |
| `Ctrl+P` | Paleta de comandos |
| `Ctrl+1`, `Ctrl+2`, `Ctrl+,` | Conversão, Histórico, Configurações |
| `↑` `↓`, `Delete` | Navegar na fila, remover o item |

## Problemas comuns

| Mensagem | O que fazer |
| --- | --- |
| Biblioteca PDFium não encontrada | Reinstale o aplicativo ou, em desenvolvimento, baixe o [PDFium](desenvolvimento.md#pdfium) |
| OCR indisponível | Instale o [Tesseract](desenvolvimento.md#tesseract-ocr) |
| Arquivo ou pasta não encontrado | O arquivo foi movido ou apagado depois da conversão |
| A extensão não corresponde ao conteúdo | O arquivo foi renomeado para outro tipo; use o original |
| O arquivo é protegido por DRM | Não é possível convertê-lo |
