# 项目文件夹

一个项目就是一个普通文件夹，这些文件就是文献库本身，没有藏在别处的数据库。用编辑器改、用脚本处理、交给智能体改都可以，兰亭会马上看到变化。

## 长什么样 {#layout}

```
my-research/
  lanti.toml                      项目的标记和设置
  refs/                           论文都在这里
    transformers/                 一个集合
      vaswani2017attention/       一篇论文，用引用键命名
        vaswani2017attention.pdf
        ref.bib                   书目信息
        metadata.toml             标签和加入时间
        lock.toml                 PDF 的来源和校验值
        annotation.jsonc          标注
        assets/                   笔记、幻灯片、视频
    course/week1/                 另一个集合
      vaswani2017attention/
        link.toml                 链接，指向上面那一篇
```

项目文件夹里也可以放你的文稿和代码，兰亭只管 `refs/`。

## 每个文件 {#each}

| 文件 | 内容 | 可以直接改吗 |
|---|---|---|
| `lanti.toml` | 项目的名字、引文样式和别的设置 | 可以 |
| `引用键.pdf`、`引用键.epub` | 论文 | 不要改，标注的位置会对不上 |
| `ref.bib` | 一个 BibTeX 条目 | 可以 |
| `metadata.toml` | 标签和加入时间 | 可以 |
| `annotation.jsonc` | 标注 | 可以 |
| `引用键.pdf.ocr.json` | 从扫描件里认出的文字 | 由兰亭写 |
| `assets/` | 任何相关的文件 | 可以，随便放 |
| `lock.toml` | 每个 PDF 的下载地址和校验值 | 由兰亭写 |
| `link.toml` | 指向另一个集合里的条目 | 由兰亭写 |

改完以后可以检查一遍有没有写错：

```sh
lanti lib check
```

给论文改名（引用键）要在应用里改，或者用 `lanti lib rename`，不要直接改文件夹的名字，因为有几个文件里都写着这个键。

## 项目的设置 {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

这是 `lanti.toml`。每一行都可以不写，空文件也行。

- `name` 是项目在应用里的名字，不写就用文件夹的名字。
- `refs` 是放论文的文件夹。
- `style` 是[引文样式](/zh/docs/styles/#project)。写上以后，每个有这个项目的人排出来的引用都一样。要用兰亭没有自带的样式，把它的 `.csl` 文件放在 `lanti.toml` 旁边，这里写文件名。
- `locale` 是引用用的语言，样式自己没有规定时才看它。
- `related` 是[互相关联的论文](/zh/docs/library/#related)，一行一组。

你写在里面的注释会保留。

## 书目信息 {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

一个文件只放一个条目，键和文件夹的名字相同。中文和带重音的字母直接写，不用转义。BibTeX 没有对应类型的，比如电影、演讲，写成 `@misc`，具体是什么写在 `entrysubtype` 里。

## 标签 {#metadata}

```toml
tags = ["nlp", "要精读"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` 可以不写。列在里面的 `assets/` 文件，也会在 `lock.toml` 里记下校验值。

## 标注 {#annotations}

一条标注一行，这样在 Git 里能看出加了哪条、改了哪条。

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "核心观点", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` 是标出的原文，`comment` 是备注，`by` 是谁加的。
- 位置（`quads` 这类）用 PDF 自己的坐标。要加新的标注，用 [`lanti annotate`](/zh/docs/agents/#annotate) 更省事，它会自己算出位置。
- 书上的标注不写 `page` 和 `quads`，写 `chapter` 和 `at`：在第几章，是里面的第几个字到第几个字。
- 可以用 `//` 写注释，独占一行的会保留。

每种文件的完整格式可以用命令查看，比如：

```sh
lanti schema annotation.jsonc
```

## 不在项目里的 {#outside}

读到第几页、已读还是未读、窗口和列表的布局，还有你的设置，只记在这台电脑上，不会进项目文件夹。这些丢了，论文和标注都还在。

| 系统 | 设置 | 其他 | 日志 |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | 同一个文件夹 | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | 前一个文件夹里的 `Logs` |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | 前一个文件夹里的 `logs` |

想知道它们在你电脑上的什么位置，运行：

```sh
lanti paths
```

- **设置**在 `settings.toml` 里。每一项都列出来了，写着默认值和说明，也包括设置窗口里没有显示的几项。改完以后回到兰亭的窗口，就会生效。
- **日志**只留最近 3 天，可以在“设置 › 故障排除”里改。
