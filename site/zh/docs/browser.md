# 从浏览器保存

在 Chrome、Edge、Safari 或 Firefox 里打开一篇论文的页面，点一下扩展，确认存到哪里，论文就进了文献库，PDF 也会一起下载。

## 安装扩展 {#install}

- **Chrome：** 从 [Chrome 应用商店](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip)安装。
- **Edge：** 从 [Microsoft Edge 加载项](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok)安装。
- **Safari：** macOS 版的兰亭里带着扩展。先打开一次兰亭，再到 Safari 设置的“扩展”里勾上它。需要 Safari 18.4 或更新。

Chrome 和 Edge 把新装的扩展收在工具栏的拼图图标里。在那里把它固定住，按钮就一直看得见。

**Firefox：** 扩展还没有上架，现在要从[源代码](https://github.com/ifsheldon/lanti/tree/lanti/extension)构建，需要 Node.js、`jq`、`rsync` 和 `rsvg-convert`：

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

构建好的扩展在 `target/extension/firefox` 里。打开 `about:debugging`，在“此 Firefox”里点“临时载入附加组件”，选这个文件夹里的 `manifest.json`。Firefox 重新启动后要再载入一次。

## 保存一篇论文 {#save}

1. 在论文的页面上点扩展的按钮。
2. 看一下读到的论文和要存到的集合，需要的话换一个集合，加上标签。
3. 点“保存”，或者直接按回车。

点“保存”之前什么都不会写。按 Esc 就取消。

在 Chrome 和 Edge 里，第一次点按钮时会先问你是否允许扩展读取你打开的网页。同意之前，它什么都不读。

默认存到你在兰亭里最后用过的项目和集合。兰亭没有打开时，扩展会问要不要打开它。

在 Firefox 里直接打开的 PDF，会另开一个小窗口来问这些。

## 一次存几篇 {#several}

在检索结果、期刊目录这样的页面上点按钮，会列出页面上的论文，勾选要存的就行。已经在文献库里的会标出来。

## 已经在库里的论文 {#duplicates}

扩展会说明，由你选：补上或替换 PDF、换成新的版本、两个都留、另存一条，或者保持原样。

## 普通网页 {#pages}

页面上读不出论文信息时，可以选“存为网页”，记下标题、网址和访问日期。兰亭不保存网页快照。

## 不打开窗口也能存 {#background}

在“设置 › 通用”里打开“常驻后台”。这样关掉兰亭的窗口以后，仍然可以从浏览器保存。它会在登录时启动，图标在菜单栏或系统托盘里，可以随时从那里退出。Linux 的桌面如果不显示托盘图标（比如没装扩展的 GNOME），关掉最后一个窗口后，兰亭仍会退出。

## 和 Zotero 的扩展一起用 {#with-zotero}

兰亭的扩展是在 Zotero 的扩展基础上做的，认得同样多的网站。两个扩展用的端口不同，可以同时装，互不影响。
