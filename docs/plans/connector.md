# 浏览器采集：剩下的事

服务、桌面端、Chrome、Firefox 和 Safari 的扩展都做完了，行为写在[规格](../specs/browser.md) 7.5。
这里留着：对标的上游怎么跟，没试过的，发布，以及更靠后的两件事。

## 对标的上游

不 fork（所有者 2026-12-22）。`zotero-pins/` 用子模块记下我们对着 Zotero 的哪个提交做，里面的文件一个都不改。

| 子模块 | 固定在 | 用来做什么 |
|---|---|---|
| `zotero-pins/zotero-connectors` | 5.0.219 | 扩展本身，也是协议和行为的对照 |
| `zotero-pins/zotero` | 11.0（`05bb1422`） | 桌面端。写服务端时对照它怎样应答扩展（`xpcom/server/server_connector.js`、`saveSession.js`），文献库的 PDF 识别也是照它写的（`xpcom/recognizeDocument.js`） |
| `zotero-pins/translators` | 2026-12-25 的 `7c0e2633` | 756 个网站的抓取脚本，约 13 MB。扩展的仓库没有带 |

扩展自己还有五个子模块，由它的提交固定。上游是拿这一套一起测、一起发布的。构建我们的扩展时，`translate`、`utilities`、`zotero-schema` 用这一套；`zotero` 用上面单独固定的 11.0；`zotero-google-docs-integration` 用一个空的代替。
新旧差得很多（2026-12-22 查的）：

| 扩展里的子模块 | 停在 | 之后又有 | 对我们的影响 |
|---|---|---|---|
| `translate` | 2026-10-22 | 1 个提交 | 没有，那个提交只更新它自己的子模块 |
| `zotero-google-docs-integration` | 2026-12-07 | 0 个 | 没有，构建时用一个空的代替 |
| `zotero` | 2025-12-04 | 到 10.0.10 有 927 个 | 没有，图标和各语言文字也取自上面单独固定的那份。应答扩展的代码已经不一样了，对照行为要看那份 |
| `utilities` | 2024-08-08 | 28 个 | 小。条目类型的清单在这里，已经有 `preprint` 和 `dataset`。少的主要是 EDTF 日期、怪写法的日期和 DOI 的修正；兰亭收到之后自己还会清洗一遍 |
| `zotero-schema` | 2021-05-28 | 64 个 | **会丢字段**，见下。第 13 版（桌面端 11.0 是第 48 版） |

- 服务端收条目时，类型和字段以桌面端那份（`zotero-pins/zotero/resource/schema/global`）为准。
- `zotero-schema` 太旧是上游的一个 bug。扩展用它把 CSL JSON 转成条目，Zenodo 这类 InvenioRDM 网站和少数 DOI 注册机构走这条路。存 arXiv 不走。
  - 2026-12-22 用固定的代码试过：预印本、数据集、软件和标准都变成 `document`，版本号、标准号、预印本的 DOI、PMID 和会议名直接丢掉。在 Safari 里用扩展 5.0.216 也证实了：存 `ultraviolet.library.nyu.edu/records/p4gvb-msg85`，类型是数据集，版本号 `v1.0` 没了。
  - 上游知道要换，没有写明后果：[#390](https://github.com/zotero/zotero-connectors/issues/390)（2022 年，2026-12-22 关了）、[#427](https://github.com/zotero/zotero-connectors/issues/427)（2023 年，还开着）。
  - 上游 2026-12-22 修了，已经进了扩展的测试版。等下一个正式版出来，把固定的位置挪过去，再按上面几类试一遍。
  - 视频的作者受同一个旧表影响：旧表里视频的第一种角色是导演，扩展就把作者当导演交来；第 48 版里第一种是创作者，导演没有对应的 BibTeX 字段。兰亭收的时候把没有创作者的视频的导演当创作者（2026-12-26，用 Zenodo 的视频试过），上游换了新表也不用拿掉。
  - 我们试过的修法：把 `zotero-schema` 和 `utilities` **一起**换成新的，试过上面几类都对。只换前者会报错，因为 `utilities` 里的字段清单也旧。
- Zenodo 的记录曾经都存成期刊论文：Zenodo 把页面上的类型标签从 `<span>` 换成了 `<a>`，抓取脚本找不到。上游 2026-12-22 修好了，固定的位置 2026-12-26 挪了过去，用真的扩展各存了一条：数据集、软件、预印本、期刊论文、报告、学位论文、演示、视频，类型都对。版本号还是丢，那是上一条的缘故。
  - Zenodo 把文件的预览嵌在页面里，文件大的时候，页面要十几秒甚至更久才算加载完。扩展等页面加载完才认，这之前按钮上写的是“网页”，点了就存成网页记录。上游也是这样，没有去改。
- 类型表和 Zenodo 这两个 bug 只记在这里，我们不打补丁，等上游修（所有者 2026-12-22：都不是常遇到的）。已由所有者反映到 Zotero 论坛：[类型表](https://forums.zotero.org/discussion/135297)和 [Zenodo](https://forums.zotero.org/discussion/135296) 都修好了。

平时克隆本仓库不会取这些（设了 `update = none`），构建应用也用不到。要用时：

```bash
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
```

```bash
git -C zotero-pins/zotero-connectors submodule update --init --depth 1 src/translate src/utilities src/zotero-schema
```

```bash
git -C zotero-pins/zotero submodule update --init --depth 1 resource/schema/global
```

跟进上游：

- 在子模块里检出新的版本，看完两个版本之间的差别，再提交新的位置。提交说明里写从哪个版本到哪个版本、和我们有关的改动。
- 扩展和桌面端都只跟发布的版本，不跟 `main`。两个各跟各的，不要求同一天发布。
- 2026-12-22，桌面端从 10.0.10 到 11.0（2026-12-21 发布）。固定的提交就是标签 `11.0.0`（2026-12-26 核对过）。和我们有关的：
  - 扩展导入一段文献记录时（`/connector/import`），记录里的附件路径一律当网址处理，不是 http(s) 的不存。网页给的内容不能指着本机的文件让应用去拿。我们不收这个请求，扩展里也去掉了，不受影响。
  - 存到哪里，在开始存的那一刻定下来：之后切换窗口或标签页，后来的更新仍然落在原来那里。我们已经照做（规格 7.5）。
  - PDF 识别的规则没有变。类型表的类型和字段没有变，只把 `originalDate` 算成日期。
  - 扩展（5.0.219）和抓取脚本（`3c096d46`，11.0 自带的也是这个提交）没有新的。
- 2026-12-26，抓取脚本从 `3c096d46` 到 `7c0e2633`，比桌面端 11.0 自带的新四个提交：InvenioRDM（Zenodo 的类型，见上）、LingBuzz、纽约公共图书馆，新加了 DergiPark。不等桌面端，因为扩展上架以后，改正要再过一次商店的审核才到用户手里。
- 抓取脚本坏了，修好提给上游，再把固定的位置往前挪，不在这里改。

### 抓取脚本的许可

756 个脚本里，644 个写明 AGPL，36 个写明 GPL，1 个是 Apache 2.0（`Intellixir.js`），**75 个没写许可**（2026-12-26 数的）。兰亭的应用是 AGPL-3.0，写明的这几种都能一起分发。

- 没写的多是老脚本，比上游要求写许可更早。上游的检查只看改动过的脚本，缺许可也只是警告，所以 `ScienceDirect.js`、`Amazon.js` 今年改过，仍然没有。
- 上游的说法：
  - [许可页](https://www.zotero.org/support/licensing)写着，除非另有说明，Zotero 的源代码按 AGPL-3.0 发布。
  - 有人问过没写许可的脚本怎么算，协作者的回答是可以合理地当作同一许可，但说明自己不是律师（[#851](https://github.com/zotero/translators/issues/851)）。
  - Zotero 的负责人说过，他自己、Simon Kornblith 和当时开发 Zotero 的机构（CHNM）雇员写的都可以算 AGPL（[#951](https://github.com/zotero/translators/issues/951)）。
- 做法：按 AGPL-3.0 一起分发，随包的 `translators/LICENSES.txt` 把没写许可的单独列出，写明依据是脚本仓库的 `COPYING`。Zotero 自己的扩展也一直在分发它们。
- 剩下的风险：其中 40 个有别的作者署名，没有查到这些人表过态。有人提出异议就拿掉那一个。

## 数据来源里还没定的

- **PDF 识别。** 网页已提供题录时，附上的 PDF 不再送去识别。直接导入没有题录的 PDF 仍按规格第 7 节处理，尊重识别 PDF 的开关和隐私提示。Zotero 团队曾[说明识别服务未公开](https://groups.google.com/g/zotero-dev/c/9AmwvQqBCBY/m/H57ukdE9AgAJ)，应用已经公开发布了，第三方能不能用还没有问（[发布计划](release.md)第 1 节）。
- **脚本的更新。** 现在随扩展发布。以后可以由兰亭实现 `getTranslators` 和 `getTranslatorCode`：上游扩展本来就先问本机应用，脚本就能随兰亭更新。我们的扩展去掉了这条路，要做时得装回来。先看“发布给用户”里商店的规则许不许。

## 试过和没试过的

2026-12-22 在隔离的 Chromium（Playwright 的 1255）里对着 arxiv.org 试过：单篇、单独的 PDF 页、普通网页、三种重复的选择、从检索结果选几篇（有已在库里的、有失败再单独重试的）、取消选择、PDF 没取到再重试、读不出信息再存为网页、应用没开着时等它起来、只用键盘换集合和加标签。全程没有请求发往 Zotero 的服务器。

### 要所有者测的

打了勾的，所有者 2026-12-22 在 macOS 上试过，没有发现问题。那时点了按钮就直接存；之后改成了先确认再存，所以第一条试的时候，顺带看看“已经有的”和“兰亭没开着”。

先构建应用和扩展。登录时启动只有打成 `.app` 才有，所以不直接 `cargo run`：

```bash
PROFILE=release scripts/bundle-macos.sh
```

```bash
extension/build.sh
```

先退出正在开着的兰亭，再打开 `target/release/Lanti.app`。它用的是平时的设置和文献库；想分开的话，先在里面新建一个项目，切过去再测。
在 Edge 或 Chrome 的扩展页打开开发者模式，加载解压缩的扩展，选 `target/extension/chrome`。

- [ ] **先确认再存。** 点按钮以后浮窗先问存到哪里：换个集合、加个标签再按“保存”，回兰亭核对；再试一次点“取消”，兰亭里什么都没有。检索结果页的勾选窗口里也能选集合和标签。
- [x] **存一篇。** 在一篇 arXiv 论文的摘要页点扩展按钮。确认之后浮窗显示引用键，兰亭的表格里出现这一行，PDF 随后能打开。
- [x] **已经有的。** 同一页再点一次。浮窗说已经在库里；“另存一条”多出一条带后缀的，“保持原样”什么都不变。给原来那条划一处高亮，再选“替换 PDF”，高亮应该还在原文上。
- [x] **一次存多篇。** 在 arXiv 的检索结果页点按钮，勾三篇，其中一篇已经在库里。已有的在选择窗口里有标记，没勾的不会进来。
- [x] **兰亭没开着。** 退出兰亭再点按钮，选“打开兰亭”。浏览器先问是否允许；允许之后不用再点扩展的按钮，浮窗自己问存到哪里。
- [x] **打开兰亭并显示。** 浮窗里点它，兰亭到前面来，选中的就是那一篇。
- [x] **出版方的网站。** 找一篇要经学校登录才能看的，登录后点按钮，看 PDF 取不取得到。取不到时条目应该还在，浮窗写明 PDF 没取到。
- [x] **常驻后台。** 在设置的“通用”里打开。关掉最后一个窗口，菜单栏里有图标，这时在浏览器里还能存。注销再登录，图标自己出现，不开窗口。从图标退出后，图标和进程都没了。测完不想留就关掉这个设置，登录项随之去掉。
- [ ] **和 Zotero 同时开着。** 两个扩展都装上，各点一次，各自只进自己的库。
- [ ] **浮窗和选择窗口好不好用。** 文字、位置、多久自动关闭，有不顺手的记下来。

### 还缺环境的

- [ ] Firefox：2026-12-24 在 Linux 的 Firefox 162 里走过两遍，存单篇、存多篇、重复、普通网页、PLOS、没开着时打开真的应用，都行。macOS 和 Windows 上的 Firefox 还没试。
- [x] Firefox 的 PDF 标签页：放不进浮窗，改成在小窗口里先选再存（规格 7.5）。2026-12-24 在 Linux 的 Firefox 162 里走过一遍，选集合和标签、取消、重复、失败后重来、换页、禁止脚本的网页都行。查出两处并改了，2026-12-25 复查通过（Wayland、X11，德语界面也试了）：打开兰亭时 Firefox 的确认框在小窗口里放不下；容器标签页的 PDF 用了平常标签页的 cookie 去取。复查时又发现，从隐私窗口开的小窗口关掉以后，论文的网址留在“最近关闭的窗口”里，也改了并复查通过。
- [ ] 第一次点按钮时的同意窗口、给读屏软件的文字：2026-12-25 在 Chrome 上试过，Edge 还没有；Firefox 没有同意窗口，确认它不出现。
- [ ] Windows：存一篇，从扩展打开应用。Linux 上在 Firefox 里试过了（见上）。
- [x] 常驻后台（规格 7.5）：2026-12-29 在 Ubuntu 24.04 的 GNOME（有和没有托盘扩展）和 Windows 11 arm64 上试过，引导、设置、托盘菜单和登录项都对。KDE、x64、真的锁屏和重新登录还没试。

## 用官方扩展试用

所有者 2026-12-22 定：可以写进文档，应用里不推荐，也不替用户改。
用户自己在官方扩展的“高级”里打开 Config Editor，改 `connector.url`。要写明三个缺点：

- 改了以后，这个扩展不再存进 Zotero 桌面端。
- 兰亭没开时，它会试着存到 Zotero 的云端。
- 论文已在库里时它没法让人选，只报告已有的引用键（规格 7.5）。

## Safari，随 macOS 应用发布

扩展放在 macOS 应用里（规格 7.5），由 `bundle-macos.sh` 装进去：设好 `SAFARI_EXTENSION` 就带上，发布时一定带上。2026-12-23 在本机确认过，系统能登记这个外壳，所有者在 Safari 里存过一篇。应用因此大了 11 MB（没压缩）。Apple 的打包工具只提醒有几项用不上，比如 `open_in_tab`、`webRequestBlocking`。

[Apple 写明](https://developer.apple.com/documentation/safariservices/distributing-your-safari-web-extension)不上 Mac App Store 也能发布，用 Developer ID 签名并公证，没有人工审核。账号 2026-12-23 开了，签名见[怎么发布一版](../dev/release.md)第 4 节。没有正式签名的，用户每次打开 Safari 都要在设置的“开发者”里重新勾“允许未签名的扩展”。只想试扩展时不用外壳：Safari 可以[临时加载一个扩展文件夹](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension)，24 小时后或退出 Safari 时失效。

- [ ] 把上面“要所有者测的”在 Safari 里走一遍：一次存多篇、已经有的、兰亭没开着、出版方的网站。
- [x] 用 Developer ID 签名的应用，确认 Safari 的设置里直接有兰亭的扩展，退出 Safari 再打开还在。（2026-12-23）
- [x] 从 arXiv 的摘要页存一篇，连得上 `127.0.0.1`。（2026-12-23）
- [ ] 实测 Safari 的差别：后台页的请求不带用户的 Cookie，上游为此另有取附件的办法，要在登录后才能看的网站上试。
- [x] Safari 的包带着和 Chrome、Firefox 一样的许可文件（`NOTICE`、`translators/LICENSES.txt`）。按 [Connector 许可证](https://github.com/zotero/zotero-connectors/blob/5.0.219/COPYING)保留声明、标明修改及日期、提供对应源码和构建脚本，遵守[商标政策](https://www.zotero.org/support/terms/trademark)。
- [ ] 每次跟进上游后，重新走一遍单篇、批量、权限拒绝和断线重试。自动检查沿用规格第 16 节的离线 CLI 关键路径，浏览器交互在实际应用里验收。

**验收。** 用全新的 Safari 用户配置启用扩展，在未安装 Zotero、未登录账号、无法连接脚本服务器的情况下完成单篇和批量入库。
再让 Zotero 与兰亭同时运行，确认两边各自只收到发给自己的保存请求。

## 发布给用户

各家的要求是 2026-12-22 从官方文档查的。

| | 怎么装到用户那里 | 账号和费用 | 审核 |
|---|---|---|---|
| Chrome | Windows 和 macOS 上，普通用户只能从商店装。可以设成“不公开列出”，凭链接安装，审核一样 | 一次性注册费（官方页面没写数目），Google 账号必须开两步验证 | 多数几天，最长几周。新开发者、要访问所有网站、代码量大都会更慢，我们三样都占 |
| Edge | 自己的商店 | 免费，要 Microsoft 账号 | 最多 7 个工作日 |
| Firefox | 正式版只装 Mozilla 签过名的。可以上架，也可以只签名、放在自己的网站上，由 `update_url` 自动更新 | 要 Mozilla 账号。文档没提到收费 | 签名一般 24 小时内，之后随时可能人工复查 |
| Safari | 随 macOS 应用走。用 Developer ID 签名并公证，不必上 App Store | Apple 开发者账号，每年 99 美元，和签名应用是同一个 | 不上 App Store 就没有人工审核，只有自动公证 |

几家共同的要求：

- **扩展要自带全部代码。** Chrome 的 [Manifest V3 规则](https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements)和 Firefox 的[附加组件政策](https://extensionworkshop.com/documentation/publish/add-on-policies/)都不许从外面取代码来执行。脚本随扩展打包正好符合。以后若改成由兰亭提供脚本，先弄清楚从本机应用取算不算：Chrome 只写明沙盒页面和 iframe 不受这条限制，两家都没有提到本机应用。
- **名字要和 Zotero 明显不同**，不用它的商标和图标。
- **隐私说明。** 读取用户打开的网页，在 Chrome 看来就是处理用户数据，只在本机处理也算：要有隐私政策，在界面里说清楚并让用户同意。Firefox 从 2025-11-03 起，新扩展必须在 manifest 里写 `data_collection_permissions`。Mozilla 的政策把交给浏览器以外的程序也算传输，没有给本机的程序开例外，所以照“传输”申报（规格 7.5）。
- **能重现的构建。** 用了打包或压缩工具，就要把源码和构建步骤交给 Mozilla，他们构建出来的必须和提交的一模一样。

三家商店都上架，2026-12-27 都送审了。Chrome 和 Edge 的已经公开，Firefox 的还在等审核。Safari 的随签名的应用。

提交之前（要填的内容在 [connector-stores.md](connector-stores.md)）：

- [x] Mozilla、Chrome 和 Edge 的开发者账号，由所有者来开（2026-12-24）。
- [x] 先公开发布应用、更新官网（2026-12-27）。没有应用，审核员试不了扩展；隐私页的新文字也要在官网上。

提交：

- [x] Chrome，0.1.0，2026-12-27 送审，2026-12-28 公开：`https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip`。
- [ ] Firefox，0.1.0，2026-12-27 送审，只有桌面版，还在等审核，通过后自动公开。网址会是 `https://addons.mozilla.org/firefox/addon/lanti-connector/`。自动检查 0 个错误、36 个警告，都是已知的：`unsafe-eval`、`innerHTML`，和安卓上没有的接口。送审前改了网站脚本的打包写法（`extension/prepare.mjs`），改完在 Chromium 里存过几篇，没有再在 Firefox 里跑。Chrome 送审的是改之前的包，行为一样，不用重交。
- [x] Edge，0.1.0，2026-12-27 送审，2026-12-29 之前公开：`https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok`，Store ID 是 `0RDCKDHFR54D`。它不收清单里写着、包里却没有的文件，所以从清单里去掉了上游的一个测试页，Chrome 和 Firefox 送审的包里还有那一行，不影响使用。

上架之后：

- [x] Windows 和 Linux 的引导里也问“常驻后台”（规格 10.1）。0.1.2 里还只有 macOS 问。
- [x] 官网“开始使用”的“第一次打开”第 5 步去掉了“在 macOS 上”（15 种语言），和 0.1.3 一起上线。
- [ ] Firefox 的公开以后，README 和官网的“从浏览器保存”（15 种语言）换成商店的链接，去掉自己构建的步骤。Chrome 和 Edge 的换好了。

**验收。** 在一台没有开发环境的电脑上，按官网的说明装好扩展，存进一篇文献，再收到一次更新。

## 以后：配对

优先级低。

配对是让扩展和兰亭先互相确认一次，之后的请求带上约定的凭证，别的扩展就冒充不了。
现在不做：它只多防“另一个有本机访问权限的扩展”这一种情况，而这样的扩展能做的坏事本来就不止这一件。
要做的时候，Firefox 和 Safari 的扩展来源每次安装都不同，写不成白名单，所以凭证要由用户在兰亭里确认一次后发给扩展。

## 以后：机构代理

优先级低，发布之后再说。

扩展里记住的“代理”是学校图书馆那种改写网址的代理（EZproxy、OpenAthens），存的是两样东西：

- 一条改写规则：原网址的主机名怎样变成代理的主机名。
- 经这个代理访问过的站点列表。之后再访问这些站点，扩展自动转到代理的网址。

规则是扩展自己认出来的：Firefox 和 Chrome 里看响应头（`Server: EZproxy`），Safari 里看网址的样子。两样东西都存在扩展自己的设置里。
登录状态不在其中：那是浏览器里代理域名下的 Cookie。

所以命令行能拿到的只有规则，拿不到登录。
兰亭不读浏览器的 Cookie：那是凭据，按规格凭据不进项目和日志，读别的应用的 Cookie 库也超出了一个文献管理器该要的权限。
付费墙后面的 PDF，路只有一条：由浏览器下载后传给兰亭，这已经做了（规格 7.5）。

规则本身对命令行仍有两处用处，都不需要登录：

- `lib add` 收到一个经代理的网址时，还原成原网址再识别，记进 `lock.toml` 的也是原网址。
- `lib fetch` 被付费墙挡住时，给出经代理的网址，用户在浏览器里打开，由扩展把 PDF 补到这个条目上。

未定的事：

- 规则怎样到兰亭：我们的扩展保存时顺带发过来，还是在设置里手写。
- 要不要让命令行请正在运行的扩展代为下载。这需要扩展一直连着本机服务，是一条反方向的通道，比上面两处复杂得多。
- 上游的抓取结果里网址是否已经还原成原网址，要先核对。
