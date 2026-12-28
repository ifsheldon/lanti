# Estilos de citação

O estilo de citação define a aparência das citações e da bibliografia: APA, IEEE, Nature, GB/T 7714 ou o que a sua revista pede. O Lanti já vem com mais de 11 mil. Não é preciso instalar nada, e eles funcionam sem internet.

## Encontrar um estilo {#find}

Onde você escolhe o estilo, digite parte do nome, como `JAMA`, `7714` ou `nature`. Os artigos selecionados aparecem na hora nesse estilo, no texto e na bibliografia, e assim você vê se é o que procura.

Você também pode filtrar a lista pela forma de citar (autor e ano, números, notas de rodapé) e pela área. Muitas revistas usam o mesmo estilo de outra, e a lista diz qual. O idioma é escolhido embaixo, a não ser que o estilo tenha o seu próprio.

Na linha de comando:

```sh
lanti lib style search jama
```

Cada linha começa com o id do estilo. É ele que você passa para `--style`.

## Criar uma bibliografia {#bibliography}

Clique com o botão direito nos artigos selecionados, ou em uma coleção, e crie uma bibliografia. Também dá para criar a do projeto inteiro. Você a vê completa antes de copiar, imprimir ou salvar em RTF, HTML ou Markdown. O Word e o LibreOffice abrem RTF. Um artigo sem ano aparece marcado, e com um clique você o completa.

Para copiar rápido, selecione os artigos e pressione ⇧⌘C (Ctrl+Shift+C) para a bibliografia ou ⌥⌘C (Alt+Shift+C) para a citação, e cole no seu texto. O itálico é mantido. O estilo que você mais usa é definido nos ajustes.

O que você colou não muda sozinho. Se citar outro artigo depois, copie a bibliografia de novo.

A linha de comando também faz isso:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

O primeiro comando grava em um arquivo a bibliografia do projeto inteiro. O segundo mostra `(Vaswani et al., 2017, p. 5)`. O resto está em [Linha de comando](/pt-br/docs/cli/#cite).

## Um só estilo para o projeto {#project}

Escreva o estilo no `lanti.toml`, na pasta do projeto, e todos que trabalham nele obtêm as mesmas citações:

```toml
style = "apa"
locale = "pt-BR"
```

`locale` é o idioma, e você pode omiti-lo. `style` também pode ser um arquivo `.csl` da pasta do projeto, como `my-journal.csl`.

## GB/T 7714 em chinês e inglês {#gbt7714}

Busque `7714` e escolha um estilo com “双语” (bilíngue) no nome. Há a edição de 2025 e a de 2015, cada uma com números, autor e ano ou notas. As obras em chinês recebem “等”, e as em inglês, “et al.”:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

O Lanti reconhece o idioma pelo título, então não é preciso preencher nada. Para usar o estilo no projeto inteiro, coloque o id dele no `lanti.toml`:

```toml
style = "GB-T-7714—2025（顺序编码，双语）"
```

## Adicionar seu próprio estilo {#own}

Se a revista ou a universidade lhe der um arquivo `.csl`, arraste-o para a janela em que você escolhe o estilo ou adicione-o no fim da lista. Se houver algo errado no arquivo, o Lanti diz o que é e em que linha.

A linha de comando aceita um arquivo ou um endereço da web:

```sh
lanti lib style add my-journal.csl
```

Um estilo com o mesmo id substitui o que você tinha adicionado antes. `lanti lib style list` mostra os que você adicionou. Estilos no formato antigo, de antes de 2010, não podem ser usados.

## Alterar um estilo {#change}

Um arquivo `.csl` é texto simples, então você pode alterá-lo em qualquer editor de texto ou pedir isso ao seu agente. Comece por um estilo parecido com o que precisa: todos estão no GitHub, no [projeto CSL](https://github.com/citation-style-language/styles) e na [comunidade chinesa do Zotero](https://github.com/zotero-chinese/styles). Salve com outro nome e mude o `<title>` e o `<id>`, para manter também o original. A [documentação do CSL](https://docs.citationstyles.org) explica o que pode ir no arquivo.

Depois de cada alteração, verifique o arquivo e veja o resultado:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

O `check` mostra cada erro com a linha:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

Quando estiver certo, adicione-o ao Lanti, ou deixe-o na pasta do projeto e ponha o nome dele no `lanti.toml`.

## Quem faz os estilos {#authors}

Os estilos são obra do [projeto Citation Style Language](https://citationstyles.org) e da comunidade chinesa do Zotero. Seus muitos autores os compartilham sob a licença [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). Obrigado a todos eles.

As abreviações dos nomes de revistas vêm da lista de revistas do MEDLINE e da List of Title Word Abbreviations, mantida pelo [Centro Internacional do ISSN](https://www.issn.org). Obrigado também a eles.
