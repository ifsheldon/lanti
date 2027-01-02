# 專案資料夾

專案就是一個普通的資料夾，裡面的檔案就是文獻庫本身，沒有藏在別處的資料庫。你可以用編輯器修改、用腳本處理，或者讓 AI agent 更動，蘭亭會馬上顯示結果。

## 長什麼樣子 {#layout}

```
my-research/
  lanti.toml                      標記這是專案，也存放專案的設定
  refs/                           論文都在這裡
    transformers/                 一個集合
      vaswani2017attention/       一篇論文，以引用鍵命名
        vaswani2017attention.pdf
        ref.bib                   書目資訊
        metadata.toml             標籤和加入時間
        lock.toml                 PDF 的來源和校驗碼
        annotation.jsonc          標注
        assets/                   筆記、投影片、影片
    course/week1/                 另一個集合
      vaswani2017attention/
        link.toml                 連結，指向上面那篇論文
```

你的文稿和程式碼也可以放在專案資料夾裡，蘭亭只管理 `refs/`。

## 每個檔案 {#each}

| 檔案 | 內容 | 可以自己改嗎？ |
|---|---|---|
| `lanti.toml` | 專案的名稱、引文樣式和其他設定 | 可以 |
| `KEY.pdf`、`KEY.epub` | 論文 | 最好不要，標注的位置會對不上 |
| `ref.bib` | 一個 BibTeX 條目 | 可以 |
| `metadata.toml` | 標籤和加入時間 | 可以 |
| `annotation.jsonc` | 標注 | 可以 |
| `KEY.pdf.ocr.json` | 從掃描檔辨識出來的文字 | 由蘭亭寫入 |
| `assets/` | 和論文有關的其他檔案 | 可以，想放什麼都行 |
| `lock.toml` | 每個 PDF 的下載網址和校驗碼 | 由蘭亭寫入 |
| `link.toml` | 指向另一個集合裡的條目 | 由蘭亭寫入 |

改完以後，檢查一下是不是都還讀得到：

```sh
lanti lib check
```

更改引用鍵要在 App 裡改，或者用 `lanti lib rename`，不要直接改資料夾的名稱，因為有好幾個檔案裡都寫著這個鍵。

## 專案的設定 {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

這是 `lanti.toml`。每一行都可以不寫，空的檔案也行。

- `name` 是專案在 App 裡的名稱，沒有寫就用資料夾的名稱。
- `refs` 是放論文的資料夾。
- `style` 是[引文樣式](/zh-hant/docs/styles/#project)。寫上以後，每個有這個專案的人排出來的引用都一樣。要用蘭亭沒有內建的樣式，把它的 `.csl` 檔案放在 `lanti.toml` 旁邊，這裡寫檔案名稱。
- `locale` 是引用用的語言，樣式自己沒有規定時才會看它。
- `related` 是[互相關聯的論文](/zh-hant/docs/library/#related)，一行一組。

你寫在裡面的註解會保留。

## 書目資訊 {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

一個檔案只有一個條目，它的鍵就是資料夾的名稱。中文和帶重音符號的字母直接寫就好。BibTeX 沒有對應類型的，例如電影、演講，寫成 `@misc`，實際是什麼寫在 `entrysubtype` 裡。

## 標籤 {#metadata}

```toml
tags = ["nlp", "要精讀"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` 可以不寫。列在裡面的 `assets/` 檔案，也會在 `lock.toml` 裡記下校驗碼。

## 標注 {#annotations}

每則標注各占一行，所以在 Git 裡看得出加了哪一則、改了哪一則。

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "核心觀點", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` 是標出的原文，`comment` 是對它的評論，`by` 是誰加的。
- `quads` 這類位置用的是 PDF 自己的座標。要加入標注，用 [`lanti annotate`](/zh-hant/docs/agents/#annotate) 比較簡單，它會幫你算好位置。
- 書上的標注不寫 `page` 和 `quads`，而是寫 `chapter` 和 `at`：在第幾章，是其中的第幾個字到第幾個字。
- 可以寫 `//` 註解，自成一行的會保留。

想看這些檔案的完整格式，可以執行指令，例如：

```sh
lanti schema annotation.jsonc
```

## 不在專案裡的 {#outside}

讀到第幾頁、讀過哪些、視窗和列表的版面，還有你的設定，都只存在這台電腦上，不在專案裡。就算這些不見了，論文和標注都還在。

| 系統 | 設定 | 其他 | 記錄檔 |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | 同一個資料夾 | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | 前一個資料夾裡的 `Logs` |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | 前一個資料夾裡的 `logs` |

想知道它們在你電腦上的位置，執行：

```sh
lanti paths
```

- **設定**在 `settings.toml` 裡。它列出每一項設定，附有預設值和說明，包括設定視窗裡沒有的幾項。改完以後，回到蘭亭的視窗就會生效。
- **記錄檔**保留最近 3 天的內容，可以在「設定 › 疑難排解」裡更改。
