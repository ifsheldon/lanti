# 第一版的发布

目标：在 GitHub Releases 上发布 0.1.0，之后的版本应用自己更新。规则在[规格](../specs.md)第 13.4 节。

## 1. 更新器改用 GitHub

- [ ] 版本清单跟安装包一起发布，应用读 `https://github.com/ifsheldon/lanti/releases/latest/download/` 下的那一份。这个地址总是指向最新的正式版，不走有次数限制的 API。
  - 清单沿用上游的格式（`apps/desktop/src/updater/protocol.rs`）。里面的下载地址只能在同一个主机上，GitHub 满足这一条。
- [ ] 只有一个频道，不出开发版。设置里的频道选项去掉。
- [ ] 每小时检查改成每天一次。
- [ ] 换成我们自己的发布密钥。`.github/release/signing.pub` 现在是上游的公钥，**换掉之前不能发布**：应用会信任上游签的东西。私钥由所有者生成，存在 GitHub 的 `release` 环境里。
- [ ] 三个平台都先验证签过名的 `SHA256SUMS`。现在只有 Linux 这样做，macOS 靠 Apple 的签名，Windows 靠 Authenticode。
- [ ] macOS 再验证 Apple 的签名，团队号换成我们的。
- [ ] 文案和策略里的上游公司名换掉（Windows 的策略路径、出错的提示）。
- [ ] README 的“哪些东西会离开你的电脑”加上检查更新这一条，中英文一起改。

能自己更新的：放在可写位置的 macOS 应用、用 `install.sh` 装的 Linux 版、用安装程序装的 Windows 版。只读位置、deb、rpm、AppImage 和免安装版只给下载链接。

## 2. 构建和发布的流程

- [ ] CI 在 `lanti` 上跑 guardrails、clippy 和测试，用 GitHub 给公开仓库的免费机器。
- [ ] 发布手动触发，在 `lanti` 上跑：构建、校验、签名，先存成草稿，所有者看过再公开。上游的 `release.yml` 用的是它的付费机器、AWS 密钥和发布服务，换成我们自己的，能用的脚本留下。
- [ ] macOS 只构建 `aarch64-apple-darwin`，文件名里的 `universal` 改掉，`rust-toolchain.toml` 去掉 `x86_64-apple-darwin`。
- [ ] Linux 和 Windows 出 x64 和 arm64。
- [ ] `install.sh` 和 `install.ps1` 从 GitHub 下载。
- [ ] 补齐许可证文本，缺的几处见[计划](../plan.md)第 4 节。
- [ ] 上游剩下的工作流删掉，加进 `scripts/left-out.txt`。OCR 模型的发布流程一起删，模型仍从上游下载。

## 3. 签名

- **macOS：** 需要付费的 Apple 开发者账号（Developer ID 和公证）。所有者发布前再办。没有它，用户第一次打开要去系统设置里手动放行，更新后也可能要重新授权访问文件夹，那样第一版在 macOS 上就只提示下载，不自动安装。
- **Windows：** 第一版不签。发布后向 [SignPath](https://signpath.org/terms) 申请给开源项目的免费签名，要先确认带着的 `dxcompiler.dll` 符合它的条件。

## 4. 发布之前

- [ ] 演练更新：应用能用环境变量指到别的地址，从旧版更新到新版，macOS 和 Linux 各走一遍。Windows 只能确认构建通过。
- [ ] 官网部署好，域名解析好，下载页换成核对过的链接。
- [ ] README、下载页和更新说明里写明 Windows 没有测试过。
