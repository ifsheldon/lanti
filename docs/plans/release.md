# 第一版的发布

目标：在 GitHub Releases 上发布 0.1.0。alpha.1 和 alpha.2 只留过草稿，用来走通流程，不公开。之后的版本应用自己更新。规则在[规格](../specs/release.md)第 13.4 节。

## 1. 更新器改用 GitHub

做完了，规则在规格里。清单由 `.github/release/release-manifest.sh` 生成：应用用的 `desktop.json`，命令行用的 `cli.json`。公钥 `.github/release/signing.pub` 已经换成我们自己的，私钥在所有者手里。

在 macOS 上用临时密钥和本机的服务器演练过：从 alpha.1 更新到 alpha.2；别人的密钥签的更新不下载。`lanti update` 也演练过（2026-12-23）：能换成新版；文件被改过、签名不对、程序的标识不对、发布比自己旧、放在应用包里的，都不换。三个系统上都用真正的发布试过（第 4 节）。

再演练时，用这两个环境变量启动应用：`READER_RELEASE_BASE_URL` 换掉仓库的网址（只收 https），`CURL_CA_BUNDLE` 指向本机服务器的证书。

以后每一版在公开之前，拿草稿演练一遍：草稿里的文件已经用真的密钥签过，照 GitHub 的路径（`releases/latest/download/` 和 `releases/download/v<版本>/`）放在本机的服务器上，让上一版的应用和单独装的命令行都更新一次。0.1.1 没有这样做，公开以后才发现单独装的命令行更新不了（第 4 节）。

## 2. 构建和发布的流程

2026-12-23 在 GitHub 上整个跑通了：五个平台构建、macOS 签名和公证、检查，最后留下 0.1.0-alpha.1 的草稿，约 33 分钟。草稿里的校验和、签名和 macOS 版都核对过。GitHub 常缺 Apple 芯片的 Mac，15 分钟没等到就被取消：用下面“在自己的 Mac 上构建”的办法。

**CI**（`.github/workflows/ci.yml`）：推到 `lanti` 和向它提 PR 时跑 guardrails、安装脚本的检查、三个系统上的 clippy，以及 Linux 和 Windows 上的测试。用 GitHub 给公开仓库的免费机器。

**官网**（`.github/workflows/site.yml`）和**试用版**（`.github/workflows/trial.yml`）与应用的发布无关，各自手动运行，见[规格 13.3](../specs/website.md)。

**发布**（`.github/workflows/release.yml`）：在 Actions 页手动触发。

- 不勾 `draft`：只构建和校验，不用密钥，不发布任何东西。改了打包脚本后用它试。
- 勾上 `draft`：构建之后给 macOS 版签名和公证，再给全部文件签名、生成清单，在 Releases 里留一份草稿。只能从 `lanti` 触发。
- 改草稿的说明，在网页上改。用接口改时要一起给出 `tag_name`，否则标签会变成 `untagged-…`，公开后下载链接就错了（2026-12-23 碰到过，改回来了）。
- 所有者看过草稿再公开：勾“Set as the latest release”，不勾“Set as a pre-release”。标签在公开时由 GitHub 建。
- 官网不跟着应用一起发布（[规格 13.3](../specs/website.md)）。公开以后，方便时把桌面应用 `Cargo.toml` 里的 `published` 改成新版本，运行 `scripts/site-docs.py`，再手动运行 Site 工作流；试用版也要更新的话，运行 Trial。README 的“现状”一行也写着版本号。
- 版本号取自两个应用的 `Cargo.toml`，要升版本就先提交。这个版本已经发布过时，流程一开始就停下。
- 序号就是这个工作流的运行次数，只增不减。工作流的文件不要改名，改名后运行次数会从 1 重新数。

**在自己的 Mac 上构建**（`scripts/release-on-this-mac.sh`，加 `--draft` 就留草稿）：GitHub 缺 Mac 时用（他们说 2027 年一二月缓解）。它开一台一次性的虚拟机，在里面注册一个只接一个任务的 runner，触发发布流程，macOS 构建完就删掉虚拟机；留草稿时，签名和签完的检查另外各开一台。签名那台拿得到 Apple 的密钥，是 GitHub 发给它的，和发给 GitHub 自己的机器一样；它不运行构建出来的东西，签完就删。其他平台仍在 GitHub 的机器上，Windows 的编译可以交给下面的 Linux 机器。仓库是公开的，所以平时没有 runner 在线，CI 也不用它；理由和限制写在脚本开头。

2026-12-23 用它留下了第一份草稿，那次签名还在 GitHub 上：构建 8 分钟，签名 5 分钟，检查 8 分钟，虚拟机和 runner 都没有残留。虚拟机能上网，连不到这台 Mac 和路由器。换一台 Mac 用时：

- [x] 装 Tart：`brew install openai/tools/softnet openai/tools/tart`（两个都要写，Homebrew 只信任点名的），再给 Softnet 它要的权限（以 root 启动，才能过滤网络）。升级 Softnet 之后要重新给，脚本会说命令。
- [x] 下载镜像：约 70 GB，在磁盘上最多占 140 GB。命令由脚本给出。
- [x] 在 GitHub 的 Actions 设置里，外部贡献者的 PR 全部要批准才跑（所有者 2026-12-23 改的）。
- [x] 跑一次，构建和校验在虚拟机里通过。
- [x] 签名也在虚拟机里做：2026-12-24 做 alpha.2 的草稿时跑通了，一共 33 分钟。
- [ ] 镜像里是 Xcode 26.5，GitHub 上是 26.6：对比两边构建的应用，窗口和图标看起来一样。

**在自己的 Linux 机器上编译**（`scripts/build-on-this-linux.sh`，现在是 DGX Spark）：Windows 的两份和官网的试用版。做法和 Mac 那个脚本一样：每个任务开一个一次性的环境，只接这一个任务，做完就删；它连得到网上，连不到这台机器和它所在的网络，也拿不到任何密钥。

- `trial` 编试用版，在容器里；`release` 编 Windows 的 x64 和 arm64，在 ARM 版 Windows 的虚拟机里。都会自己触发对应的工作流。
- `windows` 只开好两台 Windows，写出它们的标签，交给 `release-on-this-mac.sh --windows`：GitHub 同时缺 Mac 时用。
- 只在这里编译。安装程序的打包、试装，x64 的第一次运行，都在 GitHub 的 Windows 上；签名和部署也留在 GitHub。
- 不用这台机器时，直接在 Actions 页触发，全部在 GitHub 上编。
- 理由：2026-12-28 量过，试用版在 GitHub 上要 22 到 40 分钟，在 Spark 上 8.7 分钟；Windows x64 整个任务在 GitHub 上要 31 到 49 分钟，几乎都是编译，在 Spark 上编译约 8 分钟。Windows 是整个发布里最慢的，决定要等多久。
- Linux 不搬：拆成应用、命令行、静态的命令行三份同时编，最慢的那份约 20 分钟，和其余的差不多。

在本机试过的：macOS 的构建和校验；用占位文件、临时密钥和假的 `gh` 走一遍签名、清单和草稿；安装脚本的检查。

公开前用草稿里的 dmg 看一次：

- [x] 从浏览器下载，双击能直接打开，不用去系统设置里放行（所有者 2026-12-27）。
- [ ] 应用里带的 `lanti` 和单独下载的命令行，在终端里都能运行。

发布前所有者要在 GitHub 上做的：

- [x] 建一个 `release` 环境，只允许 `lanti` 分支使用。
- [x] 把私钥存进这个环境，名字是 `RELEASE_SIGNING_KEY`。

## 3. 签名

**macOS：** 用 Developer ID 签名并公证，alpha 版就开始。所有者 2026-12-23 开了账号。脚本写好了（`.github/release/macos-credentials.sh`、`sign-macos.sh`），2026-12-23 在本机和 GitHub 上都走通了。所有者要做的：

- [x] 建 Developer ID Application 证书，只有账号的持有人能建。在 Xcode 的设置里打开账号，选团队，进“管理证书”，点加号。证书和私钥导出一份 `.p12` 备份：私钥丢了只能重新建，证书被撤销后，用它签过的应用就装不了、打不开了。Xcode 说只有账号持有人能建时，改在网站上建（Certificates 页，用这台 Mac 的钥匙串访问生成的请求）。
- [x] 在 App Store Connect 的“用户和访问 › 集成”里建一把**团队**的 API 密钥（个人的不能用来公证）。`.p8` 只能下载一次。记下密钥 ID 和 Issuer ID。
- [x] 在自己的 Mac 上运行 `xcrun notarytool store-credentials`，把这把密钥存进钥匙串。之后可以在本机先签名、公证一遍，不碰 GitHub。（存的名字是 `lanti`，2026-12-23 确认能用。）
- [x] 存进 GitHub 的 `release` 环境：密钥 `APPLE_SIGNING_CERTIFICATE`（没有密码的 `.p12`，转成 base64）和 `APPLE_NOTARY_KEY`（`.p8` 的内容），变量 `APPLE_NOTARY_KEY_ID` 和 `APPLE_NOTARY_ISSUER_ID`。

然后：

- [x] 把团队编号写进 `crates/release/src/cli/macos.rs` 的 `TEAM`。要赶在第一次发布之前：写了以后，更新只收我们签的；没写，签名那一步会停下。
- [x] 在本机签名、公证一遍（2026-12-23）：Apple 收了应用和 dmg，各一两分钟；带着“从浏览器下载”的标记，系统也放行，命令行能跑；更新器的条件满足。
- [x] 所有者在自己的 Mac 上装了签好的应用（2026-12-23）：第一次打开什么都没问，平常的功能正常，Safari 里有扩展。
- [x] 在 GitHub 上勾 `draft` 跑一次，签名、公证和校验都通过（2026-12-23）。

签名用 Apple 芯片的 Mac，GitHub 的或者自己的（第 2 节），不用 Intel 的：Apple 明年就弃用 Intel 了。

**Windows：** 第一版不签。发布后向 [SignPath](https://signpath.org/terms) 申请给开源项目的免费签名，带着的 `dxcompiler.dll` 用的是 LLVM 的许可（第 4 节）。

## 4. 发布之前

- [x] 用 0.1.0 重新跑一遍发布流程，做出要公开的草稿（2026-12-26，提交 `df389c0e`）。安装包又试了一遍：macOS 是所有者试的；Ubuntu 24.04、Fedora 45 和 Windows 11 都在 arm64 上，装上能用，也卸得掉。Windows x64 只在 GitHub 编译时自动装过，Linux x64 的窗口没有打开过；开着 UAC 时的安装也没试过。
- [x] 给 `.rpm` 签名：密钥是所有者 2026-12-24 建的，公钥在 `.github/release/rpm-signing.asc`，私钥在 `release` 环境的 `RPM_SIGNING_KEY` 里。脚本用临时密钥在 Ubuntu 24.04 上签、在 Fedora 45 上装过。真的密钥在 alpha.2 的草稿里用上了，导入公钥后 Fedora 45 验证通过；私钥要另外备份一份，换一把的话，导入过旧公钥的人都要重新导入。
- [x] 用 alpha.2 的草稿把安装包试一遍（2026-12-24）：macOS 上能打开、能读论文；Windows 11 ARM 和 Ubuntu 24.04 arm64 上装上能用，也卸得掉；`.deb`、`.rpm` 和 Alpine 上的命令行在容器里试的。没有 x64 的机器，Windows 的 x64 只在 ARM 上模拟运行过，Linux 的 x64 没有运行过。
- [x] README、官网的下载页、开始使用、常见问题和 `llms.txt` 写上安装包和 Safari 的扩展，中英文都有。
- [ ] 扩展在 Chrome 和 Firefox 上架后，README 和官网的“从浏览器保存”换成商店的链接。
- [x] 0.1.1 的草稿试装（2026-12-28，提交 `f8163830`）：Ubuntu 24.04、Fedora 45、Alpine 3.24 和 Windows 11，都在 arm64 上。新装和装在 0.1.0 上面都试了，在有显卡的窗口里用过，也卸得掉。x64 只有 GitHub 上的自动检查；macOS 只有自动的检查，没有人装过。
- [ ] 用真正的发布演练更新，从 0.1.0 到 0.1.1（2026-12-28，都在 arm64 上）：
  - [x] Linux 和 Windows 的应用：启动 10 秒后自己去查，45 到 80 秒后提示新版下载好了。点“重新启动以更新”，两个标签页都回来，前面的还是那一个；直接退出，下次打开就是新版（只试了 Linux）。
  - [x] Windows 上单独装的命令行，Linux 上和应用放在一起的命令行。
  - [ ] macOS 和 Linux 上单独装的命令行：**更新不了**，报“the archive holds LICENSE, not lanti alone”，旧的还在，照常能用。包里多放了许可证文本，更新器只收里面只有 `lanti` 的包。0.1.0 和 0.1.1 都这样，所以改的是包，从 0.1.2 起只放 `lanti`：改好的包在 macOS 上试过，能换上，Apple 的签名也验过。0.1.2 公开前再用真的草稿试一遍。在那以前，重新运行 `install-cli.sh` 就是最新版。
  - [x] macOS 26.6 的应用，在一次性的虚拟机里：启动后十几秒就下载好，签名和公证也验过了。点“重新启动以更新”，约一秒后两个标签页都回来；不点，注销后再登录就是新版。旧的那份都清掉了。照网站上的命令单独装 `lanti` 0.1.1 也成功。
  - Linux 上重新启动时，要等旧的进程从系统里消失才打开新的。启动它的程序如果从不回收已经结束的子进程，就会一直等下去；桌面和终端都会回收。
- [x] 下载页换成核对过的链接后，手动发布官网（2026-12-27，0.1.0 公开之后；每个文件和链接都在线上核对过）。
- [x] 所有者把 `site/pics/share-en.png` 传到 GitHub 仓库设置的 Social preview（2026-12-25 核对过）。
- [x] 所有者在 GitHub 的仓库设置里打开“Private vulnerability reporting”，`SECURITY.md` 让人从那里报安全问题（2026-12-23）。
- [x] 设置好 GitHub 上的模板：issue、PR、Discussions 的“提问”和“想法”（2026-12-25，在 `.github/` 里）。Discussions 用 GitHub 自带的分类。
- [ ] 问 Zotero 是否允许我们用它的识别服务。
- [x] Windows 应用带着微软的 `dxcompiler.dll`，它的许可证文本在 `THIRD-PARTY-NOTICES.txt` 里（2026-12-25）。
- [x] Windows 应用带的 `dxcompiler.dll` 换成微软在 GitHub 上发布的那一份（所有者 2026-12-25）。Windows SDK 里的那份条款是专有的，不许放到要求公开源码的许可下。版本和校验和写在 `scripts/fetch-dxc.sh` 里。
  - 发布包里也放着一份专有条款（`LICENSE-MS.txt`），但同一版本的发布说明（`docs/ReleaseNotes.md` 的 “Licenses”）写明，除 `d3d12shader.h` 以外的文件都用 LLVM 的许可。换版本时再看一遍那张表。
- [ ] 换过的 `dxcompiler.dll` 在有显卡的 Windows 上看一眼。
