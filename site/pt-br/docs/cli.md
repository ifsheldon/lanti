# Linha de comando

Quase tudo o que o app faz com a sua biblioteca, o comando `lanti` também faz, sem abrir uma janela. Para instalá-lo, veja [Trabalhar com agentes de IA](/pt-br/docs/agents/#setup) ou, para ter o comando sem o app, [Primeiros passos](/pt-br/docs/#cli-only).

Cada comando tem sua própria explicação, como em `lanti lib add --help`. `lanti --help` lista todos.

## Crie um projeto {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Os comandos que você executar nessa pasta, ou em qualquer pasta dentro dela, passam a usar esse projeto, mais ou menos como no Git. De outro lugar, indique-o com `--project PASTA`. `--global` se refere à sua biblioteca principal.

## Sua biblioteca {#library}

| Comando | O que faz |
|---|---|
| `lanti lib add ITEM…` | Adiciona artigos: PDFs, EPUBs, DOIs, IDs do arXiv, ISBNs, endereços, arquivos de referências |
| `lanti lib list` | Lista os artigos; se quiser, por coleção, etiqueta, autor, periódico ou evento, data, status de leitura e mais |
| `lanti lib search PALAVRAS…` | Busca em títulos, autores, organizadores, anos, periódicos e eventos, editoras, etiquetas e chaves de citação |
| `lanti lib show KEY` | Tudo sobre um artigo |
| `lanti lib shelf` | A estante de leitura: o que você está lendo e o que há de novo |
| `lanti lib bib` | O BibTeX do projeto inteiro, ou só dos artigos indicados; para outro formato, `--to ris`, `csl-json` ou `endnote-xml`; `--without abstract` omite um campo |
| `lanti lib fetch` | Baixa os PDFs que não estão neste computador e os confere |
| `lanti lib complete KEY` | Busca mais uma vez os dados de um item a completar |
| `lanti lib rename ANTIGA NOVA` | Muda uma chave de citação |
| `lanti lib move KEY… --collection CAMINHO` | Move para outra coleção ou outro projeto |
| `lanti lib copy KEY… --collection CAMINHO` | Faz uma cópia separada |
| `lanti lib link KEY… --collection CAMINHO` | Adiciona um link em outra coleção |
| `lanti lib unlink KEY… --collection CAMINHO` | Tira de uma coleção sem apagar |
| `lanti lib delete KEY…` | Move artigos ou coleções para o Lixo |
| `lanti lib tag add TAG KEY…` | Etiqueta vários artigos; `tag rename` e `tag remove` alteram uma etiqueta |
| `lanti lib relate KEY KEY…` | Relaciona artigos entre si; `unrelate` desfaz |
| `lanti lib merge KEY KEY…` | Mescla as cópias de um mesmo artigo |
| `lanti lib collection rename CAMINHO NOME` | Renomeia uma coleção; os links para dentro dela acompanham |
| `lanti lib relocate KEY` | Localiza de novo as anotações depois que o PDF mudou |
| `lanti lib export KEY --pdf -o ARQUIVO` | Exporta o PDF com as anotações |
| `lanti lib import zotero` | Importa do Zotero |
| `lanti lib import folder PASTA` | Copia todos os PDFs e EPUBs de uma pasta; as pastas dentro dela viram coleções |
| `lanti lib connector` | Recebe artigos da extensão do navegador sem o app |
| `lanti lib check` | Verifica se há problemas no projeto |

No `lib search`, escreva várias palavras sem aspas: `lanti lib search attention vaswani`.

Uma chave de citação pode ser escrita como `KEY` ou `@KEY`.

Alguns exemplos:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## Arquivos de referências {#ref-files}

Um arquivo `.bib`, RIS ou de outro formato de referências, por si só, sem projeto.

| Comando | O que faz |
|---|---|
| `lanti lib file show ARQUIVO` | Mostra o que há nele |
| `lanti lib file convert ARQUIVO -o SAIDA.ris` | Grava em BibTeX, RIS, CSL JSON ou EndNote XML e diz o que se perde |
| `lanti lib file rekey ARQUIVO.bib` | Dá às entradas chaves de citação como as do Lanti; `--dry-run` só as lista |
| `lanti lib file edit ARQUIVO.bib KEY --set year=2017` | Altera um campo e nada mais no arquivo |
| `lanti lib file duplicates ARQUIVO` | Artigos que aparecem nele mais de uma vez |
| `lanti default-app` | Qual app abre arquivos PDF e de referências; `--set bib,ris` define o Lanti (no Windows, abre as configurações, onde você escolhe) |

## Citações e bibliografias {#cite}

Artigos da sua biblioteca, escritos em um [estilo de citação](/pt-br/docs/styles/).

| Comando | O que faz |
|---|---|
| `lanti lib cite KEY…` | A citação, como `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | A bibliografia desses artigos; sem chaves, a do projeto inteiro |
| `lanti lib cite --collection CAMINHO` | A bibliografia de uma coleção |
| `lanti lib style search PALAVRAS…` | Encontra um estilo pelo nome; `--kind numeric` e `--field biology` restringem a busca |
| `lanti lib style set ESTILO` | Define o estilo do projeto; `--locale` escolhe o idioma, `--copy` coloca também o arquivo dele no projeto |
| `lanti lib style unset` | Tira o estilo do projeto |
| `lanti lib style list` | Os estilos que você adicionou |
| `lanti lib style add ARQUIVO` | Adiciona um estilo de um arquivo `.csl` ou de um endereço da web |
| `lanti lib style remove ID` | Move para o Lixo um estilo que você adicionou |
| `lanti lib style check ARQUIVO` | Diz o que está errado em um arquivo `.csl`, e em que linha |

Sem `--style`, vale o estilo do projeto ou, se não houver, APA. `--locale pt-BR` define o idioma.

Com um só artigo, `--locator "p. 5"` indica o lugar, `--prefix` e `--suffix` põem palavras antes e depois, e `--suppress-author` omite os autores.

`-o` grava um arquivo: `.rtf`, `.html`, `.md` ou `.txt`. Sem arquivo, escolha o formato com `--format`. Artigos com números de página ficam sem endereço da web, a não ser que você use `--urls`.

## Dentro de um artigo {#pdf}

Sempre que um comando recebe um PDF, `@KEY` indica um artigo da sua biblioteca. O caminho de um arquivo também serve.

| Comando | O que faz |
|---|---|
| `lanti text @KEY --pages 3-5` | Extrai o texto |
| `lanti search @KEY "palavras"` | Busca em um artigo |
| `lanti grep "palavras" "refs/**/*.pdf"` | Busca no texto de muitos PDFs |
| `lanti outline @KEY` | O sumário |
| `lanti render @KEY --pages 1 -o pagina.png` | Transforma uma página em imagem |
| `lanti annotate @KEY --quote "texto"` | [Realça uma frase](/pt-br/docs/agents/#annotate) |
| `lanti annotations @KEY` | Lista as anotações |
| `lanti annotate edit @KEY --id ID --text "…"` | Muda o comentário de uma anotação, ou a cor com `--color` |
| `lanti annotate delete @KEY --id ID` | Apaga uma anotação |
| `lanti annotate export @KEY -o ARQUIVO.xfdf` | Exporta as anotações |
| `lanti annotate import ARQUIVO --to @KEY` | Importa anotações |
| `lanti takeoff @KEY --csv ARQUIVO.csv` | Grava as medidas em uma tabela |
| `lanti ocr @KEY` | Reconhece o texto de um PDF digitalizado. No Linux, antes abra uma vez um PDF digitalizado no app, para baixar os modelos. No Windows, isso deixa o reconhecimento mais preciso |

Há dezenas de outros para PDFs em geral: juntar, dividir, girar, comprimir, criptografar, assinar, preencher formulários, comparar duas versões e assim por diante. Veja `lanti --help`. Eles nunca alteram um PDF da sua biblioteca nem gravam por cima dos arquivos que o Lanti guarda com ele: use `-o` para gravar em outro arquivo.

## Ajustes e logs {#paths}

`lanti paths` mostra onde ficam o arquivo de ajustes, os logs e a lista dos seus projetos, e a que projeto a pasta atual pertence. Acrescente um nome para mostrar um só caminho, útil em scripts:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Atualizar {#update}

O comando que veio com o app é atualizado junto com ele. Se você instalou só o comando, `lanti update` o substitui pela versão mais recente, e `lanti update --check` apenas diz se há uma.

## Em scripts {#scripts}

- `--json` devolve JSON. Nesse caso, os erros, incluindo os de opções inválidas, também vêm em JSON na saída de erro padrão, com um código e muitas vezes uma dica.
- Os comandos que alteram a biblioteca aceitam `--dry-run`, que diz o que aconteceria e não muda nada.
- `lanti schema lib-list` descreve a saída de `lanti lib list`, e o mesmo vale para os outros; `lanti commands --json` lista todos os comandos e opções e todos os códigos de erro.
- `lanti batch` lê muitas tarefas da entrada padrão e as executa ao mesmo tempo.
- Os comandos nunca param para fazer uma pergunta.

| Código de saída | Significado |
|---|---|
| 0 | Deu certo |
| 1 | O comando rodou, e a resposta é não: o artigo já está lá ou não pode ser identificado, o `grep` ou o `lib style search` não encontrou nada, o `lib cite` não tinha nada para citar, o `lib check` ou o `lib style check` encontrou erros, uma conversão com `--strict` perderia dados, ou o item foi renomeado, movido ou apagado, mas não foi possível corrigir um link para ele |
| 2 | Opções inválidas, ou o projeto, o item ou a coleção não existe |
| 3 | Não foi possível ler ou gravar um arquivo, ou outro programa não parava de alterar o projeto |
| 4 | Um arquivo está danificado ou não faz sentido |
| 5 | É necessária uma senha |
| 6 | Outra falha |
| 7 | Um problema com o scanner |
| 8 | Falha na rede ou em um serviço on-line |
