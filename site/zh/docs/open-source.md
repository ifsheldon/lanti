# 致谢开源项目

兰亭能做出来，离不开许多开源项目。它们的作者把成果公开出来，谁都可以用，也可以在上面继续做。这一页列出我们受益最多的项目，以及它们在兰亭里做什么。感谢每一位为它们写过代码、做过测试、翻译过文字、修过问题的人。

## Darkline {#darkline}

兰亭建立在 PDF 阅读器 [Darkline](https://github.com/anomalyco/darkline) 之上。显示页面、高亮、填表单、签名、识别扫描件里的文字，大部分都是它的功劳。我们在它外面加上了文献库，也一直在合并它的改进。感谢 Anomaly 和 Darkline 的每一位贡献者，做出这么好的阅读器，还把它送给了大家。

## Zotero {#zotero}

这么多年来，[Zotero](https://www.zotero.org) 一直在证明：文献管理软件可以是免费的、开放的、为研究者而做的。没有 Zotero，就没有兰亭：

- 查询书目信息、读写文献格式的代码，移植自 Zotero。
- 我们的浏览器扩展“兰亭连接器”，由 [Zotero Connector](https://github.com/zotero/zotero-connectors) 修改而来。
- 扩展认得几百个网站，靠的是 [Zotero 的 translator](https://github.com/zotero/translators)。许多作者写了它们，又在网站改版后一次次修好。
- 兰亭自己认不出的 PDF，会去问 Zotero 的识别服务。

感谢 Zotero 团队，也感谢每一位 translator 的作者。兰亭是独立的项目，不是 Zotero 团队的产品，也未经其认可。

## Rune {#rune}

你在应用里看到的一切，窗口、列表、文字、按钮和动画，都由 [Rune](https://github.com/anomalyco/rune) 绘制。有了它，一套代码就能做出 macOS、Windows 和 Linux 三个版本。Rune 也出自 Anomaly，所以要再谢他们一次。

## 兰亭里的更多项目 {#more}

| 项目 | 在兰亭里做什么 |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | 读取 PDF 文件，弄清每一页上有什么 |
| [Vello](https://github.com/linebender/vello) | 用显卡或处理器把页面画出来 |
| [Parley](https://github.com/linebender/parley)、[HarfRust](https://github.com/harfbuzz/harfrust) 和 [ICU4X](https://github.com/unicode-org/icu4x) | 查找字体，排好世界各地的文字 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 和 [RTen](https://github.com/robertknight/rten) | 识别扫描件文字的模型，以及运行模型的程序 |
| [Oxc](https://github.com/oxc-project/oxc) 和 [PsychoScript](https://github.com/anomalyco/psychoscript) | 运行 PDF 表单里的脚本 |
| [RustCrypto](https://github.com/RustCrypto) 和 [rustls](https://github.com/rustls/rustls) | 数字签名和安全连接 |
| [Citation Style Language](https://citationstyles.org)、[Zotero 中文社区](https://github.com/zotero-chinese/styles)和 [citeproc-js](https://github.com/Juris-M/citeproc-js) | 引文样式，以及按样式排版的代码（移植自 citeproc-js） |
| [SQLite](https://sqlite.org) | 导入时读取你的 Zotero 文献库，平时记住你读到了哪里 |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | 把中文转成拼音，用于搜索和引用键 |
| [Fluent](https://projectfluent.org) | 管理应用里 15 种语言的文字 |
| [Inter](https://rsms.me/inter/)、[思源黑体（Noto Sans CJK）](https://github.com/notofonts/noto-cjk)和 [Liberation](https://github.com/liberationfonts/liberation-fonts) | 这个网站和编辑 PDF 文字时用的字体 |

## 还有几百个 {#everyone}

兰亭用 [Rust](https://github.com/rust-lang/rust) 编写，还用到了几百个别的开源库，其中不少是一两个人用业余时间在维护。这里写不下所有的名字，应用里有：打开“关于兰亭”，点“致谢”。每个安装包里也都带着它们的许可证全文。

## 继续传下去 {#licence}

兰亭也是开源的，采用 [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE) 许可证。你可以使用它，阅读、修改它的代码，也可以分享给别人。分享修改过的版本时，要用同样的条件公开代码。

如果兰亭对你有用，这份感谢也属于这一页上的项目。它们大多欢迎大家报告问题、帮忙翻译、贡献代码或者捐款。
