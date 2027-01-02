# Adicionar artigos

Arraste, cole ou dê um clique no navegador. O Lanti busca os dados para você.

## Arraste PDFs {#pdf}

Arraste um ou mais PDFs sobre a janela. Antes de você soltar, ela mostra onde eles vão parar:

- Sobre a lista de artigos: na coleção atual.
- Sobre uma coleção à esquerda: nessa coleção.
- Sobre outro projeto à esquerda: nesse projeto.
- Sobre um item sem PDF: como anexo dele.
- Sobre “Apenas abrir”, à direita: o PDF só é aberto, sem entrar na biblioteca.

![Arrastando um PDF: a janela mostra onde ele será adicionado](/pics/en-drag-light.webp)

O Lanti copia o PDF e deixa o original onde está.

Depois ele descobre que artigo é esse e busca os dados. Os PDFs do arXiv trazem o número impresso na primeira página, e isso basta. Os outros vão para o serviço de reconhecimento do Zotero, que recebe o conteúdo das 5 primeiras páginas. Você pode [desativar isso](/pt-br/docs/privacy/). Se você soltar muitos PDFs de uma vez, eles são processados um após o outro. Se você sair antes do fim, o Lanti pergunta primeiro e pode encerrar sozinho quando terminar.

## Adicione um livro {#books}

Arraste um EPUB do mesmo jeito. O Lanti lê o que o livro diz sobre si mesmo e, se houver um ISBN ou DOI, busca o resto. Nada do texto do livro é enviado.

Um item pode ter um PDF e um EPUB. Um clique duplo abre o PDF.

Livros com proteção contra cópia (DRM) podem ser adicionados, mas o Lanti não consegue abri-los.

## Adicione uma pasta inteira {#folder}

Escolha “Arquivo › Importar uma pasta de PDFs ou EPUBs…” ou arraste a pasta sobre a janela. O Lanti primeiro diz quantos arquivos encontrou. Quando você confirma, ele os copia para o projeto atual, e as pastas internas viram coleções.

A pasta em si fica como está e não vira um projeto. Para usar uma pasta no lugar onde ela está, [adicione-a como projeto](/pt-br/docs/library/#projects). Se você importar a mesma pasta de novo mais tarde, só o que for novo é adicionado.

## Cole um identificador ou endereço {#identifiers}

Cole na biblioteca, ou clique em “Adicionar…” e digite. O Lanti entende:

- DOIs, como `10.1109/CVPR.2016.90`
- IDs do arXiv, como `1706.03762`, ou uma versão específica: `1706.03762v7`
- ISBNs
- Endereços de DOIs e de artigos do arXiv
- O endereço de um PDF ou EPUB

Um ID do arXiv traz também o PDF. Um DOI traz só os dados: arraste você mesmo o PDF para o item.

## Importe arquivos de referências {#files}

Arraste um arquivo exportado de outro programa ou de uma base de dados, ou cole o conteúdo dele. O Lanti examina o que há dentro, então uma extensão errada não atrapalha.

- **Formatos comuns:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Catálogos de bibliotecas:** MARC, MARCXML, MAB2, MODS, METS
- **Outros:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON do DataCite e do OpenAlex, favoritos exportados de um navegador

As chaves de citação do BibTeX são mantidas sempre que possível. Os arquivos precisam estar em UTF-8 ou UTF-16. Adicionar a partir de um arquivo de referências não acessa a internet nem baixa PDFs. Se o arquivo tiver campos que não cabem na biblioteca, o Lanti diz quais ficaram de fora.

## Abra sem adicionar {#open-file}

Um arquivo `.bib`, RIS ou semelhante também pode ser aberto sozinho, sem entrar na biblioteca: solte-o em “Apenas abrir”, à direita, ou use “Arquivo › Abrir…”. Com ele aberto, você pode:

- Alterar campos e chaves de citação e salvar com ⌘S (Ctrl+S). Em um `.bib`, só o que você alterou é reescrito, então os comentários e a formatação ficam. Os outros formatos são salvos em um novo `.bib`.
- Converter para BibTeX, RIS, CSL JSON ou EndNote XML. Se algo não couber no novo formato, você vê uma lista antes de salvar.
- Buscar duplicatas e dar às entradas chaves de citação que seguem uma mesma regra.
- Adicionar algumas das entradas, ou todas, à sua biblioteca.

Para abrir esses arquivos com um clique duplo, marque os tipos que quiser em “Ajustes › Geral”. Um app que você mesmo compilou não tem essa opção.

## Comece por um item vazio {#blank}

Escolha um tipo em “Arquivo › Novo item”, como artigo de periódico, livro ou tese de doutorado, e preencha os detalhes à direita. Tab leva ao próximo campo. Assim que houver um título ou um autor, o Lanti sugere uma chave de citação adequada.

## Itens a completar {#incomplete}

Se um PDF não for reconhecido, ou se você estiver sem internet ao adicioná-lo, ele é adicionado mesmo assim, com a marca “A completar”. Selecione-o e:

- clique em “Tentar de novo” para buscar mais uma vez,
- encontre o DOI dele, digite-o no campo DOI e clique em “Tentar de novo”, ou
- preencha os dados você mesmo.

Um DOI, um ID do arXiv ou um ISBN precisa da internet. Sem conexão, nada é adicionado, e você pode clicar em “Tentar de novo” mais tarde.

Você também pode soltar ou colar algo que não seja uma referência, como uma imagem ou um documento do Word. O Lanti pergunta antes e depois cria com isso um item a completar.

Depois disso, a chave de citação não muda sozinha. O Lanti pergunta se você quer a nova.

## Artigos que você já tem {#duplicates}

- **O mesmo artigo.** Se o arquivo, o DOI ou o ID do arXiv for o mesmo, ou o ISBN, no caso de um livro, ele não é adicionado de novo e o Lanti mostra o que você já tem. Se quiser mesmo ter dois, clique em “Adicionar mesmo assim”.
- **Talvez o mesmo artigo.** Se o título, o primeiro autor e o ano forem iguais, ele é adicionado, e o Lanti diz com qual se parece.
- **Outra versão de um artigo do arXiv.** O Lanti pergunta se você quer substituir o PDF ou manter os dois. Ao substituir, suas anotações vão para onde o texto delas está agora. Aquelas cujo texto não for encontrado são marcadas como “Não localizada”.
