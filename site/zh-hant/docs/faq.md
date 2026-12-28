# 常見問題

## 有安裝程式嗎？ {#download}

有，macOS、Windows 和 Linux 版都在[下載頁面](/zh-hant/download/)。安裝方法見[開始使用](/zh-hant/docs/#install)。

## 要付費嗎？ {#free}

不用。蘭亭以 AGPL-3.0 授權開源，所有功能都免費。

## 論文認不出來怎麼辦？ {#not-recognised}

它會標成「待補全」。最快的方法是找到論文的 DOI 或 arXiv 編號，貼到文獻庫裡，再把 PDF 拖到新的條目上，最後刪除認不出來的那一筆。也可以自己填寫詳細資訊。

## 標注上的「未定位」是什麼意思？ {#unlocated}

PDF 換過以後，蘭亭會重新尋找標出的原文。如果原文不見了，或者出現不只一次，它不會亂猜，而是把標注標成「未定位」。這則標注不會再畫在頁面上，但還在標注列表裡。

## 為什麼說附件不在這台電腦上？ {#missing}

書目資訊和標注同步過來了，但 PDF 沒有，通常是因為 PDF 沒有放進 Git。從網路上下載的，執行 `lanti lib fetch` 就能取回。你自己拖進來的，要從另一台電腦複製過來。

## 可以在檔案管理程式裡移動或重新命名嗎？ {#move}

可以把論文的資料夾移到另一個集合，但指向它的連結會斷掉。不要用重新命名資料夾的方式更改引用鍵。最保險的做法是都在 App 裡操作，或者用 `lanti lib move` 和 `lanti lib rename`。

## 可以搜尋論文的內文嗎？ {#full-text}

文獻庫的搜尋框只搜尋書目資訊。打開一篇論文後，可以在裡面搜尋。要搜尋很多篇論文，在專案資料夾裡執行 `lanti grep "詞" "refs/**/*.pdf"`。

## 可以在 Word 裡引用嗎？ {#word}

可以，貼上就行：選取論文，以你要的樣式拷貝引用或參考文獻表，再貼到 Word 裡。沒有 Word、LibreOffice 或 Google 文件的外掛，所以貼上以後不會自動更新。做法見[引文樣式](/zh-hant/docs/styles/#bibliography)。在 LaTeX、Typst 和 Markdown 裡的用法見[引用](/zh-hant/docs/cite/#write)。

## 有手機版嗎？ {#mobile}

沒有。不過文獻庫就是普通的資料夾，你可以在手機上用其他 App 打開雲端硬碟裡的 PDF。那裡看不到你的標注，除非先[匯出帶標注的 PDF](/zh-hant/docs/read/#exchange)。

## 可以和 Zotero 一起用嗎？ {#with-zotero}

可以。從 Zotero 匯入不會更動 Zotero 裡的任何內容，兩個 App 和各自的瀏覽器擴充功能也互不干擾。不過兩邊不會互相同步。

## 以後不想用了怎麼辦？ {#leave}

不需要另外匯出：你的論文和書目資訊本來就是自己資料夾裡的 PDF 和 BibTeX。要換到其他文獻管理軟體，匯出一個 `.bib` 就好。

## 在哪裡回報問題？ {#report}

[在 GitHub 上](https://github.com/ifsheldon/lanti/issues)。從記錄檔往往看得出哪裡出錯，「設定 › 疑難排解」裡寫著檔案的位置。分享之前先看過一遍，裡面可能有檔案名稱。它會保留最近 3 天的內容，天數也可以在那裡更改。
