# Citar

Todo artigo tem uma chave de citação, como `vaswani2017attention`. Você a usa para indicar o artigo enquanto escreve, e o BibTeX cuida da bibliografia. O Lanti também pode [criar a bibliografia](#styles) no estilo de que você precisa.

## Copiar {#copy}

Selecione um artigo e clique em “Copiar chave de citação” ou “Copiar BibTeX” nos detalhes. As duas opções também estão no menu do botão direito. Com vários artigos selecionados, você copia todos, com as chaves separadas por vírgulas, prontas para o `\cite{}`.

## Exportar o projeto inteiro {#export}

“Arquivo › Exportar BibTeX…” grava o projeto inteiro em um só arquivo `.bib`. Ele sempre inclui todos os artigos, seja qual for a coleção que você está vendo.

A linha de comando faz o mesmo, então você pode incluí-la no script que compila seu artigo:

```sh
lanti lib bib -o references.bib
```

## Exportar alguns artigos {#export-some}

Clique com o botão direito em um artigo, em vários selecionados ou em uma coleção e escolha “Exportar”: BibTeX, RIS, CSL JSON ou EndNote XML. A exportação de uma coleção inclui as coleções dentro dela.

## Omitir campos {#fields}

O BibTeX que você copia não leva o resumo nem o caminho do arquivo no seu computador. Escolha os campos em “Ajustes › Geral”, em “Campos omitidos”. Na sua biblioteca, tudo continua lá.

Ao exportar, você vê primeiro quais campos os artigos têm. Os que você marcar não são gravados no arquivo; os dos ajustes já vêm marcados.

Na linha de comando, indique os campos:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## No seu texto {#write}

**LaTeX**

```tex
O Transformer se baseia apenas em atenção~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
O Transformer se baseia apenas em atenção @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
O Transformer se baseia apenas em atenção [@vaswani2017attention].
```

São essas ferramentas que definem a aparência das citações.

## Bibliografias e estilos de citação {#styles}

O Lanti também escreve citações e bibliografias, em [mais de 11 mil estilos](/pt-br/docs/styles/). Copie e cole no Word, no LibreOffice, no Google Docs ou em um e-mail.

Não há plugins para esses programas, então o que você colou não muda sozinho. Se você escreve em Markdown, o Pandoc pode gerar o arquivo do Word com os mesmos estilos `.csl`:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Alternar entre o TeX e o PDF {#synctex}

Se você escreve em LaTeX, o Lanti pode mostrar o artigo em que você está trabalhando e acompanhar o seu editor. Compile com `-synctex=1`; `latexmk -synctex=1` também funciona.

- **Do PDF para o código-fonte:** segure ⇧⌘ (Ctrl+Shift) e clique, ou clique com o botão direito e escolha “Ir para o código-fonte TeX”. Antes, escolha seu editor em “Ajustes › Leitor”: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX ou outro programa.
- **Do código-fonte para o PDF:** configure o editor para executar este comando, com as variáveis dele no lugar do arquivo e da linha:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Chaves de citação {#keys}

A chave é criada quando você adiciona um artigo: o sobrenome do primeiro autor, o ano e a primeira palavra significativa do título. Nomes e títulos em chinês usam pinyin. Se a chave já existir, um `a` ou `b` é acrescentado.

Depois disso ela nunca muda sozinha, porque você pode já tê-la usado no seu texto.

Para mudá-la, clique na chave de citação nos detalhes, digite a nova e aperte Return. A pasta, o nome do PDF e a chave no BibTeX mudam juntos. No seu manuscrito, a troca fica por sua conta.

Uma chave pode ter letras, dígitos, `_`, `-` e `.`, e começa com uma letra ou um dígito.

## Alterar os dados {#edit}

Altere-os nos detalhes, ou abra o `ref.bib` da pasta do item em qualquer editor. O Lanti não substitui suas alterações pelo que encontra na internet.

Nos detalhes, você digita texto comum, do jeito que aparece. O Lanti acrescenta o que o BibTeX exige: chaves nas palavras que precisam manter as maiúsculas, como `{BERT}`, e uma barra invertida antes de sinais como `&` e `%`. O que você não altera continua escrito como estava.
