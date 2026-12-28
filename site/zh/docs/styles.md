# 引文样式

引文样式决定引用和参考文献表排成什么样：GB/T 7714、APA、IEEE、Nature，或者期刊指定的那一种。兰亭自带一万一千多种，不用安装，不联网也能用。

## 找一种样式 {#find}

在选样式的地方输入名字的一部分，比如 `7714`、`JAMA`、`nature`。选中的论文马上按这种样式排出来，正文里的引用和参考文献表都有，一看就知道是不是你要的。

也可以按引用的格式（作者和年份、编号、脚注）和学科来筛选。很多期刊用的是同一种样式，列表里会写明和哪一种一样。语言在最下面选；有些样式自己规定了语言，就不能另选。

用命令行找：

```sh
lanti lib style search jama
```

每行开头是样式的 id，`--style` 后面写的就是它。

## 创建参考文献表 {#bibliography}

选中几篇论文，或者选一个集合，点右键创建参考文献表，整个项目也可以。先看到完整的结果，再拷贝、打印，或者存成 RTF、HTML、Markdown。RTF 可以用 Word 和 LibreOffice 打开。没有年份的论文会标出来，点一下就能补上。

只想快点拷贝，就选中论文，按 ⇧⌘C（Ctrl+Shift+C）拷贝参考文献表，按 ⌥⌘C（Alt+Shift+C）拷贝引用，再贴进你的文章，斜体等格式都在。常用的样式在设置里选。

贴进文章以后不会自动更新。后来又引用了别的论文，就再拷贝一次参考文献表。

命令行也可以：

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

第一条把整个项目的参考文献表写进文件，第二条输出 `(Vaswani et al., 2017, p. 5)`。其他用法见[命令行](/zh/docs/cli/#cite)。

## 整个项目用同一种样式 {#project}

在项目文件夹的 `lanti.toml` 里写上样式，一起写文章的人排出来就都一样：

```toml
style = "apa"
locale = "zh-CN"
```

`locale` 是语言，可以不写。`style` 也可以是项目文件夹里的一个 `.csl` 文件，比如 `my-journal.csl`。

## 中英文双语的 GB/T 7714 {#gbt7714}

搜索 `7714`，选名字里有“双语”的。有 2025 年版和 2015 年版，各有顺序编码、著者-出版年和注释三种。中文文献写“等”，英文文献写“et al.”：

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

兰亭看标题就知道是中文还是英文，不用逐条去填。要让整个项目都用它，把它的 id 写进 `lanti.toml`：

```toml
style = "GB-T-7714—2025（顺序编码，双语）"
```

## 添加自己的样式 {#own}

期刊或学校给了你一个 `.csl` 文件，就把它拖到选样式的窗口上，或者在列表底部添加。文件里有写错的地方，兰亭会告诉你错在哪、在第几行。

用命令行添加，可以给文件，也可以给网址：

```sh
lanti lib style add my-journal.csl
```

再添加一个 id 相同的，会换掉你以前加的那个。`lanti lib style list` 列出你加过的样式。2010 年以前的旧格式不能用。

## 修改样式 {#change}

`.csl` 是纯文本文件，用任何文本编辑器都能改，也可以交给智能体改。先找一种最接近的：全部样式都在 GitHub 上，分别来自 [CSL 项目](https://github.com/citation-style-language/styles)和 [Zotero 中文社区](https://github.com/zotero-chinese/styles)。另存成一个新文件，把里面的 `<title>` 和 `<id>` 也改掉，这样原来的那种还在。文件里能写什么，见 [CSL 的文档](https://docs.citationstyles.org)。

每改一次，检查一遍，再看看排出来的样子：

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` 会列出每一处错误和它的行号：

```text
my-journal.csl:7: there is no variable titel; is it title?
```

改好以后，添加到兰亭里；或者放在项目文件夹里，在 `lanti.toml` 里写上它的名字。

## 样式是谁做的 {#authors}

这些样式来自 [CSL 项目](https://citationstyles.org)和 Zotero 中文社区，由许多作者写成，以 [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) 许可分享。感谢他们每一位。

期刊名的缩写来自 MEDLINE 的期刊表，以及 [ISSN 国际中心](https://www.issn.org)维护的刊名用词缩写表（LTWA）。同样感谢他们。
