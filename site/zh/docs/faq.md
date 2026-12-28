# 常见问题

## 有没有安装包？ {#download}

有，macOS、Windows 和 Linux 版都在[下载页](/zh/download/)。安装方法见[开始使用](/zh/docs/#install)。

## 要钱吗？ {#free}

不要。兰亭以 AGPL-3.0 许可开源，所有功能都免费。

## 论文没认出来怎么办？ {#not-recognised}

条目会标成“待补全”。最快的办法是找到这篇论文的 DOI，填进条目的 DOI 一栏，再点“重试”。arXiv 上的论文，把它的网址填进“网址”一栏。也可以在详细信息里自己填。

## 标注显示“未定位”是什么意思？ {#unlocated}

换了 PDF 以后，兰亭会按标出的原文重新找位置。原文不在了，或者有好几处一样的，它不会乱猜，就标成“未定位”。这样的标注不会画在页面上，但是还在标注的列表里。

## 显示附件不在这台电脑上？ {#missing}

书目信息和标注同步过来了，PDF 没有，通常是因为 PDF 没放进 Git。从网上下载的，运行 `lanti lib fetch` 取回来。自己拖进来的，要从原来的电脑复制。

## 能直接在文件管理器里移动或改名吗？ {#move}

把论文的文件夹移到另一个集合里可以，但是指向它的链接会断。改引用键不要直接改文件夹的名字，在应用里改。最稳妥的办法是都在应用里做，或者用 `lanti lib move` 和 `lanti lib rename`。

## 可以搜索论文的正文吗？ {#full-text}

文献库的搜索框只查书目信息。打开一篇论文，可以在这一篇里查找。要在很多论文里找，在项目文件夹里运行 `lanti grep "词" "refs/**/*.pdf"`。

## 能在 Word 里引用吗？ {#word}

能，拷贝过去就行：选中论文，按你要的样式拷贝引用或参考文献表，贴进 Word。没有 Word、LibreOffice 和 Google Docs 的插件，所以贴进去以后不会自动更新。做法见[引文样式](/zh/docs/styles/#bibliography)。LaTeX、Typst 和 Markdown 的用法见[引用](/zh/docs/cite/#write)。

## 有手机版吗？ {#mobile}

没有。文献库是普通文件夹，在手机上可以用别的应用打开同步盘里的 PDF，不过看不到标注，除非先[导出一份带标注的 PDF](/zh/docs/read/#exchange)。

## 可以和 Zotero 同时用吗？ {#with-zotero}

可以。从 Zotero 导入不会改 Zotero 里的任何东西，两个应用和两个浏览器扩展也互不影响。但是两边不会自动同步。

## 以后不想用了，东西怎么带走？ {#leave}

不用导出，论文和书目信息本来就是你文件夹里的 PDF 和 BibTeX。要给别的文献管理软件用，导出一个 `.bib`。

## 在哪里报告问题？ {#report}

在 [GitHub 上](https://github.com/ifsheldon/lanti/issues)。日志里往往能看出哪里出了错，“设置 › 故障排除”里写着文件在哪里。里面可能有文件名，发出去之前先看一眼。日志只留最近 3 天，也在那里改。
