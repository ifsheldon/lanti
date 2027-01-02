# 扩展上架：要填的内容

交给 Chrome、Edge 和 Firefox 商店的东西，照着填。要做的事和进度在 [connector.md](connector.md)。

## 要上传的文件

先把 `extension/version.txt` 加一并推送。在 GitHub 的 [Actions → Extension](https://github.com/ifsheldon/lanti/actions/workflows/extension.yml) 打开那次提交的运行，下载 `lanti-connector`（留 90 天，过期了手动再跑一次），解压后是三个包。校验和写在运行的页面上。

在本机也能构建，结果在 `target/extension/stores/`：

```sh
extension/build.sh
extension/build.sh pack
```

| 商店 | 上传 | 源码 |
|---|---|---|
| Chrome、Edge | `lanti-connector-<版本>-chrome.zip` | 不用交 |
| Firefox | `lanti-connector-<版本>-firefox.zip` | `lanti-connector-<版本>-source.zip`，里面的 `README.md` 写着怎么构建 |

截图 1280×800，中英文各两张：选存到哪里，和存好以后。用测试文献库在 arXiv 的一篇论文上截，不用真的文献库。

## 各家都要的

| 项 | English | 中文 |
|---|---|---|
| 名字 | Lanti Connector | 兰亭连接器 |
| 一句话说明 | 随包，15 种语言（`extension/strings/` 的 `extension_description`） | 同左 |
| 类别 | Chrome: Tools · Edge: Productivity · Firefox: Search Tools / Other | |
| 主页 | https://lanti.reify.ing/ | https://lanti.reify.ing/zh/ |
| 隐私政策 | https://lanti.reify.ing/docs/privacy/#extension | https://lanti.reify.ing/zh/docs/privacy/#extension |
| 支持 | https://github.com/ifsheldon/lanti/issues | 同左 |
| 许可 | AGPL-3.0-only | |

**详细说明，英文**

```text
Save the paper you are looking at to Lanti, the reference manager and PDF reader on your computer.

Click the button on a paper's page. Lanti Connector reads the title, authors, journal and DOI, fetches the PDF, and asks where to put them. On a page of search results, pick the ones you want and save them together.

• Works on publishers' sites, arXiv, PubMed, library catalogues and many more
• Tells you when a paper is already in your library, before anything is written
• Shows the citation key when it's done; click to copy it
• Can be used from the keyboard alone

You need the Lanti app, free for macOS, Windows and Linux: https://lanti.reify.ing/

What you save goes to Lanti on the same computer and nowhere else. No account, no statistics, no ads.

Lanti Connector is open source (AGPL-3.0) and is a modified version of the Zotero Connector. It is not made or endorsed by the Zotero project. Source: https://github.com/ifsheldon/lanti
```

**详细说明，中文**

```text
把你正在看的论文存到兰亭，你电脑上的文献管理器和 PDF 阅读器。

在论文页面上点一下按钮，兰亭连接器读出标题、作者、期刊和 DOI，取回 PDF，问你存到哪里。在检索结果页上，可以勾选几篇一起存。

• 支持出版社网站、arXiv、PubMed、图书馆目录等许多网站
• 论文已经在库里时先告诉你，不会直接写进去
• 存好后显示引用键，点一下就拷贝
• 全程可以只用键盘

需要先安装兰亭，免费，支持 macOS、Windows 和 Linux：https://lanti.reify.ing/zh/

存的内容只交给同一台电脑上的兰亭。没有账号，没有统计，没有广告。

兰亭连接器是开源软件（AGPL-3.0），由 Zotero Connector 修改而来，不是 Zotero 项目的产品，也未经其认可。源码：https://github.com/ifsheldon/lanti
```

**给审核员的说明**

```text
The extension needs the Lanti app running on the same computer.
1. Install Lanti from https://lanti.reify.ing/download/ and open it. Create a library when it asks.
2. Open https://arxiv.org/abs/1706.03762 and click the extension's button.
3. In Chrome and Edge, the first click opens a small window that says what the extension reads. Choose Agree; the save goes on by itself.
4. Choose Save in the panel at the top right. The paper and its PDF appear in Lanti.
No account or password is needed. The extension talks to the app at http://127.0.0.1:20353.
```

Chrome 只收 500 个字符，用这一份：

```text
Needs the Lanti app on the same computer; no account.
1. Install it from https://lanti.reify.ing/download/ and open it. Create a library when it asks.
2. Open https://arxiv.org/abs/1706.03762 and click the extension's button.
3. The first click opens a small window saying what the extension reads. Choose Agree; the save goes on by itself.
4. Choose Save in the panel at the top right. The paper and its PDF appear in Lanti.
The extension talks to the app at http://127.0.0.1:20353.
```

## Chrome：隐私那一页

**Single purpose**

```text
Save papers and their references from the page you are viewing to the Lanti app on the same computer.
```

**权限的理由**

| 权限 | 填 |
|---|---|
| tabs | To know which tab the button was clicked in, and its address and title, which become part of the saved reference. |
| contextMenus | Adds "Save to Lanti" and its choices to the button's right-click menu. |
| cookies | To read a paper's details and download its PDF or EPUB from the site the user is signed in to. Cookies go only to the site they belong to. They are not stored or sent elsewhere. |
| scripting | Runs the extension's own packaged scripts in the page being saved, to show the panel and to fetch PDFs and EPUBs that load only inside the page. |
| offscreen | Service workers have no DOM. The packaged site scripts that read a paper's details need one to parse pages. |
| webRequest | Reads response headers to tell when a tab shows a PDF and to recognise a library's proxy. |
| declarativeNetRequest | Sets the Referer, Cookie and similar headers on the extension's own requests for a PDF or EPUB, which some publishers require. |
| webNavigation | To check the page again for a paper when a frame loads or the address changes without a reload. |
| storage | Keeps the user's preferences and library proxy settings in the browser. |
| clipboardWrite（可选） | Asked for only when the user chooses to copy a link without the library's proxy. |
| 所有网站 | Papers are on thousands of publishers', universities' and libraries' sites, and their files often on other hosts, so no fixed list would do. Each page is checked inside the browser; nothing is handed to Lanti until the user clicks the button. 127.0.0.1 is the Lanti app itself. |

**Remote code**：No。755 个网站的抓取脚本都在包里，不从网上取代码。

**Data usage**：勾 Web history（存下来的那一页的网址和标题）和 Website content（论文信息，PDF 或 EPUB）。别的不勾。下面三条声明都勾，内容属实：不出售，不用于无关用途，不用于判断信用。

## Edge

隐私那一页和 Chrome 的一样填。不同的地方：

- 传包要等页面写着“verified”，中间刷新就断了，还会显示上一次的结果。
- 商品页每种语言各要一份说明和图标（300×300，从 `icon-1024.png` 缩），现在只有英文、中文和中文（中国），其余的先移除了。移除以后要再存一次商品页，“Publish”才能点。
- 搜索词：reference manager、citation manager、research papers、BibTeX、arXiv；文献管理、参考文献、论文、BibTeX、arXiv。
- 最后一步选 Yes，填“给审核员的说明”，再加上改自 Zotero Connector、源码的网址，和网站脚本都在包里、在沙盒页面里从文字运行。

## Firefox

- 顺序是上传安装包、填说明、交源码（选 Yes）。截图、图标、主页和中文说明在交完以后的“Manage Listing”里补；图标不会自己从包里读。
- 每次提交都要重新登录并做两步验证，由所有者来做。
- 隐私政策要贴全文：用[隐私页](https://lanti.reify.ing/docs/privacy/#extension)里浏览器扩展那一节，去掉说 Chrome 的句子，末尾附上网址。
- 只勾桌面版 Firefox，不勾 Android：手机上没有兰亭。
- 清单里写了收集 `browsingActivity` 和 `websiteContent`，安装时会给用户看。
  - 理由：Mozilla 把交给浏览器以外的程序也算传输，没有给同一台电脑上的程序开例外。写“不收集”有被拒的风险。
- 最低版本 140：从这一版起由 Firefox 自己显示这份说明，扩展不用另做同意的界面。

**Notes to reviewer**（接在上面“给审核员的说明”后面；那里的第 3 步说的是 Chrome 的同意窗口，去掉）

```text
This is a modified Zotero Connector 5.0.219. The source archive holds Zotero's unmodified sources (zotero-pins/) and our changes (extension/); README.md in it has the build steps. Building it gives the same files as the package.

'unsafe-eval' is in the content security policy because the site scripts in translators/ are run from text, as in the Zotero Connector. All of them are in the package. No code is downloaded.

browsingActivity and websiteContent are declared because the address and content of a page the user chooses to save are handed to the Lanti app on the same computer (127.0.0.1). Nothing is sent to us or to any other server.
```
