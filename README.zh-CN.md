<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/pics/icon-dark.svg">
    <img alt="兰亭的图标：一本翻开的书，书页上镂出一丛兰草" src="site/pics/icon-light.svg" width="112" height="112">
  </picture>
</p>

<h1 align="center">兰亭 Lanti</h1>

<p align="center"><a href="README.md">English</a> · 简体中文</p>

兰亭帮你收集、阅读和引用论文。它是 macOS、Windows 和 Linux 上的文献管理和 PDF 阅读工具，又轻又快，也能和你在用的 agent 一起工作。

你的论文真正归你。一个项目就是你自己的一个文件夹，里面每篇论文也是一个文件夹，放的都是普通文件：PDF、BibTeX、标签和标注。可以和代码一起放进 git，也可以用你喜欢的方式同步。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/library-zh-dark.webp">
  <img alt="文献库：左边是集合和标签，中间是论文列表，右边是选中论文的详细信息" src="docs/images/library-zh-light.webp">
</picture>

> **现状：** 0.1.3，早期版本。发布的版本都在[发布页](https://github.com/ifsheldon/lanti/releases)，也可以[在浏览器里试用](https://lanti.reify.ing/try/?lang=zh-Hans)，或者[自己编译](#编译)。Windows 版还没有签名，安装时系统会弹出警告。

## 能做什么

**文献库**

- 把 PDF 或 EPUB 拖进窗口，或者粘贴 DOI、arXiv 号、ISBN、网址，就能添加一篇论文或一本书。书目信息自动查好，arXiv 的论文连 PDF 一起下载。
- 导入文献文件：BibTeX、RIS、EndNote、CSL JSON、MARC，以及 Zotero 能读的其他格式。
- 在 Chrome、Edge、Safari 或 Firefox 里打开论文页面，点一下扩展，确认存到哪里，就能存进来。扩展从 [Chrome 应用商店](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip)或 [Microsoft Edge 加载项](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok)安装；Safari 的随 macOS 应用安装。Firefox 的还没有上架，现在要[自己构建](site/zh/docs/browser.md#install)。
- 用集合整理论文，集合就是普通的子文件夹；也可以加标签。同一篇论文可以放进几个集合，改一处，处处都变。可以按标题、作者、刊物、标签搜索，中文还能用拼音搜。
- 在列表里直接展开一篇论文，就能看到它的 PDF、笔记和你加的标注；双击一条标注，就翻到那一页。
- 同一篇论文存了两份，可以并排对照着合并，各自的 PDF、笔记和标注都留着。有关系的论文可以互相关联，比如预印本和正式发表的版本。
- 从 11,000 多种引文样式里挑一种，或者加上期刊自己的：引文和参考文献可以拷贝到 Word，可以打印，也可以存成 RTF、HTML 或 Markdown。给项目定好样式，合作者排出来的就和你一样。
- 拷贝一篇论文的引用键或 BibTeX，或者导出整个项目的 `.bib`。
- 单独打开一个 `.bib` 或 RIS 文件，不必加进文献库：改条目和引用键，找重复的，或者在 BibTeX、RIS、CSL JSON、EndNote XML 之间转换。转换会丢什么，事先说明。

**阅读**

- 在论文上加的高亮、便签、方框、文字和手写，存在论文旁边的一个文本文件里，PDF 本身从不改动。
- 阅读架上是正在读的论文、上次读到的页码，以及接下来要读的。
- 把标签页拖出去，就是一个单独的窗口。同一篇论文开在两个窗口里，标注两边同步。
- EPUB 的书也在同一个窗口里读：字号、字体可以调，也能加高亮和备注。
- 可以用 XFDF 和别的 PDF 软件交换标注，也可以导出一份标注画在页面上的 PDF。
- 写 LaTeX 时，可以从编辑器里的一行跳到 PDF 上对应的地方，也可以跳回去（SyncTeX）。
- 其他 PDF 用完整的阅读器和编辑器打开：标签页、搜索、扫描件文字识别、改文字和页面、表单、签名、测量，还能把两个版本叠起来比较。

**和 agent 一起用**

- 应用能做的，`lanti` 命令不开窗口也能做，还能输出 JSON。Codex、Claude 等可以用它找论文、划重点。
- 它们加的内容马上就能在应用里看到，每条标注都记着是谁加的。
- 兰亭自己没有 AI 功能：不总结，不聊天，不调用模型。

## 有多快

| | 兰亭 | Zotero |
|---|---:|---:|
| 启动，到第一条文献显示出来 | 115 毫秒 | 864 毫秒 |
| 搜索，到结果显示出来 | 33 毫秒 | 78 毫秒 |
| 内存，同时开着 10 篇 PDF | 365 MB | 1548 MB |

在同一台带 NVIDIA 显卡的 Linux 电脑上比较兰亭的开发版和 Zotero 11.0，两边放同样的 500 条文献。启动和搜索各测十次，内存测五次，取中间值，内存不含显存。搜索只算搜索本身：Zotero 在你停止输入后会先等半秒再搜，这半秒没有算进去。电脑和文献库不同，结果会有出入。[怎么测的](docs/perf/README.md)。

## 项目文件夹里有什么

```
my-research/
  lanti.toml                      项目的标记，写明论文放在哪里
  refs/
    transformers/                 一个集合
      vaswani2017attention/       一篇论文，用引用键命名
        vaswani2017attention.pdf
        ref.bib                   它的 BibTeX 条目
        metadata.toml             标签
        lock.toml                 PDF 的来源和哈希
        annotation.jsonc          你的标注，一条一行
        assets/                   其他文件：笔记、幻灯片、报告视频
```

这些文件就是文献库本身。搜索数据和阅读记录放在项目外面，不会出现在 diff 里。如果没有把 PDF 放进 git，`lanti lib fetch` 会把当初从网上下载的那些重新下载回来，并核对哈希。

**同步：** 兰亭自己不做同步。把文件夹放进 iCloud 或其他同步盘，或者用 git 管理，到另一台电脑上打开就能接着用。读到第几页只记在当前这台电脑上，不会跟着走。

**从 Zotero 搬过来：** 在空的文献库里或菜单里选“从 Zotero 导入…”，或者运行 `lanti lib import zotero`。条目、集合、标签、笔记、附件（包括视频和录音）和 PDF 上的标注都会复制到你的文件夹里，Zotero 自己的文献库不会变。

## 编译

Rust 的版本由 `rust-toolchain.toml` 指定，请用 rustup 的 `cargo`。Linux 上链接时需要 `libxkbcommon-dev`（X11 运行时还需要 `libxkbcommon-x11-0`）。

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop        # 应用
target/release/lanti --help         # 命令行
```

在 macOS 上，`scripts/bundle-macos.sh` 会打包出 `target/dist/Lanti.app`。

用 [Nix](https://nixos.org)（flakes）的话，`nix build` 编译应用和命令行，`nix build .#cli` 只编译命令行，`nix run . -- file.pdf` 直接运行应用，`nix develop` 进入带工具链的 shell。它们要用 Rust 1.101，nixpkgs 里暂时还没有。

## 命令行

```sh
lanti lib init --gitignore                              # 把当前文件夹变成项目，PDF 和 EPUB 不进 git
lanti lib add arXiv:1706.03762v7 --collection transformers
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib   # DOI、PDF、文献文件
lanti lib list
lanti search @vaswani2017attention "scaled dot-product attention"
lanti annotate @vaswani2017attention --page 2 --quote "the Transformer, a model architecture" --by reviewer
lanti lib check                                         # 检查项目有没有问题
lanti lib bib -o references.bib
lanti lib style set ieee                                # 这个项目用 IEEE 的样式，合作者也一样
lanti lib cite --bibliography -o references.html
```

凡是需要 PDF 的命令，都可以用 `@引用键` 指一篇论文。加上 `--json` 输出便于程序读取的结果。全部命令见 `lanti --help`，包括处理文献库以外的 PDF 的命令。

命令随应用一起装，也跟着应用一起更新。在 macOS 上，首次使用的引导里或者“设置 › 通用”里可以打开它，它会在 `~/.local/bin` 里建一个链接。

给 Claude Code、Codex 等 agent 用的说明在 [`skills/lanti`](skills/lanti/SKILL.md)，是一个 skill，讲怎么用命令操作一个项目。应用也会一起装它，也可以运行 `lanti skill install`。

## 哪些内容会离开你的电脑

在应用里，识别、查书目信息、下载 PDF 和检查更新各有一个开关，在“设置 › 通用”的“联网”一节。自己敲的命令不受这些开关影响。

- **识别 PDF：** 前 5 页的文字、文件名和 PDF 自带的信息会发给 Zotero 的识别服务。带有 arXiv 戳的 PDF 直接按戳上的编号查，不会发送。
- **查书目信息：** DOI、arXiv 号或 ISBN 会发给 doi.org、arXiv 或图书馆目录；PDF 从查到的地址下载。
- **文字识别：** 什么都不发送，全部在本机进行。macOS 用系统自带的识别；Windows 和 Linux 上，第一次识别扫描件时，应用会从 Darkline 的服务器下载模型（31 MB）。
- **从浏览器入库：** 扩展把读到的内容交给同一台电脑上的兰亭。和兰亭一样，它会向 doi.org、arXiv 或图书馆目录查论文的信息。直接打开的 PDF 按上面的办法识别。
- **检查更新：** 正式发布的应用每天向 GitHub 查一次最新版本，有新版就下载。GitHub 能看到的和平常下载文件时一样，另外还有你在用的版本号。自己编译的版本不检查；设置环境变量 `READER_DISABLE_UPDATES=1` 会关掉所有检查。`lanti` 命令只在你运行 `lanti update` 时查。

不需要账号，不收集使用数据。

## 基于 Darkline

兰亭建立在 [Darkline](https://github.com/anomalyco/darkline) 之上。Darkline 是用 Rust 写的原生 PDF 阅读器，兰亭的阅读器大部分是它的代码。

官网在 [`site`](site)，都是普通文件，不用构建；`scripts/try.sh` 生成其中的在线试用页。设计文档在 [`docs`](docs)，大多是中文，改代码要守的规则在 [`AGENTS.md`](AGENTS.md)。报告问题或提交修改，见 [`CONTRIBUTING.md`](CONTRIBUTING.md)。

## 许可证和致谢

整个项目按 [GNU Affero 通用公共许可证第 3 版](LICENSE)或之后的版本（AGPL-3.0-or-later）发布。来自上游的代码仍可从上游按 [MIT](LICENSE-MIT) 或 [Apache 2.0](LICENSE-APACHE) 取得，两份许可证文本都保留在这里。[NOTICE](NOTICE) 写明了哪部分属于哪种。

兰亭能做出来，离不开许多开源项目。它们的作者把成果公开出来，谁都可以用，也可以在上面继续做。感谢所有这些作者，尤其是：

- [Darkline](https://github.com/anomalyco/darkline)：兰亭就建立在这个 PDF 阅读器之上。
- [Zotero](https://www.zotero.org) 和它的 [translator](https://github.com/zotero/translators) 的众多作者：查询书目信息、读写文献格式的代码移植自 Zotero，浏览器扩展由 [Zotero Connector](https://github.com/zotero/zotero-connectors) 修改而来。兰亭不是 Zotero 项目的产品，也未经其认可。
- [Citation Style Language 项目](https://citationstyles.org)和 [Zotero 中文社区](https://github.com/zotero-chinese/styles)：引文样式都是两边的志愿者写的。按样式排版的代码移植自 Frank Bennett 的 [citeproc-js](https://github.com/Juris-M/citeproc-js)。
- [Rune](https://github.com/anomalyco/rune)：在每个系统上绘制整个界面。
- [Hayro](https://github.com/LaurenzV/hayro) 和 [Vello](https://github.com/linebender/vello)：前者读取 PDF，后者把页面画出来。
- [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 和 [RTen](https://github.com/robertknight/rten)：识别扫描件里的文字。
- [Rust](https://github.com/rust-lang/rust)，以及兰亭用到的其他几百个库的作者。

[致谢开源项目](https://lanti.reify.ing/zh/docs/open-source/)这一页更详细地写了它们各自在兰亭里做什么。应用的“关于兰亭”里，“致谢”列出了每一个库；每次发布都带着它们的许可证全文。如果兰亭对你有用，也请考虑回馈这些项目。
