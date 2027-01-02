# A pasta do projeto

Um projeto é uma pasta comum, e os arquivos dela são a própria biblioteca. Não há um banco de dados escondido em outro lugar. Edite os arquivos em um editor, processe-os com scripts ou deixe um agente de IA alterá-los, e o Lanti mostra o resultado na hora.

## Como ela é {#layout}

```
my-research/
  lanti.toml                      marca o projeto e guarda os ajustes dele
  refs/                           os artigos ficam aqui
    transformers/                 uma coleção
      vaswani2017attention/       um artigo, com o nome da chave de citação
        vaswani2017attention.pdf
        ref.bib                   os dados do artigo
        metadata.toml             etiquetas e quando foi adicionado
        lock.toml                 de onde veio o PDF e a soma de verificação
        annotation.jsonc          anotações
        assets/                   notas, slides, vídeos
    course/week1/                 outra coleção
      vaswani2017attention/
        link.toml                 um link para o artigo acima
```

Seu manuscrito e seu código também podem ficar na pasta do projeto. O Lanti só cuida de `refs/`.

## Cada arquivo {#each}

| Arquivo | O que contém | Posso editar? |
|---|---|---|
| `lanti.toml` | O nome do projeto, o estilo de citação e outros ajustes | Sim |
| `KEY.pdf`, `KEY.epub` | O artigo | Melhor não: as anotações sairiam do lugar |
| `ref.bib` | Uma entrada BibTeX | Sim |
| `metadata.toml` | Etiquetas e quando foi adicionado | Sim |
| `annotation.jsonc` | Anotações | Sim |
| `KEY.pdf.ocr.json` | Texto reconhecido em um PDF digitalizado | Gravado pelo Lanti |
| `assets/` | Qualquer outra coisa sobre o artigo | Sim, coloque o que quiser |
| `lock.toml` | Endereço de download e soma de verificação de cada PDF | Gravado pelo Lanti |
| `link.toml` | Aponta para um item de outra coleção | Gravado pelo Lanti |

Depois de editar, verifique se tudo continua legível:

```sh
lanti lib check
```

Mude uma chave de citação no app ou com `lanti lib rename`, não renomeando a pasta: a chave está escrita em vários dos arquivos.

## Os ajustes do projeto {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

Este é o `lanti.toml`. Todas as linhas são opcionais, e um arquivo vazio basta.

- `name` é o nome do projeto no app. Sem ele, vale o nome da pasta.
- `refs` são as pastas onde ficam os artigos.
- `style` é o [estilo de citação](/pt-br/docs/styles/#project), para que todos os que têm o projeto obtenham as mesmas citações. Para um estilo que não vem com o Lanti, coloque o arquivo `.csl` dele ao lado de `lanti.toml` e escreva aqui o nome do arquivo.
- `locale` é o idioma das citações, para os estilos que não definem um.
- `related` guarda os [artigos relacionados](/pt-br/docs/library/#related), um grupo por linha.

Os comentários que você escrever nele são mantidos.

## Dados do artigo {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Há uma entrada por arquivo, e a chave dela é o nome da pasta. Escreva letras acentuadas e caracteres chineses normalmente. O que não tem um tipo no BibTeX, como um filme ou uma palestra, é um `@misc`, e `entrysubtype` diz o que é.

## Etiquetas {#metadata}

```toml
tags = ["nlp", "ler com atenção"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` é opcional. Os arquivos de `assets/` listados ali também ganham uma soma de verificação em `lock.toml`.

## Anotações {#annotations}

Cada anotação fica em uma linha própria, e assim o Git mostra qual foi adicionada ou alterada.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "ideia central", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` é o texto marcado, `comment` é o comentário sobre ele e `by` é quem o adicionou.
- As posições, como `quads`, usam as coordenadas do próprio PDF. Para adicionar uma anotação, é mais fácil usar [`lanti annotate`](/pt-br/docs/agents/#annotate), que calcula a posição para você.
- Em um livro, `chapter` e `at` ficam no lugar de `page` e `quads`: em que capítulo está a anotação e em quais caracteres.
- Você pode escrever comentários com `//`. Os que ficam em uma linha própria são mantidos.

Para ver o formato completo de qualquer um desses arquivos, execute, por exemplo:

```sh
lanti schema annotation.jsonc
```

## O que não está no projeto {#outside}

A página em que você está, o que você já leu, a disposição das janelas e listas e os seus ajustes ficam só neste computador, fora do projeto. Se eles se perderem, seus artigos e anotações continuam lá.

| Sistema | Ajustes | O restante | Log |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | a mesma pasta | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` na pasta da coluna anterior |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` na pasta da coluna anterior |

Para saber onde eles estão no seu computador, execute:

```sh
lanti paths
```

- **Os ajustes** ficam em `settings.toml`. O arquivo lista todos, com o valor padrão e um comentário, incluindo alguns que não aparecem na janela de Ajustes. Edite-o, e a mudança passa a valer quando você voltar à janela do Lanti.
- **O log** guarda os últimos 3 dias. Você pode mudar isso em “Ajustes › Solução de problemas”.
