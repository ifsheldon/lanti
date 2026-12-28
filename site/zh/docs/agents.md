# 和智能体一起用

兰亭带有一个 `lanti` 命令，Codex、Claude Code 这样的智能体可以用它找论文、读论文、划重点。它们加的标注马上就会出现在你打开的论文上，并写着是谁加的。

兰亭自己不带 AI，也不会把论文发给任何模型。智能体读到的内容会不会发出去，由你用的智能体决定。

## 准备 {#setup}

打开“设置 › 通用”，在“命令行和 AI agent”里安装这两样：

- **`lanti` 命令。** 在 macOS 上，这里可以安装和移除它。在 Linux 和 Windows 上，它和应用一起安装。
- **给智能体用的 skill。** 一份说明，告诉智能体怎么用兰亭。放在 `~/.claude/skills`（Claude Code）和 `~/.agents/skills`（Codex 和其他智能体）里，跟着应用更新。

第一次打开兰亭时也会问你要不要装。用命令装 skill 是：

```sh
lanti skill install
```

不支持 skill 的智能体，让它运行 `lanti --help` 就行。

## 试一试 {#try}

在项目文件夹里打开你的智能体，然后用平常的话说：

- “把 arXiv 上的 1706.03762 加到 transformers 集合里。”
- “我的文献库里有哪些 2020 年以后讲强化学习的论文？”
- “读一下 @vaswani2017attention，把讲训练成本的地方标出来，写上备注。”
- “检查 draft.tex 里引用的每一处，看看原文是不是真的这么说。”
- “把还没读的论文按主题分到集合里。”
- “给 draft.md 里引用的论文排一份 APA 的参考文献表。”

## 标出一句话 {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "核心观点" --by Claude
```

- `@` 后面是引用键。
- `--quote` 是论文里的原文。兰亭自己找到位置；找不到，或者有好几处一样的，就报错，什么都不写。
- `--page` 可以不写，不写就在全文里找。
- `--by` 写上智能体的名字，之后能把它加的和你加的分开。
- `--kind` 可以换成 `underline`、`squiggly`、`strikeout` 或 `note`（要带上 `--comment`），`--color` 可以换颜色。

列出一篇论文的所有标注：

```sh
lanti annotations @vaswani2017attention
```

列表里每一条都有一个 ID，用它来修改或删除：

```sh
lanti annotate edit @vaswani2017attention --id ID --text "支持第 3 节"
lanti annotate delete @vaswani2017attention --id ID
```

## 排一份参考文献表 {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

第一条命令把列出的论文排成参考文献表，一篇都不写就是整个项目的。不写 `--style` 时用项目定的样式，项目没有定就用 APA。第二条按名字找[样式](/zh/docs/styles/)。

## 直接读写文件 {#files}

加标签、去掉标签、给标签改名，用 `lanti lib tag`；改 `ref.bib` 里的书目信息，用 `lanti lib file edit`。写笔记不需要专门的命令，智能体直接改[项目文件夹](/zh/docs/files/)里的文件就行。改完用 `lanti lib check` 检查一遍。

## 不会弄坏的 {#safety}

- 论文的 PDF 不能用 `lanti` 命令改，要改只能另存一份。输出也不能盖掉兰亭放在论文旁边的文件。
- 会改文献库的命令都可以加 `--dry-run`，只说会怎样，不真的改。
- 项目放在 Git 里的话，智能体改了什么都能看到，也能退回去。
