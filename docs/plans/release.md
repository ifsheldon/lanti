# 第一版的发布

目标：先在 GitHub Releases 上发布 0.1.0-alpha.1，把整个流程走通，再发布 0.1.0。之后的版本应用自己更新。规则在[规格](../specs.md)第 13.4 节。

## 1. 更新器改用 GitHub

做完了，规则在规格里。清单由 `.github/release/release-manifest.sh` 生成。公钥 `.github/release/signing.pub` 已经换成我们自己的，私钥在所有者手里。

在 macOS 上用临时密钥和本机的服务器演练过：从 alpha.1 更新到 alpha.2；别人的密钥签的更新不下载。没演练过的：点“重新启动以更新”，以及 Linux 和 Windows。

再演练时，用这两个环境变量启动应用：`READER_RELEASE_BASE_URL` 换掉仓库的网址（只收 https），`CURL_CA_BUNDLE` 指向本机服务器的证书。

## 2. 构建和发布的流程

- [ ] CI 在 `lanti` 上跑 guardrails、clippy 和测试，用 GitHub 给公开仓库的免费机器。
- [ ] 发布手动触发，在 `lanti` 上跑：构建、校验、签名、生成清单，先存成草稿，所有者看过再公开。公开时标为 Latest，不标 Pre-release。上游的 `release.yml` 用的是它的付费机器、AWS 密钥和发布服务，换成我们自己的，能用的脚本留下。
- [ ] macOS 只构建 `aarch64-apple-darwin`，文件名里的 `universal` 改掉，`rust-toolchain.toml` 去掉 `x86_64-apple-darwin`。
- [ ] Linux 和 Windows 出 x64 和 arm64。
- [ ] `install.sh` 和 `install.ps1` 从 GitHub 下载。
- [ ] 补齐许可证文本，缺的几处见[计划](../plan.md)第 4 节。
- [ ] 私钥由所有者存进 GitHub 的 `release` 环境，名字是 `RELEASE_SIGNING_KEY`。
- [ ] 每次发布的序号要比以前的都大：构建时传 `READER_RELEASE_SEQUENCE`，生成清单时传同一个数 `RELEASE_SEQUENCE`。
- [ ] 上游剩下的工作流删掉，加进 `scripts/left-out.txt`。OCR 模型的发布流程一起删，模型仍从上游下载。

## 3. 签名

- **macOS：** alpha 版不公证。用户第一次打开要去系统设置里手动放行。应用自己下载的更新不会再被拦，但每次更新后，系统可能会重新问能不能访问“文稿”文件夹。所有者以后办 Apple 开发者账号（付费），再做 Developer ID 签名和公证。
- **Windows：** 第一版不签。发布后向 [SignPath](https://signpath.org/terms) 申请给开源项目的免费签名，要先确认带着的 `dxcompiler.dll` 符合它的条件。

## 4. 发布之前

- [ ] 重做首次使用的画面，见[计划](../plan.md)里的高优先级。
- [ ] 写好官网的文档，加上 `llms.txt`，也见那里。
- [ ] 用真正的发布演练更新：发布 alpha.1，再发布 alpha.2，macOS 和 Linux 各更新一遍。Windows 只能确认构建通过。
- [ ] 官网部署好，域名解析好，下载页换成核对过的链接。
- [ ] README、下载页和更新说明里写明 Windows 没有测试过，macOS 第一次打开要手动放行。
