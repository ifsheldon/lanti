# 命令行

应用里管理文献库的功能，`lanti` 命令基本都能做，不用打开窗口。怎么安装见[和智能体一起用](/zh/docs/agents/#setup)；不装应用、只装命令，见[开始使用](/zh/docs/#cli-only)。

每个命令都有自己的说明，比如 `lanti lib add --help`。`lanti --help` 列出全部命令。

## 建一个项目 {#init}

```sh
cd my-research
lanti lib init --gitignore
```

之后在这个文件夹里运行命令，用的就是这个项目，和 Git 一样会往上层文件夹找。在别处可以用 `--project 文件夹` 指定，`--global` 表示你的主文献库。

## 文献库的命令 {#library}

| 命令 | 做什么 |
|---|---|
| `lanti lib add 编号或文件…` | 添加论文：PDF、EPUB、DOI、arXiv 号、ISBN、网址、文献文件 |
| `lanti lib list` | 列出论文，可以按集合、标签、作者、刊物、日期、阅读状态等筛选 |
| `lanti lib search 词…` | 按标题、作者、编者、年份、刊物、出版方、标签、引用键搜索 |
| `lanti lib show 键` | 一篇论文的全部信息 |
| `lanti lib shelf` | 阅读架：正在读的和还没读的 |
| `lanti lib bib` | 整个项目的 BibTeX，给了键就只有那几篇；要别的格式，加 `--to ris`、`csl-json` 或 `endnote-xml`；`--without abstract` 去掉一个字段 |
| `lanti lib fetch` | 下载不在这台电脑上的 PDF，并核对 |
| `lanti lib complete 键` | 再查一次待补全的条目 |
| `lanti lib rename 旧键 新键` | 改引用键 |
| `lanti lib move 键… --collection 集合` | 移到另一个集合或项目 |
| `lanti lib copy 键… --collection 集合` | 拷贝成另一个条目 |
| `lanti lib link 键… --collection 集合` | 在另一个集合里加链接 |
| `lanti lib unlink 键… --collection 集合` | 从一个集合里移出，不删除 |
| `lanti lib delete 键…` | 把文献或集合移到废纸篓 |
| `lanti lib tag add 标签 键…` | 给几篇一起加标签；`tag rename` 和 `tag remove` 改名和去掉 |
| `lanti lib relate 键 键…` | 让几篇互相关联；`unrelate` 解除 |
| `lanti lib merge 键 键…` | 合并同一篇的几份 |
| `lanti lib collection rename 集合 新名字` | 给集合改名，指向里面的链接跟着改 |
| `lanti lib relocate 键` | 换了 PDF 以后，重新找标注的位置 |
| `lanti lib export 键 --pdf -o 文件` | 导出带标注的 PDF |
| `lanti lib import zotero` | 从 Zotero 导入 |
| `lanti lib import folder 文件夹` | 把一个文件夹里的 PDF 和 EPUB 都复制进来，里面的文件夹变成集合 |
| `lanti lib connector` | 不打开应用，接收浏览器扩展存来的论文 |
| `lanti lib check` | 检查项目有没有问题 |

`lib search` 的几个词分开写，不用引号：`lanti lib search attention vaswani`。

引用键写成 `键` 或 `@键` 都行。

几个例子：

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## 文献文件 {#ref-files}

单独的 `.bib`、RIS 或别的文献文件，不需要项目。

| 命令 | 做什么 |
|---|---|
| `lanti lib file show 文件` | 看里面有什么 |
| `lanti lib file convert 文件 -o 输出.ris` | 写成 BibTeX、RIS、CSL JSON 或 EndNote XML，并说明丢了什么 |
| `lanti lib file rekey 文件.bib` | 按兰亭的惯例改引用键；加 `--dry-run` 只列出来 |
| `lanti lib file edit 文件.bib 引用键 --set year=2017` | 改一个字段，文件别处不动 |
| `lanti lib file duplicates 文件` | 找出重复的论文 |
| `lanti default-app` | PDF 和文献文件由哪个程序打开；`--set bib,ris` 设成兰亭（在 Windows 上会打开系统设置，由你来选） |

## 引用和参考文献表 {#cite}

把文献库里的论文按某种[引文样式](/zh/docs/styles/)排出来。

| 命令 | 做什么 |
|---|---|
| `lanti lib cite 键…` | 正文里的引用，比如 `(Vaswani et al., 2017)` |
| `lanti lib cite 键… --bibliography` | 这几篇的参考文献表；不写键就是整个项目的 |
| `lanti lib cite --collection 集合` | 一个集合的参考文献表 |
| `lanti lib style search 词…` | 按名字找样式；用 `--kind numeric`、`--field biology` 缩小范围 |
| `lanti lib style set 样式` | 定为项目的样式；`--locale` 指定语言，`--copy` 把样式文件也放进项目 |
| `lanti lib style unset` | 项目不再指定样式 |
| `lanti lib style list` | 你自己加的样式 |
| `lanti lib style add 文件` | 添加一个 `.csl` 文件，也可以给网址 |
| `lanti lib style remove ID` | 把自己加的样式移到废纸篓 |
| `lanti lib style check 文件` | 检查 `.csl` 文件，说出错在哪、在第几行 |

不写 `--style` 就用项目的样式，项目也没有定就用 APA。`--locale zh-CN` 指定语言。

只引用一篇时，`--locator "p. 5"` 写明在哪一页，`--prefix` 和 `--suffix` 在前后加字，`--suppress-author` 不写作者。

`-o` 写进文件，可以是 `.rtf`、`.html`、`.md` 或 `.txt`。不写文件时用 `--format` 选格式。有页码的文章不写网址，要写就加 `--urls`。

## 论文的内容 {#pdf}

需要 PDF 的命令，都可以用 `@引用键` 指文献库里的一篇论文，也可以给文件路径。

| 命令 | 做什么 |
|---|---|
| `lanti text @键 --pages 3-5` | 取出文字 |
| `lanti search @键 "词"` | 在一篇里查找 |
| `lanti grep "词" "refs/**/*.pdf"` | 在很多 PDF 的正文里查找 |
| `lanti outline @键` | 目录 |
| `lanti render @键 --pages 1 -o 图片.png` | 把页面画成图片 |
| `lanti annotate @键 --quote "原文"` | [标出一句话](/zh/docs/agents/#annotate) |
| `lanti annotations @键` | 列出标注 |
| `lanti annotate edit @键 --id ID --text "…"` | 改一条标注的备注，加 `--color` 改颜色 |
| `lanti annotate delete @键 --id ID` | 删除一条标注 |
| `lanti annotate export @键 -o 文件.xfdf` | 导出标注 |
| `lanti annotate import 文件 --to @键` | 导入标注 |
| `lanti takeoff @键 --csv 文件.csv` | 把测量结果写成表格 |
| `lanti ocr @键` | 识别扫描件。Linux 上，要先在应用里打开过一次扫描件，把模型下载好；Windows 上，这样做会识别得更准 |

另外还有几十个处理普通 PDF 的命令：合并、拆分、旋转、压缩、加密、签名、填表单、比较两个版本等，见 `lanti --help`。它们不会改文献库里的 PDF，也不会盖掉兰亭放在旁边的文件，要用 `-o` 写到别的文件。

## 设置和日志 {#paths}

`lanti paths` 列出设置文件、日志、项目列表各在哪里，以及当前文件夹属于哪个项目。加上名字就只输出那一个路径，方便在脚本里用：

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## 更新 {#update}

随应用一起装的命令，跟着应用更新。单独装的，用 `lanti update` 换成最新版；`lanti update --check` 只看有没有新版本。

## 写脚本 {#scripts}

- 加上 `--json`，输出就是 JSON。出错时（包括参数写错），标准错误里也是 JSON，带有错误代号，多半还有提示。
- 会改文献库的命令都可以加 `--dry-run`，只说会怎样，不真的改。
- `lanti schema lib-list` 给出 `lanti lib list` 的输出格式，别的命令也这样写，`lanti commands --json` 列出所有命令和选项，还有所有错误代号。
- `lanti batch` 从标准输入读很多个任务，同时执行。
- 命令不会停下来提问。

| 退出码 | 意思 |
|---|---|
| 0 | 成功 |
| 1 | 跑完了，但结果是“不行”：已经有这篇、认不出是哪篇、`grep` 或 `lib style search` 没找到、`lib cite` 没有可引用的条目、`lib check` 或 `lib style check` 查出错误，加了 `--strict` 的转换会丢内容，或者改名、移动、删除做完了，但有指向它的链接改不对 |
| 2 | 参数不对，或者找不到项目、条目或集合 |
| 3 | 读写文件失败，或者一直有别的程序在改这个项目 |
| 4 | 文件读不懂或损坏 |
| 5 | 需要密码 |
| 6 | 别的失败 |
| 7 | 扫描仪的问题 |
| 8 | 网络或对方服务的问题 |
