# Trabalhar com agentes de IA

O Lanti vem com o comando `lanti`, que agentes de IA como Codex e Claude Code usam para encontrar artigos, lê-los e realçar trechos. O que eles adicionam aparece na hora no artigo que você tem aberto, com o nome deles.

O Lanti não tem IA própria e nunca envia seus artigos a um modelo. O que um agente lê pode ou não ser enviado ao provedor dele: isso depende do agente que você usa.

## Prepare {#setup}

Em “Ajustes › Geral”, “Linha de comando e agentes de IA” instala duas coisas:

- **O comando `lanti`.** No macOS, é aqui que você o instala e remove. No Linux e no Windows, ele é instalado com o app.
- **A skill para agentes de IA.** São instruções que explicam a um agente como usar o Lanti. Elas ficam em `~/.claude/skills` (Claude Code) e `~/.agents/skills` (Codex e outros) e são atualizadas com o app.

O Lanti também pergunta sobre isso na primeira vez que você o abre. Para instalar a skill pela linha de comando:

```sh
lanti skill install
```

Se o seu agente não aceita skills, peça a ele que execute `lanti --help`.

## Experimente {#try}

Abra seu agente na pasta do projeto e peça com suas próprias palavras:

- “Adicione o 1706.03762 do arXiv à coleção transformers.”
- “Quais artigos sobre aprendizado por reforço, de 2020 para cá, eu tenho?”
- “Leia @vaswani2017attention, realce onde ele fala do custo de treinamento e adicione um comentário.”
- “Confira todas as citações em draft.tex. O artigo diz mesmo isso?”
- “Organize em coleções, por tema, os artigos que ainda não li.”
- “Monte uma bibliografia em APA com os artigos citados em draft.md.”

## Realce uma frase {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "ideia central" --by Claude
```

- Depois de `@` vem a chave de citação.
- `--quote` é um trecho do artigo. O Lanti encontra onde ele está. Se não estiver lá, ou aparecer mais de uma vez, você recebe um erro e nada é gravado.
- `--page` é opcional. Sem ele, a busca é feita no artigo inteiro.
- `--by` é o nome do agente, para que você possa distinguir as anotações dele das suas.
- `--kind` também pode ser `underline`, `squiggly`, `strikeout` ou `note` (que exige `--comment`), e `--color` muda a cor.

Liste todas as anotações de um artigo:

```sh
lanti annotations @vaswani2017attention
```

Cada uma tem um ID nessa lista. Use-o para mudar ou apagar a anotação:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "sustenta a seção 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Fazer uma bibliografia {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

O primeiro comando escreve a bibliografia dos artigos indicados, ou do projeto inteiro se você não indicar nenhum. Sem `--style`, ele usa o estilo do projeto ou, se não houver, APA. O segundo encontra um [estilo](/pt-br/docs/styles/) pelo nome.

## Ler e gravar os arquivos {#files}

`lanti lib tag` etiqueta artigos, tira etiquetas e as renomeia, e `lanti lib file edit` muda os dados de um `ref.bib`. Não há comando para escrever notas: os agentes editam diretamente os arquivos da [pasta do projeto](/pt-br/docs/files/) e depois executam `lanti lib check` para conferir se está tudo certo.

## O que os agentes não conseguem estragar {#safety}

- Os comandos `lanti` nunca alteram o PDF de um artigo. As edições vão para uma cópia, e um arquivo de saída não pode substituir os arquivos que o Lanti guarda com um artigo.
- Os comandos que alteram a biblioteca aceitam `--dry-run`, que só diz o que aconteceria.
- Com o projeto no Git, você vê tudo o que um agente mudou e pode voltar atrás.
