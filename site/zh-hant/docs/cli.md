# 命令列

App 裡管理文獻庫的功能，`lanti` 指令幾乎都做得到，而且不用打開視窗。安裝方法見[和 AI agent 一起用](/zh-hant/docs/agents/#setup)；只要指令、不要 App，見[開始使用](/zh-hant/docs/#cli-only)。

每個指令都有自己的說明，例如 `lanti lib add --help`。`lanti --help` 會列出所有指令。

## 建立專案 {#init}

```sh
cd my-research
lanti lib init --gitignore
```

之後在這個資料夾或它底下任何一層執行指令，用的都是這個專案，和 Git 很像。在其他地方可以用 `--project 資料夾` 指定。`--global` 代表你的主要文獻庫。

## 文獻庫 {#library}

| 指令 | 做什麼 |
|---|---|
| `lanti lib add 內容…` | 加入論文：PDF、EPUB、DOI、arXiv 編號、ISBN、網址、文獻檔案 |
| `lanti lib list` | 列出論文，可以依集合、標籤、作者、期刊或會議、日期、閱讀狀態等篩選 |
| `lanti lib search 詞…` | 搜尋標題、作者、編者、年份、期刊或會議、出版者、標籤和引用鍵 |
| `lanti lib show KEY` | 一篇論文的全部資訊 |
| `lanti lib shelf` | 閱讀架：正在讀的和新加入的 |
| `lanti lib bib` | 整個專案的 BibTeX，給了鍵就只有那幾篇；要別的格式，加 `--to ris`、`csl-json` 或 `endnote-xml`；`--without abstract` 去掉一個欄位 |
| `lanti lib fetch` | 下載不在這台電腦上的 PDF，並檢查是否正確 |
| `lanti lib complete KEY` | 再查一次待補全的條目 |
| `lanti lib rename 舊鍵 新鍵` | 更改引用鍵 |
| `lanti lib move KEY… --collection 路徑` | 移到另一個集合或專案 |
| `lanti lib copy KEY… --collection 路徑` | 拷貝成另一個獨立的條目 |
| `lanti lib link KEY… --collection 路徑` | 在另一個集合裡新增連結 |
| `lanti lib unlink KEY… --collection 路徑` | 從集合裡移出，不刪除 |
| `lanti lib delete KEY…` | 把論文或集合移到垃圾桶 |
| `lanti lib tag add TAG KEY…` | 幫多篇一起加標籤；`tag rename` 和 `tag remove` 改名和去掉 |
| `lanti lib relate KEY KEY…` | 讓多篇互相關聯；`unrelate` 解除 |
| `lanti lib merge KEY KEY…` | 合併同一篇的幾份 |
| `lanti lib collection rename 路徑 名稱` | 重新命名集合，指向裡面的連結會跟著改 |
| `lanti lib relocate KEY` | PDF 更換後，重新尋找標注的位置 |
| `lanti lib export KEY --pdf -o 檔案` | 匯出帶標注的 PDF |
| `lanti lib import zotero` | 從 Zotero 匯入 |
| `lanti lib import folder 資料夾` | 把一個資料夾裡的 PDF 和 EPUB 全部複製進來，裡面的資料夾變成集合 |
| `lanti lib connector` | 不打開 App，接收瀏覽器擴充功能存來的論文 |
| `lanti lib check` | 檢查專案有沒有問題 |

`lib search` 的幾個詞直接分開寫，不加引號：`lanti lib search attention vaswani`。

引用鍵寫成 `KEY` 或 `@KEY` 都可以。

幾個例子：

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## 文獻檔案 {#ref-files}

單獨處理 `.bib`、RIS 或其他文獻檔案，不需要專案。

| 指令 | 做什麼 |
|---|---|
| `lanti lib file show 檔案` | 看裡面有什麼 |
| `lanti lib file convert 檔案 -o 輸出.ris` | 寫成 BibTeX、RIS、CSL JSON 或 EndNote XML，並說明少了什麼 |
| `lanti lib file rekey 檔案.bib` | 依蘭亭的規則更改引用鍵；加上 `--dry-run` 只列出來 |
| `lanti lib file edit 檔案.bib KEY --set year=2017` | 修改一個欄位，檔案的其他地方不動 |
| `lanti lib file duplicates 檔案` | 找出重複出現的論文 |
| `lanti default-app` | PDF 和文獻檔案由哪個 App 打開；`--set bib,ris` 會設成蘭亭（在 Windows 上會打開系統設定，由你選擇） |

## 引用和參考文獻表 {#cite}

把文獻庫裡的論文以某種[引文樣式](/zh-hant/docs/styles/)寫出來。

| 指令 | 做什麼 |
|---|---|
| `lanti lib cite KEY…` | 內文的引用，例如 `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | 這幾篇的參考文獻表；不寫引用鍵就是整個專案的 |
| `lanti lib cite --collection 路徑` | 一個集合的參考文獻表 |
| `lanti lib style search 詞…` | 依名稱尋找樣式；用 `--kind numeric`、`--field biology` 縮小範圍 |
| `lanti lib style set 樣式` | 設為專案的樣式；`--locale` 指定語言，`--copy` 把樣式檔案也放進專案 |
| `lanti lib style unset` | 專案不再指定樣式 |
| `lanti lib style list` | 你自己加入的樣式 |
| `lanti lib style add 檔案` | 加入一個 `.csl` 檔案，也可以給網址 |
| `lanti lib style remove ID` | 把自己加入的樣式移到垃圾桶 |
| `lanti lib style check 檔案` | 檢查 `.csl` 檔案，說出錯在哪裡、在第幾行 |

不寫 `--style` 就用專案的樣式，專案也沒有訂就用 APA。`--locale zh-TW` 指定語言。

只引用一篇時，`--locator "p. 5"` 寫明在哪一頁，`--prefix` 和 `--suffix` 在前後加字，`--suppress-author` 不寫作者。

`-o` 寫進檔案，可以是 `.rtf`、`.html`、`.md` 或 `.txt`。不寫檔案時用 `--format` 選格式。有頁碼的文章不寫網址，要寫就加 `--urls`。

## 論文的內容 {#pdf}

凡是需要 PDF 的指令，都可以用 `@KEY` 指定文獻庫裡的論文，也可以用檔案的路徑。

| 指令 | 做什麼 |
|---|---|
| `lanti text @KEY --pages 3-5` | 取出文字 |
| `lanti search @KEY "詞"` | 在一篇論文裡搜尋 |
| `lanti grep "詞" "refs/**/*.pdf"` | 搜尋很多 PDF 的內文 |
| `lanti outline @KEY` | 目錄 |
| `lanti render @KEY --pages 1 -o page.png` | 把一頁轉成圖片 |
| `lanti annotate @KEY --quote "原文"` | [標出一句話](/zh-hant/docs/agents/#annotate) |
| `lanti annotations @KEY` | 列出標注 |
| `lanti annotate edit @KEY --id ID --text "…"` | 改一條標注的留言，加 `--color` 改顏色 |
| `lanti annotate delete @KEY --id ID` | 刪除一條標注 |
| `lanti annotate export @KEY -o 檔案.xfdf` | 匯出標注 |
| `lanti annotate import 檔案 --to @KEY` | 匯入標注 |
| `lanti takeoff @KEY --csv 檔案.csv` | 把測量結果寫成表格 |
| `lanti ocr @KEY` | 辨識掃描檔裡的文字。在 Linux 上，要先在 App 裡打開過一次掃描檔，把模型下載好；在 Windows 上，這樣做會辨識得更準 |

另外還有幾十個處理一般 PDF 的指令：合併、分割、旋轉、壓縮、加密、簽名、填寫表單、比較兩個版本等等，見 `lanti --help`。它們絕不會改動文獻庫裡的 PDF，也不會覆寫蘭亭放在旁邊的檔案：請用 `-o` 寫到另一個檔案。

## 設定和記錄 {#paths}

`lanti paths` 會列出設定檔、記錄檔和專案清單的位置，以及目前的資料夾屬於哪個專案。加上名稱就只輸出那一個路徑，方便在腳本裡使用：

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## 更新 {#update}

跟著 App 安裝的指令，會和 App 一起更新。如果只裝了指令，`lanti update` 會把它換成最新版本，`lanti update --check` 只會告訴你有沒有新版本。

## 在腳本裡使用 {#scripts}

- 加上 `--json` 就會輸出 JSON。發生錯誤時，包括選項寫錯，標準錯誤輸出裡也是 JSON，附有錯誤代碼，通常還有提示。
- 會更動文獻庫的指令都可以加 `--dry-run`，只說明會發生什麼，不做任何更動。
- `lanti schema lib-list` 說明 `lanti lib list` 的輸出格式，其他指令以此類推。`lanti commands --json` 會列出所有指令和選項，以及所有錯誤代碼。
- `lanti batch` 從標準輸入讀取多個工作，同時執行。
- 指令執行時絕不會停下來問問題。

| 結束代碼 | 意思 |
|---|---|
| 0 | 成功 |
| 1 | 執行完了，但答案是「否」：論文已經有了或認不出來、`grep` 或 `lib style search` 什麼都沒找到、`lib cite` 沒有可以引用的條目、`lib check` 或 `lib style check` 發現錯誤、加了 `--strict` 的轉換會遺失資訊，或者重新命名、移動、刪除已經完成，但有指向它的連結無法改好 |
| 2 | 選項不對，或者沒有這個專案、條目或集合 |
| 3 | 檔案無法讀取或寫入，或者有其他程式一直在更動這個專案 |
| 4 | 檔案損壞，或者內容無法理解 |
| 5 | 需要密碼 |
| 6 | 其他失敗 |
| 7 | 掃描器的問題 |
| 8 | 網路或線上服務失敗 |
