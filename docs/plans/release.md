# 第一版的发布

目标：先在 GitHub Releases 上发布 0.1.0-alpha.1，把整个流程走通，再发布 0.1.0。之后的版本应用自己更新。规则在[规格](../specs.md)第 13.4 节。

## 1. 更新器改用 GitHub

做完了，规则在规格里。清单由 `.github/release/release-manifest.sh` 生成：应用用的 `desktop.json`，命令行用的 `cli.json`。公钥 `.github/release/signing.pub` 已经换成我们自己的，私钥在所有者手里。

在 macOS 上用临时密钥和本机的服务器演练过：从 alpha.1 更新到 alpha.2；别人的密钥签的更新不下载。`lanti update` 也演练过（2026-12-23）：能换成新版；文件被改过、签名不对、程序的标识不对、发布比自己旧、放在应用包里的，都不换。没演练过的：点“重新启动以更新”，以及 Linux 和 Windows。

再演练时，用这两个环境变量启动应用：`READER_RELEASE_BASE_URL` 换掉仓库的网址（只收 https），`CURL_CA_BUNDLE` 指向本机服务器的证书。

## 2. 构建和发布的流程

2026-12-22 在 GitHub 上跑通了：CI 全过；只构建的发布流程五个平台都成功，约 36 分钟。签名和草稿那一步要等下面的密钥，还没在 GitHub 上跑过。macOS 的机器有时要排队很久，15 分钟没等到就被取消：重新运行那一个任务，或者用下面“在自己的 Mac 上构建”的办法。

**CI**（`.github/workflows/ci.yml`）：推到 `lanti` 和向它提 PR 时跑 guardrails、安装脚本的检查、三个系统上的 clippy，以及 Linux 和 Windows 上的测试。用 GitHub 给公开仓库的免费机器。

**官网**（`.github/workflows/site.yml`）在发布新版本时只做构建和检查。官网另行手动发布，见[规格 13.3](../specs.md#133-官网)。

**发布**（`.github/workflows/release.yml`）：在 Actions 页手动触发。

- 不勾 `draft`：只构建和校验，不用密钥，不发布任何东西。改了打包脚本后用它试。
- 勾上 `draft`：构建之后签名、生成清单，在 Releases 里留一份草稿。只能从 `lanti` 触发。
- 所有者看过草稿再公开：勾“Set as the latest release”，不勾“Set as a pre-release”。标签在公开时由 GitHub 建。
- 版本号取自两个应用的 `Cargo.toml`，要升版本就先提交。这个版本已经发布过时，流程一开始就停下。
- 序号就是这个工作流的运行次数，只增不减。工作流的文件不要改名，改名后运行次数会从 1 重新数。

**在自己的 Mac 上构建**（`scripts/release-on-this-mac.sh`，加 `--draft` 就留草稿）：GitHub 缺 Mac 时用（他们说 2027 年一二月缓解）。它开一台一次性的虚拟机，在里面注册一个只接一个任务的 runner，触发发布流程，macOS 构建完就删掉虚拟机。其他平台和签名仍在 GitHub 的机器上。仓库是公开的，所以平时没有 runner 在线，CI 也不用它；理由和限制写在脚本开头。

只用假的 `tart` 和 `gh` 走过各条路，还没真正跑过。第一次用之前：

- [x] 装 Tart：`brew install openai/tools/softnet openai/tools/tart`（两个都要写，Homebrew 只信任点名的），再给 Softnet 它要的权限（以 root 启动，才能过滤网络）。升级 Softnet 之后要重新给，脚本会说命令。
- [ ] 下载镜像：约 70 GB，在磁盘上最多占 140 GB。命令由脚本给出。
- [x] 在 GitHub 的 Actions 设置里，外部贡献者的 PR 全部要批准才跑（所有者 2026-12-23 改的）。
- [ ] 不加 `--draft` 跑一次，看构建和校验能不能在虚拟机里通过。
- [ ] 镜像里是 Xcode 26.5，GitHub 上是 26.6：对比两边构建的应用，窗口和图标看起来一样。

在本机试过的：macOS 的构建和校验；用占位文件、临时密钥和假的 `gh` 走一遍签名、清单和草稿；安装脚本的检查。

公开前用草稿里的 dmg 看一次：

- [ ] 从浏览器下载，点“仍要打开”之后，应用里带的 `lanti` 在终端里能不能运行。没放行时它会被系统终止，放行后的情况还没试过。

发布前所有者要在 GitHub 上做的：

- [x] 建一个 `release` 环境，只允许 `lanti` 分支使用。
- [x] 把私钥存进这个环境，名字是 `RELEASE_SIGNING_KEY`。

## 3. 签名

- **macOS：** alpha 版不公证。用户第一次打开要去系统设置里手动放行。应用自己下载的更新不会再被拦，但每次更新后，系统可能会重新问能不能访问“文稿”文件夹。所有者以后办 Apple 开发者账号（付费），再做 Developer ID 签名和公证，从上游的 `sign-macos.sh` 和 `macos-credentials.sh`（在 `darkline` 分支）改起。应用里有两处代码要签：应用自己和 `Contents/Helpers` 里的命令行。
- **Windows：** 第一版不签。发布后向 [SignPath](https://signpath.org/terms) 申请给开源项目的免费签名，要先确认带着的 `dxcompiler.dll` 符合它的条件。

## 4. 发布之前

- [ ] 有了安装包以后，改官网文档里还写着“正在准备”的地方：开始使用、常见问题，扩展上架后还有从浏览器保存。中英文都改，再运行 `scripts/site-docs.py`。
- [ ] 用真正的发布演练更新：发布 alpha.1，再发布 alpha.2，macOS 和 Linux 的应用、单独装的命令行各更新一遍。Windows 只能确认构建通过。
- [ ] 下载页换成核对过的链接后，手动发布官网。
- [ ] 所有者把 `site/pics/share-en.png` 传到 GitHub 仓库设置的 Social preview。
- [ ] 设置好 GitHub 上的模板：issue（已有报错和建议两张表，再看一遍）、PR（还没有）、Discussions 的分类和表单（还没有）。
- [ ] 问 Zotero 是否允许我们用它的识别服务。
- [ ] Windows 应用带着微软的 `dxcompiler.dll`，把它的许可证文本放进安装包。
- [ ] 用 `install.sh` 装的 Linux 版，自己更新时只换程序，不换旁边的许可证文本。
- [ ] README、下载页和更新说明里写明 Windows 没有测试过，macOS 第一次打开要手动放行。
