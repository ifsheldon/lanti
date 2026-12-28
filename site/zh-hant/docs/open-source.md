# 致謝開源專案

蘭亭能做出來，離不開許多開源專案。它們的作者把成果公開出來，誰都可以用，也可以在上面繼續做。這一頁列出我們受益最多的專案，以及它們在蘭亭裡做什麼。感謝每一位為它們寫過程式、做過測試、翻譯過文字、修過問題的人。

## Darkline {#darkline}

蘭亭建立在 PDF 閱讀器 [Darkline](https://github.com/anomalyco/darkline) 之上。顯示頁面、螢光標示、填寫表單、簽名、辨識掃描檔裡的文字，大部分都是它的功勞。我們在它外面加上了文獻庫，也一直在合併它的改進。感謝 Anomaly 和 Darkline 的每一位貢獻者，做出這麼好的閱讀器，還把它送給了大家。

## Zotero {#zotero}

這麼多年來，[Zotero](https://www.zotero.org) 一直在證明：文獻管理軟體可以是免費的、開放的、為研究者而做的。沒有 Zotero，就沒有蘭亭：

- 查詢書目資料、讀寫文獻格式的程式碼，移植自 Zotero。
- 我們的瀏覽器擴充功能「蘭亭連接器」，由 [Zotero Connector](https://github.com/zotero/zotero-connectors) 修改而來。
- 擴充功能認得幾百個網站，靠的是 [Zotero 的 translator](https://github.com/zotero/translators)。許多作者寫了它們，又在網站改版後一次次修好。
- 蘭亭自己認不出來的 PDF，會去問 Zotero 的辨識服務。

感謝 Zotero 團隊，也感謝每一位 translator 的作者。蘭亭是獨立的專案，不是 Zotero 團隊的產品，也未經其認可。

## Rune {#rune}

你在應用程式裡看到的一切，視窗、列表、文字、按鈕和動畫，都由 [Rune](https://github.com/anomalyco/rune) 繪製。有了它，一套程式碼就能做出 macOS、Windows 和 Linux 三個版本。Rune 也出自 Anomaly，所以要再謝他們一次。

## 蘭亭裡的更多專案 {#more}

| 專案 | 在蘭亭裡做什麼 |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | 讀取 PDF 檔案，弄清每一頁上有什麼 |
| [Vello](https://github.com/linebender/vello) | 用顯示卡或處理器把頁面畫出來 |
| [Parley](https://github.com/linebender/parley)、[HarfRust](https://github.com/harfbuzz/harfrust) 和 [ICU4X](https://github.com/unicode-org/icu4x) | 尋找字型，排好世界各地的文字 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 和 [RTen](https://github.com/robertknight/rten) | 辨識掃描檔文字的模型，以及執行模型的程式 |
| [Oxc](https://github.com/oxc-project/oxc) 和 [PsychoScript](https://github.com/anomalyco/psychoscript) | 執行 PDF 表單裡的指令碼 |
| [RustCrypto](https://github.com/RustCrypto) 和 [rustls](https://github.com/rustls/rustls) | 數位簽章和安全連線 |
| [Citation Style Language](https://citationstyles.org)、[Zotero 中文社群](https://github.com/zotero-chinese/styles)和 [citeproc-js](https://github.com/Juris-M/citeproc-js) | 引文樣式，以及按樣式排版的程式碼（移植自 citeproc-js） |
| [SQLite](https://sqlite.org) | 匯入時讀取你的 Zotero 文獻庫，平時記住你讀到了哪裡 |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | 把中文轉成拼音，用於搜尋和引用鍵 |
| [Fluent](https://projectfluent.org) | 管理應用程式裡 15 種語言的文字 |
| [Inter](https://rsms.me/inter/)、[Noto Sans CJK](https://github.com/notofonts/noto-cjk) 和 [Liberation](https://github.com/liberationfonts/liberation-fonts) | 這個網站和編輯 PDF 文字時用的字型 |

## 還有幾百個 {#everyone}

蘭亭用 [Rust](https://github.com/rust-lang/rust) 撰寫，還用到了幾百個別的開源函式庫，其中不少是一兩個人用業餘時間在維護。這裡寫不下所有的名字，應用程式裡有：打開「關於蘭亭」，按「致謝」。每個安裝檔裡也都帶著它們的授權條款全文。

## 繼續傳下去 {#licence}

蘭亭也是開源的，採用 [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE) 授權條款。你可以使用它，閱讀、修改它的程式碼，也可以分享給別人。分享修改過的版本時，要用同樣的條件公開程式碼。

如果蘭亭對你有用，這份感謝也屬於這一頁上的專案。它們大多歡迎大家回報問題、幫忙翻譯、貢獻程式碼或者捐款。
