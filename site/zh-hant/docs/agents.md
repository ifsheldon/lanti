# 和 AI agent 一起用

蘭亭附有 `lanti` 指令，Codex、Claude Code 這類 AI agent 可以用它找論文、讀論文、標重點。它們加的標注會馬上出現在你打開的論文上，並寫著它們的名字。

蘭亭本身不含 AI，也絕不會把你的論文傳給任何模型。AI agent 會不會把讀到的內容傳給服務供應商，要看你用的是哪一個。

## 準備 {#setup}

在「設定 › 一般」的「命令列和 AI agent」裡，可以安裝兩樣東西：

- **`lanti` 指令。** 在 macOS 上，可以在這裡安裝和移除。在 Linux 和 Windows 上，它會跟著 App 一起安裝。
- **給 AI agent 用的 skill。** 這是一份說明，告訴 AI agent 怎麼使用蘭亭。放在 `~/.claude/skills`（Claude Code）和 `~/.agents/skills`（Codex 和其他 agent）裡，會跟著 App 一起更新。

第一次打開蘭亭時也會問你要不要安裝。要用命令列安裝 skill，執行：

```sh
lanti skill install
```

如果你的 AI agent 不支援 skill，讓它執行 `lanti --help` 就好。

## 試試看 {#try}

在專案資料夾裡打開你的 AI agent，用平常說話的方式告訴它：

- 「把 arXiv 上的 1706.03762 加到 transformers 集合。」
- 「我有哪些 2020 年以後關於強化學習的論文？」
- 「讀 @vaswani2017attention，把談到訓練成本的地方標出來，並加上評論。」
- 「檢查 draft.tex 裡的每一處引用，論文裡真的是這麼說的嗎？」
- 「把我還沒讀的論文依主題分到集合裡。」
- 「把 draft.md 裡引用的論文排成一份 APA 的參考文獻表。」

## 標出一句話 {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "核心觀點" --by Claude
```

- `@` 後面是引用鍵。
- `--quote` 是論文裡的原文，蘭亭會自己找到位置。如果找不到，或者出現不只一次，就會回報錯誤，什麼都不寫入。
- `--page` 可以省略，省略時會搜尋整篇論文。
- `--by` 是 AI agent 的名字，方便你分辨哪些是它加的，哪些是你加的。
- `--kind` 也可以是 `underline`、`squiggly`、`strikeout` 或 `note`（需要 `--comment`），`--color` 可以改顏色。

列出一篇論文的所有標注：

```sh
lanti annotations @vaswani2017attention
```

列表裡每一條都有一個 ID，用它來修改或刪除：

```sh
lanti annotate edit @vaswani2017attention --id ID --text "支持第 3 節"
lanti annotate delete @vaswani2017attention --id ID
```

## 產生參考文獻表 {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

第一行指令把列出的論文排成參考文獻表，一篇都不寫就是整個專案的。沒有寫 `--style` 時用專案指定的樣式，專案沒有指定就用 APA。第二行依名稱找[樣式](/zh-hant/docs/styles/)。

## 直接讀寫檔案 {#files}

加標籤、移除標籤、替標籤改名，用 `lanti lib tag`；修改 `ref.bib` 裡的書目資訊，用 `lanti lib file edit`。寫筆記沒有專用的指令，AI agent 會直接編輯[專案資料夾](/zh-hant/docs/files/)裡的檔案，再執行 `lanti lib check`，確認一切正常。

## AI agent 弄不壞的 {#safety}

- `lanti` 指令絕不會改動論文的 PDF。編輯的結果會寫到副本，輸出的檔案也不能取代蘭亭放在論文旁邊的檔案。
- 會更動文獻庫的指令都可以加 `--dry-run`，只說明會發生什麼，不會真的執行。
- 把專案放進 Git，就能看到 AI agent 改過的每一處，也能退回去。
