# Como utilizar

[← Voltar ao README](../README.md)

## Converter um arquivo

Com o aplicativo [em execução](instalacao.md), abra http://localhost:8480.

1. **Adicione os arquivos.** Arraste para a página ou use **Selecionar arquivos** (`Ctrl+O`).
2. **Escolha o aparelho e o formato de saída** no painel à direita. Só aparecem as opções que valem
   para a conversão escolhida.
3. **Confira a pré-visualização**, que mostra a página original ao lado da simulação e-ink.
4. **Clique em Converter tudo** (`Ctrl+Enter`).
5. **Baixe o resultado.** Clique no nome do arquivo convertido ou em **Baixar tudo**. Vários arquivos vêm
   juntos em um ZIP.

O navegador salva na pasta de downloads. Para escolher o local a cada vez, ative "perguntar onde salvar"
nas configurações dele. O arquivo original nunca é alterado.

> Mantenha a página aberta durante a conversão: fechá-la cancela o que estiver em andamento. A fila também se
> perde ao recarregar a página, mas o que já foi convertido continua no **Histórico**.

## Baixar de novo

Os arquivos convertidos ficam guardados por 24 horas e podem ser baixados pela tela **Histórico**. Depois disso,
só o registro permanece. Para mudar o prazo, veja [Ajustar](instalacao.md#ajustar).

XTC e XTCH são formatos do leitor Xteink e normalmente não abrem no computador. Copie-os para o cartão SD do
aparelho.

## Ler um livro em PDF como livro

PDFs com texto são **refluídos** por padrão. O texto é diagramado de novo para a tela do Xteink, com o tamanho
de letra que você escolher, e o número de páginas muda. O livro mantém:

- os títulos, em tamanhos diferentes por nível, e os capítulos no sumário do aparelho;
- as imagens, reduzidas para a tela, e os desenhos;
- o negrito, o itálico e os trechos centralizados ou à direita;
- o código-fonte, com as quebras de linha e o recuo.

A fonte é a que você escolher no painel; a do livro não é usada.

Cabeçalhos, rodapés e números de página são retirados.

As opções ficam em **Página** e **Texto**, no painel à direita:

| Opção | O que faz |
| --- | --- |
| Layout do PDF | **Refluir texto** (padrão) ou **Página inteira**, que mantém cada página como imagem, como no original |
| Fonte | Serifada, sem serifa ou mono, para o livro inteiro |
| Tamanho (pt) | Tamanho do texto; os títulos acompanham, mantendo a hierarquia |
| Alinhamento | **Do livro**, **Justificado** ou **À esquerda**, só para o corpo do texto. Títulos e trechos centralizados continuam centralizados |

### Livros digitalizados

Se o PDF é uma digitalização com OCR (dá para selecionar o texto), ele também é refluído:

- a prosa é redigitada a partir do OCR, que pode ter erros de leitura;
- a capa, as figuras e o **código-fonte** são recortados da foto da página, para saírem como no livro.

Digitalizações sem OCR continuam como página inteira. A primeira pré-visualização de um livro grande
pode levar um ou dois minutos; as seguintes são rápidas.

Tabelas e páginas em colunas podem mudar de
disposição no refluxo. Nesses casos, prefira **Página inteira**.

## Deixar PDFs legíveis na tela pequena

Com **Layout do PDF** em **Página inteira**, estas opções ficam em **Página**, no painel à direita. A
pré-visualização mostra o efeito de cada uma.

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
- **PDF escaneado para TXT ou EPUB:** o texto é reconhecido por OCR, em português e inglês, e pode
  conter erros.
- **Combinações frequentes:** salve as opções atuais como **preset** e aplique-as depois.

## Configurações úteis

| Opção | Efeito |
| --- | --- |
| Tema | Escuro, claro ou o do sistema |
| Limites de segurança | Tamanho, páginas e tempo máximos por arquivo |
| Itens guardados | Tamanho do histórico |
| Limpar histórico (na tela Histórico) | Apaga os registros e também os arquivos convertidos |

## Atalhos

| Atalho | Ação |
| --- | --- |
| `Ctrl+O` | Adicionar arquivos |
| `Ctrl+Enter` | Converter tudo |
| `Ctrl+P` | Paleta de comandos |
| `Alt+1`, `Alt+2`, `Alt+3` | Conversão, Histórico, Configurações |
| `↑` `↓`, `Delete` | Navegar na fila, remover o item |

## Problemas comuns

| Mensagem | O que fazer |
| --- | --- |
| Sem conexão com o servidor | Confira se o Docker está aberto e execute `docker compose up -d` |
| O arquivo não está mais no servidor | O prazo venceu ou o servidor reiniciou; **Tentar de novo** reenvia o arquivo |
| O arquivo convertido já foi apagado | Converta de novo |
| Endereço ou origem não autorizados | Acesse por `localhost` ou inclua o nome em [`ERC_ALLOWED_HOSTS`](instalacao.md#ajustar) |
| A extensão não corresponde ao conteúdo | O arquivo foi renomeado para outro tipo; use o original |
| O arquivo é protegido por DRM | Não é possível convertê-lo |
