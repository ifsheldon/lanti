# Migrar do Zotero

O Lanti pode copiar toda a sua biblioteca do Zotero: itens, coleções, etiquetas, notas, arquivos e as anotações dos PDFs. Nada muda no Zotero, e você pode continuar usando os dois.

## Importar {#import}

1. Na primeira vez que você abre o Lanti, ele oferece a importação se você tiver o Zotero. Depois, escolha “Importar do Zotero…” no menu Arquivo ou clique nessa opção em uma biblioteca vazia.
2. O Lanti encontra sua biblioteca do Zotero sozinho. Se não encontrar, escolha a pasta que contém `zotero.sqlite`.
3. Escolha o que importar. Além de “Minha biblioteca”, você pode selecionar bibliotecas de grupos, e cada uma vai para uma coleção com o nome dela.
4. Clique em “Importar”.

O Zotero pode ficar aberto. Funcionam as bibliotecas do Zotero 5 e posteriores. Se você parar no meio, importe de novo e o Lanti traz o restante.

Também dá para fazer isso pela linha de comando. Faça antes uma simulação para ver o que viria:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## O que vira o quê {#mapping}

| No Zotero | No Lanti |
|---|---|
| Coleções | Coleções, que são pastas. As vazias também vêm |
| Um item em várias coleções | Fica em uma delas, com um [link](/pt-br/docs/library/#links) em cada uma das outras |
| Itens | BibTeX em `ref.bib` |
| Chaves de citação | As do Zotero ou do Better BibTeX são mantidas sempre que possível. As outras são criadas de novo, e o resultado mostra quais |
| Etiquetas que você adicionou | Etiquetas |
| Etiquetas automáticas | O campo `keywords` do BibTeX |
| Itens relacionados | [Artigos relacionados](/pt-br/docs/library/#related) |
| O PDF ou EPUB do artigo | `KEY.pdf`, `KEY.epub` |
| Outros PDFs, EPUBs, documentos | Os anexos do item |
| Vídeos, gravações, imagens, capturas de páginas da web | A pasta `assets/` do item |
| Arquivos vinculados | São copiados para a biblioteca |
| Notas | Arquivos Markdown em `assets/` |
| Realces, sublinhados, notas, desenhos e áreas nos PDFs e EPUBs | Anotações do Lanti, no mesmo lugar e com a mesma cor |
| A página em que você estava | Você continua dali |

## O que fica para trás {#left-out}

- Os itens da lixeira do Zotero e os feeds.
- Os estilos de citação que você mesmo adicionou ao Zotero. O Lanti já vem com [mais de 11.000](/pt-br/docs/styles/). Para adicionar outro, arraste o arquivo `.csl` dele para a janela em que você escolhe o estilo.
- Os arquivos que não são encontrados. O item vem mesmo assim, e o resultado diz o que falta. Você pode [adicioná-los depois](#again).
- Os artigos que a sua biblioteca já tem, pelo DOI ou ID do arXiv e, no caso de livros, pelo ISBN. Na linha de comando, `--force` traz esses artigos mesmo assim.

## Quando você adicionar mais artigos no Zotero {#again}

Importe de novo. O que já veio antes fica como está no Lanti. As alterações que você faz no Zotero em itens já importados não vêm. Já um item que você apagou no Lanti volta se ainda estiver no Zotero, então apague-o lá também.

Os arquivos que não foram encontrados da última vez são adicionados se agora estiverem lá. As anotações e notas deles já estão no Lanti. Se o resultado mostrar um arquivo que falta, coloque-o de volta no Zotero e importe de novo.
