# 引用

每篇论文有一个引用键，比如 `vaswani2017attention`。写作时用它指这篇论文，参考文献由 BibTeX 生成。兰亭也能[直接排好参考文献表](#styles)，样式任选。

## 拷贝 {#copy}

选中论文，在详细信息里点“拷贝引用键”或“拷贝 BibTeX”，右键菜单里也有。选中几篇时一起拷贝，引用键用逗号隔开，可以直接贴进 `\cite{}`。

## 导出整个项目 {#export}

“文件 › 导出 BibTeX…”把整个项目导出成一个 `.bib` 文件。它总是包括所有论文，不管你当时在看哪个集合。

用命令行也一样，可以写进编译论文的脚本里：

```sh
lanti lib bib -o references.bib
```

## 导出一部分 {#export-some}

右键点一篇论文、选中的几篇或一个集合，选“导出”：BibTeX、RIS、CSL JSON 或 EndNote XML。导出集合时，里面的集合也包括在内。

## 去掉不要的字段 {#fields}

拷贝的 BibTeX 里没有摘要，也没有文件在你电脑上的路径。去掉哪些字段，在“设置 › 通用”的“忽略的字段”里选。文献库里的信息一样不少。

导出时会先列出这些论文有哪些字段，勾选的不会写进文件。设置里选的已经勾上了。

用命令行时，写明要去掉的字段：

```sh
lanti lib bib --without abstract,file -o references.bib
```

## 在文章里用 {#write}

**LaTeX**

```tex
Transformer 只用注意力机制~\cite{vaswani2017attention}。

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Transformer 只用注意力机制 @vaswani2017attention。

#bibliography("references.bib")
```

**Markdown（Pandoc、Quarto）**

```md
Transformer 只用注意力机制 [@vaswani2017attention]。
```

引文的样式由这些工具决定。

## 参考文献表和引文样式 {#styles}

兰亭也能直接排出引用和参考文献表，有[一万一千多种样式](/zh/docs/styles/)。拷贝以后贴进 Word、LibreOffice、Google Docs 或者邮件就行。

兰亭没有这些软件的插件，所以贴进去以后不会自动更新。如果你用 Markdown 写作，Pandoc 可以直接生成 Word 文件，用的也是 `.csl` 样式：

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## 在 TeX 和 PDF 之间跳转 {#synctex}

写 LaTeX 时，可以用兰亭看正在写的文章，和编辑器互相跳转。编译时要加 `-synctex=1`，用 `latexmk` 也一样。

- **从 PDF 跳到源码：** 按住 ⇧⌘（Ctrl+Shift）点一下，或者右键选“跳转到 TeX 源码”。先在“设置 › 阅读器”里选好编辑器：VS Code、Cursor、Zed、Sublime Text、Emacs、VimTeX，或者别的程序。
- **从源码跳到 PDF：** 让编辑器运行这条命令，文件和行号换成它自己的写法：

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## 引用键 {#keys}

添加论文时自动起：第一作者的姓、年份、标题里第一个有实际意义的词。中文用拼音，比如张三 2020 年的《深度学习综述》是 `zhang2020shendu`。重名时后面加 `a`、`b`。

起好以后不会自己变，因为你可能已经写进文章里了。

要改，在详细信息里点引用键，改好按回车。文件夹、PDF 的名字和 BibTeX 里的键会一起改。你的文章里用到的，要自己改。

可以用字母、数字、`_`、`-` 和 `.`，开头是字母或数字。

## 修改书目信息 {#edit}

在详细信息里直接改，或者用编辑器改条目文件夹里的 `ref.bib`。兰亭不会用网上查到的信息覆盖你的改动。

在详细信息里看到什么就改什么，打普通的文字就行。BibTeX 要的写法由兰亭加上：必须保持大写的词加花括号，比如 `{BERT}`；`&`、`%` 这类符号前面加反斜杠。没改动的部分保持原来的写法。
