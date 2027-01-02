# 怎么发布一版

规则和理由在[规格 13.4](../specs/release.md)，还没做的在[发布计划](../plans/release.md)。官网和试用版与应用分开发布，见[规格 13.3](../specs/website.md)。

## 1. 步骤

1. **写好说明。** `docs/releases/<版本>.md`，应用里的“新功能”和 GitHub 的发布页都用它。想在发布页上多说几句、配几张图，另写一份公告 `docs/releases/announcements/<版本>.md`。
2. **推送，等 CI 通过。** 版本号在两个应用的 `Cargo.toml` 里，两处一样。
3. **留一份草稿。** 在 Actions 页运行 Release，选 `lanti`，勾上 `draft`。Windows 的编译最慢，平时交给自己的 Linux 机器；GitHub 缺 Mac 时，macOS 那一份在自己的 Mac 上做（第 2 节）。
4. **试装。** 三个系统上，新装一遍，再装在上一版上面一遍。
5. **演练更新**（第 3 节）。上一版的应用和单独装的命令行，都用草稿更新一次。
6. **公开。** 勾“Set as the latest release”，不勾“Set as a pre-release”。标签在公开时由 GitHub 建。公开以后，让上一版的应用和单独装的命令行各从 GitHub 更新一次，再看一眼发布页的图和下载链接。
7. **官网和 README 跟上。** 把桌面应用 `Cargo.toml` 里的 `published` 改成新版本，运行 `scripts/site-docs.py`，改 README 两种语言的“现状”一行，推送以后手动运行 Site。应用的样子变了，先在 Linux 上重拍首页、README 和发布公告的截图（`scripts/site-pics.py`，公告要哪几张写在脚本里）。试用版也要更新的话，运行 Trial；`lanti` 上已经是下一个版本时，把 `of` 填成这个版本的标签（`v<版本>`），编出来的才和大家下载到的一样。`scripts/deploy-site.sh --check-pages` 向 GitHub 问一遍页面上的每个下载链接。
8. **升到下一版的版本号。** 要改的文件照上一次的提交（“Version 0.2.0”），`ref-formats` 和 `ref-styles` 的版本是它们自己的，不跟着升。

要知道的几件事：

- 不勾 `draft` 就只构建和校验，不用密钥，不发布任何东西。改了打包脚本后用它试。
- 这个版本已经发布过时，流程一开始就停下。
- 草稿的说明在网页上改。用接口改时要一起给出 `tag_name`，否则标签会变成 `untagged-…`，公开后下载链接就错了。
- 序号就是 Release 这个工作流的运行次数，只增不减。工作流的文件不要改名，改名后会从 1 重新数。

## 2. 在自己的机器上构建

仓库是公开的，所以平时没有自己的 runner 在线，CI 也不用它们。每个任务开一个一次性的环境，只接这一个任务，做完就删。它能上网，连不到这台机器和它所在的网络。理由和限制写在脚本开头。

**Mac**（`scripts/release-on-this-mac.sh`，加 `--draft` 就留草稿）：构建、签名、签完的检查各用一台虚拟机。签名那台拿得到 Apple 的密钥，是 GitHub 发给它的，和发给 GitHub 自己的机器一样；它不运行构建出来的东西。GitHub 上 15 分钟没等到 Mac 就会取消任务，那时用它。换一台 Mac 时：

- 装 Tart：`brew install openai/tools/softnet openai/tools/tart`（两个都要写，Homebrew 只信任点名的），再给 Softnet 它要的权限（以 root 启动，才能过滤网络）。升级 Softnet 之后要重新给，脚本会说命令。
- 下载镜像：约 70 GB，在磁盘上最多占 140 GB。命令由脚本给出。

**Linux，现在是 DGX Spark**（`scripts/build-on-this-linux.sh`）：编译 Windows 的两份和试用版，不碰密钥；打包、试装、签名和部署仍在 GitHub。

- `release --draft` 开始一次发布并留草稿，其中 Windows 在这台机器上编译。Mac 也用自己的时候，它这边运行 `windows`，把它给出的标签交给 Mac 的脚本（`--windows`）。`trial` 编译试用版，要编哪个标签用 `--of` 说。
- 第一次用之前先运行 `prepare`，以后每 80 天一次：它装一份 Windows，约 30 分钟，占 17.5 GB，每台机器都从这一份复制。那是微软的评估版，90 天后不能用。
- 理由：2026-12-28 量过，从克隆代码到编完，Windows 的两份一起编要 16 分钟，GitHub 上 x64 一份就要 31 到 49 分钟；试用版要 12 分 40 秒，GitHub 上 22 到 40 分钟。Windows 是整个发布里最慢的，决定要等多久。
- Linux 的包不搬：应用、命令行、静态的命令行在 GitHub 上同时编，最慢的约 20 分钟，和其余的差不多。

## 3. 演练更新

草稿里的文件已经用真的密钥签过。照 GitHub 的路径放在本机的服务器上：

- `releases/latest/download/`：`desktop.json` 和 `cli.json`；
- `releases/download/v<版本>/`：`SHA256SUMS`、`SHA256SUMS.sig` 和安装包。

启动上一版时用这几个环境变量：

- `READER_RELEASE_BASE_URL`：换掉仓库的网址，只收 https；
- `CURL_CA_BUNDLE`：本机服务器的证书；
- `RUNE_DIRS_ROOT`：一个临时文件夹，不碰真正的设置和文献库。

要看的：

- 应用启动 10 秒后自己去查，下载好了会提示。点“重新启动以更新”，标签页都回来；不点，退出后再打开也是新版。
- “新功能”是新版的，更新后的文件和安装包里的一样，签名还在。
- 单独装的命令行，`lanti update` 能换上。它只收里面只有 `lanti` 的包。
- 应用一天只查一次。要再试一遍，删掉状态文件夹里的 `update-checked`。
- Linux 上重新启动时，要等旧的进程从系统里消失才打开新的。启动它的程序如果从不回收已经结束的子进程，就会一直等下去；桌面和终端都会回收。

理由：0.1.1 没有这样演练，公开以后才发现单独装的命令行更新不了。

## 4. 密钥

私钥都在所有者手里，另外存在 GitHub 的 `release` 环境里，这个环境只允许 `lanti` 分支使用。

| 用途 | 在 `release` 环境里的名字 | 仓库里的公钥或编号 |
|---|---|---|
| 校验和的签名，更新时验证它 | `RELEASE_SIGNING_KEY` | `.github/release/signing.pub` |
| `.rpm` 的签名 | `RPM_SIGNING_KEY` | `.github/release/rpm-signing.asc` |
| Apple 的签名 | `APPLE_SIGNING_CERTIFICATE`（没有密码的 `.p12`，转成 base64） | 团队编号在 `crates/release/src/cli/macos.rs` |
| Apple 的公证 | `APPLE_NOTARY_KEY`（`.p8` 的内容），变量 `APPLE_NOTARY_KEY_ID` 和 `APPLE_NOTARY_ISSUER_ID` | |

- 证书的私钥丢了只能重新建。证书被撤销后，用它签过的应用就装不了、打不开了。
- Developer ID Application 证书只有账号的持有人能建。在 Xcode 的设置里打开账号，选团队，进“管理证书”，点加号；建不了时在网站上建（Certificates 页，用钥匙串访问生成的请求）。
- 公证要用**团队**的 API 密钥，在 App Store Connect 的“用户和访问 › 集成”里建，个人的不行。`.p8` 只能下载一次。
- `.rpm` 的密钥换一把的话，导入过旧公钥的人都要重新导入。
- 换密钥之前先在本机签一遍，不碰 GitHub：`xcrun notarytool store-credentials` 把公证的密钥存进钥匙串，脚本是 `.github/release/sign-macos.sh`。
