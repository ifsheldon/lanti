# 兰亭浏览器采集计划

在浏览器里打开一篇论文，点一次工具栏图标，论文就进了兰亭当前的集合。
浮窗显示保存位置和引用键，PDF 单独显示进度。
用户可以直接关掉浮窗继续读，也可以改集合、贴标签或复制引用键。

这是实施提案，优先级见[总计划](../plan.md)第 4 节。
入库沿用[规格](../specs.md)第 2 至 4、7、11、12 节，界面沿用[视觉规范](../design/visual.md)和[交互规则](../design/interaction.md)。
每一步定下来的行为随实现写进规格。

## 分工

| 位置 | 负责什么 |
|---|---|
| 浏览器扩展 | 以 [`zotero-pins/`](../../zotero-pins) 里固定的 Zotero Connector 为底，盖上我们自己的文件构建出来，保留网站识别、抓取脚本、浏览器权限、附件获取和现有构建方式。保存浮窗沿用 React 和 CSS，批量选择沿用原生 DOM。抓取脚本只在浏览器里执行。 |
| 新增的 `crates/connector/`（包名 `lanti-connector`） | 用 Rust 接收本机 HTTP 请求，校验来源和输入，管理保存会话，把结果传回扩展。命令行和桌面端共用，不依赖界面。仓库里没有异步运行时，HTTP 服务用同步的小实现。 |
| [文献库](../../crates/library/src/ingest/mod.rs) | 把抓到的书目字段转成条目，查重、起引用键、写文件、补附件。 |
| [命令行](../../apps/cli/src/cmd/library/mod.rs)和[桌面端](../../apps/desktop/src/library/mod.rs) | 启停同一个服务，提供允许写入的项目和集合。桌面端在入库后刷新列表。 |

保持上游的构建方式，网站改版时就能单独跟进抓取修复。
兰亭只实现实际用到的 [Connector API v3](https://github.com/zotero/zotero-connectors/blob/5.0.219/src/common/connector.js) 请求，不依赖 Zotero 桌面端或账号。
先做论文详情页、独立的 PDF 页面和检索列表，暂不接入普通网页快照、EPUB 和写作插件。

下文按 5.0.219 写，`zotero-pins/` 固定的就是它。服务端要留意两处：`X-Metadata` 里的标题是 RFC 2047 编码，要解码；附件网址已经规范成 ASCII，照原样用。这一版起，Firefox 和 Safari 取附件时会带上 Cloudflare 的通行 Cookie，能多取到一些 PDF。

## 对标的上游

不 fork（所有者 2026-12-22）。`zotero-pins/` 用子模块记下我们对着 Zotero 的哪个提交做，里面的文件一个都不改。

| 子模块 | 固定在 | 用来做什么 |
|---|---|---|
| `zotero-pins/zotero-connectors` | 5.0.219 | 扩展本身，也是协议和行为的对照 |
| `zotero-pins/zotero` | 11.0（`05bb1422`，见下） | 桌面端。写服务端时对照它怎样应答扩展（`xpcom/server/server_connector.js`、`saveSession.js`），文献库的 PDF 识别也是照它写的（`xpcom/recognizeDocument.js`） |
| `zotero-pins/translators` | 2026-12-21 的 `3c096d46` | 755 个网站的抓取脚本，约 13 MB。扩展的仓库没有带 |

扩展自己还有五个子模块，由它的提交固定。上游是拿这一套一起测、一起发布的，构建扩展时就用这一套，我们不另外记。
新旧差得很多（2026-12-22 查的）：

| 扩展里的子模块 | 停在 | 之后又有 | 对我们的影响 |
|---|---|---|---|
| `translate` | 2026-10-22 | 1 个提交 | 没有，那个提交只更新它自己的子模块 |
| `zotero-google-docs-integration` | 2026-12-07 | 0 个 | 用不到，但上游的构建脚本要复制它 |
| `zotero` | 2025-12-04 | 到 10.0.10 有 927 个 | 构建时只取图标、各语言文字和一个 SingleFile 设置文件，旧的够用。应答扩展的代码已经不一样了，所以对照行为要看上面单独固定的那份 |
| `utilities` | 2024-08-08 | 28 个 | 小。条目类型的清单在这里，已经有 `preprint` 和 `dataset`。少的主要是 EDTF 日期、怪写法的日期和 DOI 的修正；兰亭收到之后自己还会清洗一遍 |
| `zotero-schema` | 2021-05-28 | 64 个 | **会丢字段**，见下。第 13 版（桌面端 11.0 是第 48 版） |

- 服务端收条目时，类型和字段以桌面端那份（`zotero-pins/zotero/resource/schema/global`）为准。
- `zotero-schema` 太旧是上游的一个 bug。扩展用它把 CSL JSON 转成条目，Zenodo 这类 InvenioRDM 网站和少数 DOI 注册机构走这条路。存 arXiv 不走。
  - 2026-12-22 用固定的代码试过：预印本、数据集、软件和标准都变成 `document`，版本号、标准号、预印本的 DOI、PMID 和会议名直接丢掉。在 Safari 里用扩展 5.0.216 也证实了：存 `ultraviolet.library.nyu.edu/records/p4gvb-msg85`，类型是数据集，版本号 `v1.0` 没了。
  - 上游知道要换，没有写明后果：[#390](https://github.com/zotero/zotero-connectors/issues/390)（2022 年）、[#427](https://github.com/zotero/zotero-connectors/issues/427)（2023 年），都还开着。
  - 修法：把 `zotero-schema` 和 `utilities` **一起**换成新的，试过上面几类都对。只换前者会报错，因为 `utilities` 里的字段清单也旧。
- Zenodo 的记录现在都存成期刊论文。Zenodo 把页面上的类型标签从 `<span>` 换成了 `<a>`，`InvenioRDM.js` 的 `detectWeb()` 只找 `span[aria-label="Resource type"]`，找不到就当成期刊论文（2026-12-22 查了 7 条记录，都是这样）。修法：选择器里去掉 `span`。
- 这两个 bug 只记在这里，我们不打补丁，等上游修（所有者 2026-12-22：都不是常遇到的）。已由所有者反映到 Zotero 论坛。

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
- 2026-12-22，桌面端从 10.0.10 到 11.0（2026-12-21 发布）。11.0 的标签还没推到 GitHub，固定的是 `11.0` 分支在发布当天的最后一个提交；标签出来以后核对一下。和我们有关的：
  - 扩展导入一段文献记录时（`/connector/import`），记录里的附件路径一律当网址处理，不是 http(s) 的不存。网页给的内容不能指着本机的文件让应用去拿。我们的服务端也要这样。
  - 存到哪里，在开始存的那一刻定下来：之后切换窗口或标签页，后来的更新仍然落在原来那里。我们现在也有几个窗口了，要照做。
  - PDF 识别的规则没有变。类型表的类型和字段没有变，只把 `originalDate` 算成日期。
  - 扩展（5.0.219）和抓取脚本（`3c096d46`，11.0 自带的也是这个提交）没有新的。
- 抓取脚本坏了，修好提给上游，再把固定的位置往前挪，不在这里改。

### 抓取脚本的许可

755 个脚本里，643 个写明 AGPL，36 个写明 GPL，1 个是 Apache 2.0（`Intellixir.js`），**75 个没写许可**（2026-12-22 数的）。兰亭的应用是 AGPL-3.0，写明的这几种都能一起分发。

- 没写的多是老脚本，比上游要求写许可更早。上游的检查只看改动过的脚本，缺许可也只是警告，所以 `ScienceDirect.js`、`Amazon.js` 今年改过，仍然没有。
- 上游的说法：
  - [许可页](https://www.zotero.org/support/licensing)写着，除非另有说明，Zotero 的源代码按 AGPL-3.0 发布。
  - 有人问过没写许可的脚本怎么算，协作者的回答是可以合理地当作同一许可，但说明自己不是律师（[#851](https://github.com/zotero/translators/issues/851)）。
  - Zotero 的负责人说过，他自己、Simon Kornblith 和当时开发 Zotero 的机构（CHNM）雇员写的都可以算 AGPL（[#951](https://github.com/zotero/translators/issues/951)）。
- 倾向：按 AGPL-3.0 一起分发，在随包的许可清单里把这 75 个单独列出，写明依据是上面的许可页。Zotero 自己的扩展也一直在分发它们。
- 剩下的风险：其中 40 个有别的作者署名，没有查到这些人表过态。有人提出异议就拿掉那一个。

## 顺序

先做服务端，后做自己的扩展，最后做 Safari。

- **服务端先对着未修改的官方扩展做通。** 官方扩展连哪个地址是一项可改的设置（`connector.url`），在 Firefox 或 Chrome 里把它指到兰亭的端口，第 1 至 3 步的请求就都能实测，不用先改扩展的代码。这只用于开发：官方扩展仍会从 Zotero 的服务器取脚本，连不上时仍会转存云端，这两件事在我们的扩展里去掉。
- **自己的扩展先出 Firefox 和 Chrome 版。** 上游的构建本来就出这两个，Linux 和 macOS 都能用，开发时不需要签名。
- **Safari 放在最后。** 正式使用时，Safari 的扩展要放在 macOS 应用里，用 Xcode 构建，由 Apple 开发者账号签名；未签名的扩展每次退出 Safari 后都要重新允许。开发时不用等这些：Safari 可以[临时加载一个扩展文件夹](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension)，不要 Xcode 和账号，24 小时后或退出 Safari 时失效。上游的构建现在也出 Safari 版（`build/safari`，要 Safari 18.4 以上），只差放它的应用外壳。原来的外壳仓库 [`safari-app-extension`](https://github.com/zotero/safari-app-extension) 用的是旧的扩展方式，已经归档，用不上；兰亭自己建外壳。

## 数据从哪里来

- **抓取脚本。** 按 [Zotero Translate 的集成说明](https://github.com/zotero/translate/blob/bea5b9afc1cc424f066c38e77a42ddbef152070f/README.md#L19-L24)，把 translators、脚本目录和 Zotero schema 随扩展打包。替换上游的[远程加载逻辑](https://github.com/zotero/zotero-connectors/blob/5.0.219/src/common/repo.js)，脚本随扩展更新。这里的 `repo.zotero.org/repo/metadata` 提供脚本信息。
  - 代价：网站改版后的修复只能随扩展发布到达，Zotero 是持续推送的。第一版接受这一点。
  - 以后可以由兰亭实现 `getTranslators` 和 `getTranslatorCode`：上游扩展本来就先问本机应用，再问远程服务器，脚本就能随兰亭更新。
- **书目信息。** 上述要求只管脚本和 schema 的分发。脚本仍可按各数据源的规则查询文献。网页已有完整题录时直接入库，只有标识符时复用[现有查询](../../crates/library/src/net/lookup/mod.rs)，例如从 doi.org、arXiv 取数。若要搜用户或群组已有的 Zotero 库，另按 [Web API](https://www.zotero.org/support/dev/web_api/v3/basics) 的访问权限接入，这条保存流程用不到它。
- **PDF 识别。** 网页已提供题录时，附上的 PDF 不再送去识别。直接导入没有题录的 PDF 仍按规格第 7 节处理，尊重联网开关和隐私提示。Zotero 团队曾[说明识别服务未公开](https://groups.google.com/g/zotero-dev/c/9AmwvQqBCBY/m/H57ukdE9AgAJ)，公开发布前仍要单独确认第三方使用条件。

## 挡住谁

本机的 HTTP 服务，任何打开着的网页都能向它发请求，所以要挡住网页。

- 只监听 `127.0.0.1`，用独立端口，避开 Zotero 默认的 `23119`。
- 检查 Host，只接受 `127.0.0.1` 和 `localhost`，防 DNS 重绑定。
- 请求必须带 `X-Zotero-Connector-API-Version` 头，正文必须是 JSON。网页跨域发这样的请求要先过浏览器的预检，服务不回任何 CORS 放行头，网页就发不出来。Origin 是 `http` 或 `https` 的请求一律拒绝。这是 Zotero 自己的做法。
- 上面几条挡不住别的浏览器扩展和本机程序。本机程序本来就能直接写项目文件夹，不在防的范围里。别的扩展暂时不防：不做配对，见“以后：配对”。
- 版本头和会话号只用来挡网页、关联同一次保存的请求，不当作身份。
- 只允许服务端列出的目标，写入时重新检查目录和符号链接。网页传来的路径、文件名和网址都不能触发本机文件读取或任意下载。

## 1. 先用命令行接收一篇论文

先在一个空项目里，从 [arXiv 1706.03762](https://arxiv.org/abs/1706.03762) 的摘要页保存书目，用未修改的官方扩展。

- [ ] 在 `crates/library/src/ingest/` 增加网页题录入口，复用[字段清洗](../../crates/ref-formats/src/item.rs)和 [BibTeX 转换](../../crates/ref-formats/src/export.rs)。网页题录由兰亭起键，避免沿用导入 `.bib` 时保留原键的策略。出版方的关键词进 `ref.bib`，用户标签进 `metadata.toml`。
- [ ] 在 `crates/connector/src/` 分开实现 HTTP 收发和会话管理。在 `apps/cli/src/cmd/library/mod.rs` 注册拟新增的 `lib connector`，支持现有的项目选择、`--dry-run` 和 `--json` 约定。试运行只报告拟写入的内容。
- [ ] 按“挡住谁”一节检查每个请求。
- [ ] 官方扩展会发而兰亭不做的请求（`delaySync`、`saveSnapshot`、`saveSingleFile` 等）明确回“不支持”，浮窗上能看出原因，不留一个转个不停的进度。

第一步用到的请求都在 `/connector/` 下。后续能力做完一项再启用一项。

| 请求 | 约定 |
|---|---|
| `POST ping` | 核对协议版本和服务身份，返回实际支持的偏好。关闭 `automaticSnapshots` 和 `reportActiveURL`，第二步才开 `downloadAssociatedFiles`。 |
| `POST getSelectedCollection` | 返回当前项目、集合及写入权限。只给目标编号和显示名，目录由本机解析。 |
| `POST saveItems` | 接收 `sessionID` 和 `items[]`。新条目落盘后才报成功。兰亭在响应中增加逐条结果，我们的扩展按 `item.id` 取得引用键和状态，供查重提示、复制引用键和后续上传使用。官方扩展会忽略多出来的字段。 |

**验收。** 在临时项目里运行 `lanti lib connector --project .`，用官方扩展保存一次，再用 `lanti lib list --json`、`lanti lib show <引用键> --json` 和 `lanti lib check` 检查作者、年份、标识符和项目文件。
同一篇再点一次只返回已有的引用键，不改已有文件。
从普通网页请求集合或写入条目都应被拒绝。
自动测试用录下来的请求过一遍服务端，不开浏览器，不联网。

## 2. 接上 PDF 和桌面端

- [ ] 在 `apps/desktop/src/library/` 接入同一服务。桌面端选中的可写项目和集合用于下一次保存，命令行使用指定项目。保存开始时固定目标，切换项目不能让后到的附件写进另一个项目。
- [ ] 接收[扩展上传](https://github.com/zotero/zotero-connectors/blob/5.0.219/src/common/itemSaver_background.js#L92-L118)的 `POST saveAttachment`。用 `sessionID` 和 `X-Metadata.parentItemID` 找到本次新建的条目。会话只在内存里保留，过期、父条目不明或条目身份变了就拒绝写入。
- [ ] 浏览器取得 PDF 后传字节，兰亭流式接收，按规格限制到 512 MiB。检查实际内容，复用 `lib add --to` 的补附件逻辑，写入主 PDF 和 `lock.toml`。只记录可公开复用的来源网址，临时签名链接、Cookie 和凭据不进项目或日志。
- [ ] 接收 `POST saveStandaloneAttachment`：用户停在一个 PDF 页面上（arXiv 的 PDF 页很常见）点保存。字节走现有的 `lib add` 流程：读 arXiv 的版本戳、识别、查题录、查重。
- [ ] 首次只接收一个主 PDF，`hasAttachmentResolvers` 返回 `false`。
- [ ] 在创建条目和写附件时分别处理重复请求。相同请求重试返回原结果，同一编号换了内容要报冲突。附件失败保留书目，重试只补附件，已有主 PDF 不覆盖。

**验收。** 停掉命令行服务，桌面端打开另一个空项目。在浏览器里保存同一篇论文，确认桌面列表里出现一行，能打开 `<引用键>.pdf`，`lib check` 校验通过。
在 arXiv 的 PDF 页上再保存一篇，确认题录和版本都对。
再分别试一次下载中途断开、下载期间切换项目、服务器返回登录页，检查条目归属、重试结果和临时文件清理。

## 3. 集合和标签

上游的浮窗已经有集合树和标签输入，数据来自 `getSelectedCollection` 的 `targets` 和 `tags`，改动经 `updateSession` 发回。服务端实现这两处，官方扩展的浮窗不改就能用。

- [ ] `getSelectedCollection` 给出当前项目里可写的集合树（编号、名字、层级、最近用过）和已有标签。
- [ ] 实现 `POST updateSession`，接收 `sessionID`、`target`、`tags`。换集合时移动整个条目，引用键不变。串行处理同一会话的移动和附件写入，用户改的标签与网站关键词分开保存。
- [ ] 已有条目不自动移动、不改标签、不追加附件。

**验收。** 在官方扩展的浮窗里换集合、加标签，用 `lib show` 核对位置和标签。
在 PDF 还没传完时移动条目，确认文件和锁文件都在新集合。

## 4. 自己的扩展

到这一步才有扩展的代码。`zotero-pins/` 不改，所以构建时先把上游的文件拷到构建目录，再盖上我们的。

- 整个换掉的（设置、取脚本的 `repo.js`、图标、名字）放完整的文件；只动几行的放补丁。
- 补丁打不上就停下报错。跟进上游时，冲突就只会出现在这几处。
- 我们的文件放在本仓库，和固定的提交一起走（所有者 2026-12-22）。它是 JavaScript，AGENTS.md 的“只用 Rust”里写了这个例外。

- [ ] 换成兰亭的名称、图标和端口，随包带上脚本、脚本目录和 schema，在空缓存、连不上脚本服务器的情况下验证。
- [ ] 移除[连接失败时转存云端的分支](https://github.com/zotero/zotero-connectors/blob/5.0.219/src/common/itemSaver.js#L93-L104)，停用 `delaySync` 和云端同步。目标服务身份不符、端口被占、权限被拒或兰亭未运行时，说明原因并允许重试，绝不改投其他库。
- [ ] 隐藏没接通的操作（快照、笔记等）。
- [ ] 浮窗的改动，倾向只做三件：
  - 显示和复制引用键。
  - 对已有条目显示“已在库中”，提供打开和复制引用键。遇到另一版 arXiv 论文时，按规格第 7.2 节让用户选择，未选择前保持原文件。
  - 按视觉规范使用亮暗两套颜色、靛蓝焦点环和状态文字。PDF 失败时明确显示“条目已保存，PDF 下载失败”，提供单独重试。
- [ ] 展开、输入或键盘焦点在浮窗内时暂停自动关闭：先看上游已经做到哪一步，缺的再补。

**验收。** 在没装 Zotero、没登录账号、连不上脚本服务器的 Firefox 和 Chrome 里完成单篇入库。
只用键盘换集合、加标签、复制引用键、关闭浮窗，确认桌面端和剪贴板里的键一致。
停掉服务再点一次，确认没有向 Zotero 云端发出保存请求。
让 Zotero 与兰亭同时运行，确认两边各自只收到发给自己的保存请求。

## 5. 批量选择

- [ ] 改[多选窗口](https://github.com/zotero/zotero-connectors/blob/5.0.219/src/common/itemSelector/itemSelector.js)，保留上游的选择回调。支持全选、取消和显示所选篇数。列表页有 DOI 或 arXiv 号时，可在当前项目批量查重，确认命中再标记“已在库中”。只有标题和链接时等抓取后再判断。
- [ ] 只抓取用户勾选的文献。按规格第 7.2 节在目标项目内逐条查重，标题近似只作提示。逐条显示新增、已有、另一版和失败，重试只处理失败项。
- [ ] 按父条目编号关联每个 PDF。批量调整集合和标签只作用于本次新建的条目。

**验收。** 从检索结果中选三篇，一篇已在库中，一篇能取到 PDF，一篇只能取到题录。
核对新增两条、旧条目未变、附件没有串到别的论文。取消选择时不写入任何文件。
再让其中一条入库失败，确认重试只处理这一条。

## 6. Safari，随 macOS 应用发布

- [ ] 按 [Apple 的打包方式](https://developer.apple.com/documentation/safariservices/packaging-a-web-extension-for-safari)建立自己的 Safari Web Extension 目标。用兰亭的名称、图标和独立标识，在 [`bundle-macos.sh`](../../scripts/bundle-macos.sh) 签名主应用前放入已签名的 `.appex`。
- [ ] 实测 Safari 的差别：访问 `127.0.0.1` 要用户单独授权；后台页的请求不带用户的 Cookie，上游为此另有取附件的办法；扩展请求带的来源信息。
- [ ] 随包列出 Connector、Translate、schema 和各脚本的版本及许可。按 [Connector 许可证](https://github.com/zotero/zotero-connectors/blob/5.0.219/COPYING)保留声明、标明修改及日期、提供对应源码和构建脚本，遵守[商标政策](https://www.zotero.org/support/terms/trademark)。
- [ ] 扩充随包脚本时连同依赖一起核对。每次跟进上游后，重新走一遍单篇、批量、权限拒绝和断线重试。自动检查沿用规格第 16 节的离线 CLI 关键路径，浏览器交互在实际应用里验收。

**验收。** 用全新的 Safari 用户配置启用扩展，在未安装 Zotero、未登录账号、无法连接脚本服务器的情况下完成单篇和批量入库。
再让 Zotero 与兰亭同时运行，确认两边各自只收到发给自己的保存请求。

## 7. 发布给用户

各家的要求是 2026-12-22 从官方文档查的，动工前再核对一遍。

| | 怎么装到用户那里 | 账号和费用 | 审核 |
|---|---|---|---|
| Chrome | Windows 和 macOS 上，普通用户只能从商店装。可以设成“不公开列出”，凭链接安装，审核一样 | 一次性注册费（官方页面没写数目），Google 账号必须开两步验证 | 多数几天，最长几周。新开发者、要访问所有网站、代码量大都会更慢，我们三样都占 |
| Edge | 自己的商店 | 免费，要 Microsoft 账号 | 最多 7 个工作日 |
| Firefox | 正式版只装 Mozilla 签过名的。可以上架，也可以只签名、放在自己的网站上，由 `update_url` 自动更新 | 要 Mozilla 账号。文档没提到收费 | 签名一般 24 小时内，之后随时可能人工复查 |
| Safari | 随 macOS 应用走。用 Developer ID 签名并公证，不必上 App Store | Apple 开发者账号，每年 99 美元，和签名应用是同一个 | 不上 App Store 就没有人工审核，只有自动公证 |

几家共同的要求：

- **扩展要自带全部代码。** Chrome 的 [Manifest V3 规则](https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements)和 Firefox 的[附加组件政策](https://extensionworkshop.com/documentation/publish/add-on-policies/)都不许从外面取代码来执行。脚本随扩展打包正好符合。以后若改成由兰亭提供脚本，先弄清楚从本机应用取算不算：Chrome 只写明沙盒页面和 iframe 不受这条限制，两家都没有提到本机应用。
- **名字要和 Zotero 明显不同**，不用它的商标和图标。
- **隐私说明。** 读取用户打开的网页，在 Chrome 看来就是处理用户数据，只在本机处理也算：要有隐私政策，在界面里说清楚并让用户同意。Firefox 从 2025-11-03 起，新扩展必须在 manifest 里写 `data_collection_permissions`。传给本机的兰亭算不算“传输数据”，文档没写，提交前要问。
- **能重现的构建。** 用了打包或压缩工具，就要把源码和构建步骤交给 Mozilla，他们构建出来的必须和提交的一模一样。

顺序，倾向：先 Firefox（只签名，放在自己的网站上），再 Chrome，Edge 用同一个包，Safari 随签名的应用。

- [ ] 写隐私政策，放到官网。
- [ ] 开 Mozilla、Chrome 和 Edge 的开发者账号，由所有者来做。
- [ ] 构建可重现：锁定依赖，同一个提交构建两次，结果相同。
- [ ] 准备商店的图标、截图、说明，以及每项权限的理由。

**验收。** 在一台没有开发环境的电脑上，按官网的说明装好扩展，存进一篇文献，再收到一次更新。

## 以后：配对

优先级低。

配对是让扩展和兰亭先互相确认一次，之后的请求带上约定的凭证，别的扩展就冒充不了。
现在不做：它只多防“另一个有本机访问权限的扩展”这一种情况，而这样的扩展能做的坏事本来就不止这一件。
要做的时候，Firefox 和 Safari 的扩展来源每次安装都不同，写不成白名单，所以凭证要由用户在兰亭里确认一次后发给扩展。

## 以后：机构代理

优先级低，上面几步做完再说。

扩展里记住的“代理”是学校图书馆那种改写网址的代理（EZproxy、OpenAthens），存的是两样东西：

- 一条改写规则：原网址的主机名怎样变成代理的主机名。
- 经这个代理访问过的站点列表。之后再访问这些站点，扩展自动转到代理的网址。

规则是扩展自己认出来的：Firefox 和 Chrome 里看响应头（`Server: EZproxy`），Safari 里看网址的样子。两样东西都存在扩展自己的设置里。
登录状态不在其中：那是浏览器里代理域名下的 Cookie。

所以命令行能拿到的只有规则，拿不到登录。
兰亭不读浏览器的 Cookie：那是凭据，按规格凭据不进项目和日志，读别的应用的 Cookie 库也超出了一个文献管理器该要的权限。
付费墙后面的 PDF，路只有一条：由浏览器下载后传给兰亭，也就是第 2 步。

规则本身对命令行仍有两处用处，都不需要登录：

- `lib add` 收到一个经代理的网址时，还原成原网址再识别，记进 `lock.toml` 的也是原网址。
- `lib fetch` 被付费墙挡住时，给出经代理的网址，用户在浏览器里打开，由扩展把 PDF 补到这个条目上。

未定的事：

- 规则怎样到兰亭：我们的扩展保存时顺带发过来，还是在设置里手写。
- 要不要让命令行请正在运行的扩展代为下载。这需要扩展一直连着本机服务，是一条反方向的通道，比上面两处复杂得多。
- 上游的抓取结果里网址是否已经还原成原网址，要先核对。
