# 发布：还没做的

怎么发布一版在 [`dev/release.md`](../dev/release.md)，规则在[规格 13.4](../specs/release.md)。

## 1. 要所有者做的

- [ ] **给 Windows 版签名。** 向 [SignPath](https://signpath.org/terms) 申请给开源项目的免费签名。没签的时候，安装时系统会警告。应用带着的 `dxcompiler.dll` 是微软在 GitHub 上发布的那一份，用的是 LLVM 的许可。
- [ ] **问 Zotero** 是否允许我们用它的识别服务。

## 2. 还没做的

- [ ] 扩展在 Chrome、Edge 和 Firefox 上架后，README、官网的“从浏览器保存”和 `llms.txt` 换成商店的链接。
- [ ] 在自己的 Linux 机器上编译 Windows 版和试用版的脚本（`scripts/build-on-this-linux.sh`）合进来。它写好了，在 Spark 的本地分支上；工作流和 Mac 的脚本已经会用它给出的标签。先要所有者同意给那台机器注册一次性的 runner。

## 3. 还没试过的

- [ ] x64：没有这样的机器。Windows 的安装包只在 GitHub 编译时自动装上、打开过，Linux 的窗口没有打开过。
- [ ] Windows 上开着 UAC 时安装。
- [ ] 换过的 `dxcompiler.dll`，在有显卡的 Windows 上看一眼。
- [ ] 自己的 Mac 上构建时，镜像里是 Xcode 26.5，GitHub 上是 26.6：对比两边构建的应用，窗口和图标看起来一样。
