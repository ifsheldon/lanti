# 开始使用

兰亭帮你收集、阅读和引用论文。这一页带你装好它，加进第一篇论文，标出一句话，再把它引用到你的文章里。

## 安装 {#install}

在[下载页](/zh/download/)下载。

- **macOS：** 打开 `.dmg`，把兰亭拖进“应用程序”。需要 Apple 芯片的 Mac，macOS 13 或更新。
- **Windows：** 运行安装程序。它还没有签名，Windows 会弹出警告：点“更多信息”，再点“仍要运行”。装好以后，资源管理器会显示 PDF 的第一页，也能预览。
- **Linux：** 运行下面的命令。也可以下载安装包，用 `sudo apt install ./文件名.deb` 或 `sudo dnf install ./文件名.rpm` 安装。需要 Ubuntu 22.04、Debian 12、Fedora 35 或更新。

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

macOS 版、Windows 版和用这条命令装的，都会自动更新。用 Linux 安装包装的，有新版本时会告诉你，要自己下载。

Windows 版也可以在 PowerShell 里用一条命令装：

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

只想先看看样子，可以[在线试用](/try/)，不用安装。在线试用里有一篇小说和一篇论文，不能添加自己的论文，浏览器要支持 WebGPU。

## 只装命令行 {#cli-only}

应用里带着 `lanti` 命令。不需要应用的话，比如在服务器上，可以只装命令。

macOS 和 Linux，在终端里运行：

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Windows，在 PowerShell 里运行：

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

不需要管理员权限。Mac 要 Apple 芯片，Linux 什么发行版都行。以后运行 `lanti update` 更新。

在 macOS 和 Linux 上，命令装在 `~/.local/bin`。终端说找不到 `lanti` 的话，把这个文件夹加进 `PATH`。

## 自己编译 {#build}

先装好 Rust 的 [rustup](https://rustup.rs)，Linux 上还要装 `libxkbcommon-dev`。然后运行：

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

最后一行打开应用。命令是同一个文件夹里的 `lanti`。

## 第一次打开 {#first-launch}

兰亭会问你几件事，一路按回车就能完成，之后都能在设置里改：

1. **怎么称呼你。** 名字会写在你加的标注上，用来和智能体加的分开。可以不填。
2. **样子。** 语言、浅色或深色、主题色。
3. **文献库放在哪里。** 默认是“文稿”文件夹里的 `Lanti`。如果选的文件夹里已经有一个文献库，兰亭会直接用它。这里还会问要不要自动识别 PDF，识别时[前几页会发给 Zotero 的服务](/zh/docs/privacy/)。
4. **你的 Zotero 文献库。** 这台电脑上有的话，可以现在就[复制到兰亭](/zh/docs/zotero/)，也可以跳过，之后从“文件”菜单里导入。
5. **和系统接上。** 要不要用兰亭打开 PDF，要不要用它打开 `.bib` 和 `.ris` 文件，要不要装 `lanti` 命令和给智能体用的说明，在 macOS 上还有要不要常驻后台。

## 加进第一篇论文 {#first-paper}

下面几种办法都行：

- 把一个 PDF 拖进窗口。
- 复制一个 DOI、arXiv 号或论文网址，在文献库里粘贴。
- 点工具栏上的“添加…”，把编号或网址填进去。

标题、作者、年份这些信息会自动查好。从 arXiv 添加的论文会连 PDF 一起下载。

手边没有论文的话，空的文献库里有一个“用一篇示例论文试试”。

![文献库：左边是集合和标签，中间是论文列表，右边是选中论文的详细信息](/pics/zh-lib-light.webp)

## 读和标 {#read}

双击论文打开它。选中一句话，点工具栏上的“高亮”，这句话就标好了。标注马上存盘，不用按保存，PDF 本身不会改动。

关掉以后再打开，会回到上次读到的地方。正在读的论文都在[阅读架](/zh/docs/read/#shelf)上。

## 引用 {#cite}

回到文献库，选中论文，在右边的详细信息里点“拷贝 BibTeX”或“拷贝引用键”，贴进你的文章。用 Word 写的话，在论文上点右键，选“拷贝为 › 参考文献表”，贴出来就是排好的参考文献。要一次导出整个项目，用“文件 › 导出 BibTeX…”。更多办法见[引用](/zh/docs/cite/)和[引文样式](/zh/docs/styles/)。

## 接下来 {#next}

- 以前用 Zotero：[从 Zotero 搬过来](/zh/docs/zotero/)
- 想在浏览器里一点就存：[从浏览器保存](/zh/docs/browser/)
- 想让 Codex 或 Claude 帮忙：[和智能体一起用](/zh/docs/agents/)
- 想在几台电脑上用：[同步和备份](/zh/docs/sync/)
