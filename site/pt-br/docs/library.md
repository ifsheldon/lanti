# Organizar a biblioteca

A biblioteca tem três partes: coleções e etiquetas à esquerda, a lista de artigos no meio e os detalhes do artigo selecionado à direita.

## Coleções {#collections}

As coleções são pastas e podem ficar umas dentro das outras.

- **Criar uma:** clique em + ao lado de “Coleções”, à esquerda. Para criar uma dentro de outra, clique com o botão direito na outra e escolha “Nova coleção”.
- **Colocar artigos nela:** arraste-os da lista para a coleção, ou recorte e cole.
- **Tirar artigos:** clique com o botão direito em um artigo e escolha “Remover de ‘…’”. Ele continua na biblioteca, só não nessa coleção.

O nome não pode ter `/ \ : * ? " < > |`, para que a pasta funcione em qualquer sistema.

## Um artigo em várias coleções {#links}

Use um link. Clique com o botão direito no artigo, escolha “Adicionar link a” e depois uma coleção. Ou segure Alt (Option no Mac) ao soltar o artigo em uma coleção.

Um link é o mesmo artigo. Seja qual for a coleção em que você o abra, seus realces e alterações aparecem em todas.

**Uma cópia é diferente.** É outro item, com chave de citação própria, e a partir daí cada um segue seu caminho.

Apertar Delete em um link dentro de uma coleção remove só o link. O artigo fica.

## Etiquetas {#tags}

Adicione e remova etiquetas nos detalhes, à direita. Clique em uma etiqueta à esquerda para ver só os artigos que a têm.

Para etiquetar vários artigos de uma vez, selecione-os e escolha “Etiquetas…”. Clique com o botão direito em uma etiqueta à esquerda para renomeá-la ou excluí-la no projeto inteiro. Dê a ela o nome de outra e as duas viram uma só.

## Busca {#search}

Aperte ⌘F (Ctrl+F no Windows e no Linux) e digite: a lista vai diminuindo enquanto você escreve. A busca olha títulos, autores, organizadores, anos, periódicos e eventos, editoras, etiquetas e chaves de citação. Se você digitar várias palavras, todas precisam aparecer. Maiúsculas e acentos não fazem diferença.

Você pode encontrar artigos em chinês pelo pinyin. Para 《深度学习综述》, todas estas formas funcionam:

- sílabas inteiras: `shendu xuexi`, `shenduxuexi`
- iniciais: `sdxx`

A busca olha os dados dos artigos, não o texto deles. Para procurar no texto de muitos PDFs, use [`lanti grep`](/pt-br/docs/cli/#pdf) na linha de comando.

## Filtros {#filters}

Clique no botão ao lado do campo de busca e escolha por que filtrar: etiquetas, autores, periódico ou evento, tipo de item, status de leitura, se há PDF ou anotações, idioma, editora ou um período. Você também pode clicar com o botão direito no título de uma coluna.

- Marque quantos valores quiser. O número ao lado mostra quantos artigos você veria. Se a lista for longa, digite para encontrar um valor.
- Os artigos em que falta algo ficam em “(vazio)”: assim você encontra os que estão sem autores ou sem periódico.
- Nas etiquetas, escolha se basta uma ou se são necessárias todas.
- Nas datas, digite um ano, um mês ou um dia em cada ponta, como de 2020 a 2023.

Os filtros ficam à vista acima da lista. Clique em um para mudá-lo, ou no × dele para limpá-lo.

## O que há em um artigo {#contents}

O ícone antes do título mostra o que é: um artigo de periódico, um preprint, um livro, uma página da web e assim por diante. Pare o ponteiro sobre ele para ler o tipo. Um clipe no fim da linha significa que há um PDF ou EPUB. Se ele estiver apagado, o arquivo não está neste computador.

Clique na seta antes de um artigo para ver abaixo os PDFs, as notas e os outros arquivos dele, e na seta antes de um PDF para ver as suas anotações. Selecione um deles para ver os detalhes à direita, ou clique duas vezes para abri-lo.

## Colunas {#columns}

Clique com o botão direito no título de uma coluna para:

- escolher quais colunas aparecem; as menos comuns ficam em “Mais colunas”
- ajustar a largura ao conteúdo
- filtrar pelo conteúdo dela

Clique em um título para ordenar e arraste-o para mudar a coluna de lugar.

## Detalhes {#details}

Clique em qualquer campo para alterá-lo, inclusive no resumo. Você digita texto comum, e o Lanti cuida do BibTeX. A alteração é salva assim que você termina. Clique com o botão direito no nome de um campo para escolher quais aparecem. A referência no topo também pode ser ocultada.

Abaixo dos campos ficam os arquivos, as notas e as anotações dele. Clique em uma anotação para ir à página dela.

Com vários artigos selecionados (Shift e clique, ou ⌘/Ctrl e clique), você pode copiar o BibTeX, as chaves de citação ou a bibliografia de todos juntos, exportá-los, etiquetá-los ou marcá-los como lidos.

## Artigos relacionados {#related}

Selecione dois ou mais artigos e escolha “Relacionar itens”, no menu do botão direito ou nos detalhes. Cada um passa a listar os outros em “Relacionados”. Clique em um para ir até ele, ou no × para desfazer a relação.

## O mesmo artigo duas vezes {#merge}

Selecione as cópias, no máximo cinco, clique com o botão direito e escolha “Mesclar 2 itens…”. Elas aparecem lado a lado, com o artigo mesclado à direita. Clique em um valor para usá-lo ou digite o seu.

Todos os PDFs, notas, anotações e etiquetas são mantidos, e os originais vão para o Lixo. Você tem alguns segundos para desfazer. As chaves de citação que você não escolheu ficam no campo `ids`, onde o biblatex continua a encontrá-las.

## Vários projetos {#projects}

Um projeto é uma pasta com seus próprios artigos e coleções. Você pode deixar as leituras gerais em um deles e, na pasta de um artigo que está escrevendo, o que usa nele.

- **Adicionar um:** escolha “Adicionar um projeto…” no menu de projetos, no canto superior esquerdo, e depois qualquer pasta. Se ela já for um projeto, o Lanti a usa. Se não, ele cria nela uma pasta `refs` e um arquivo de projeto, e não mexe nos seus outros arquivos. Os PDFs que já estão na pasta não são adicionados assim: [importe-os](/pt-br/docs/add/#folder).
- **Trocar de projeto:** no mesmo menu.
- **Mover ou copiar artigos:** recorte ou copie, passe para o outro projeto e cole. Os dados, os PDFs e as anotações vão junto. Um artigo que o outro projeto já tem não é adicionado de novo.

Um link também pode levar a um artigo de outro projeto. Se depois você compartilhar só este projeto, aquele artigo não vai junto, e o Lanti avisa.

## Apagar {#delete}

Aperte Delete e o artigo sai da lista. Você tem 6 segundos para desfazer. Depois disso, a pasta inteira dele vai para o Lixo (a Lixeira, no Windows), de onde ainda dá para recuperá-la. Se você sair do app ou trocar de projeto, ela vai para lá na hora.

Apagar uma coleção apaga também os artigos dela, menos os que têm link em outra coleção.
