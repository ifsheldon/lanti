# 從瀏覽器儲存

在 Chrome、Edge、Safari 或 Firefox 裡打開論文的頁面，按一下擴充功能，確認要存到哪裡。論文就進了文獻庫，PDF 隨後也會下載好。

## 安裝擴充功能 {#install}

- **Chrome：** 從 [Chrome 線上應用程式商店](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip)安裝。
- **Edge：** 從 [Microsoft Edge 附加元件](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok)安裝。
- **Safari：** macOS 版的蘭亭已經附上了。先打開一次蘭亭，再到 Safari 設定的「延伸功能」裡勾選它。需要 Safari 18.4 或以上版本。

Chrome 和 Edge 會把新裝的擴充功能收在工具列的拼圖圖示裡。在那裡把它固定住，按鈕就一直看得到。

**Firefox：** 擴充功能還沒有上架，目前要從[原始碼](https://github.com/ifsheldon/lanti/tree/lanti/extension)建置。需要 Node.js、`jq`、`rsync` 和 `rsvg-convert`：

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

建置好的擴充功能在 `target/extension/firefox`。打開 `about:debugging`，選「這個 Firefox」，按「載入暫用附加元件…」，選擇這個資料夾裡的 `manifest.json`。重新啟動 Firefox 後要再載入一次。

## 儲存一篇論文 {#save}

1. 在論文的頁面上，按擴充功能的按鈕。
2. 確認論文和要存到的集合。需要的話，可以換一個集合或加上標籤。
3. 按「儲存」，或者按 Return。

儲存之前什麼都不會寫入。按 Esc 可以取消。

在 Chrome 和 Edge 裡，第一次按下按鈕時，會先問你是否允許擴充功能讀取你開啟的網頁。在你同意之前，它什麼都不會讀取。

論文會存到你上次在蘭亭裡使用的專案和集合。如果蘭亭沒有打開，擴充功能會問你要不要打開。

如果是在 Firefox 裡單獨打開的 PDF，這些會在另外一個小視窗裡詢問。

## 一次儲存多篇 {#several}

在搜尋結果或期刊目錄的頁面上，按下按鈕會列出頁面上的論文，勾選你要的就好。文獻庫裡已經有的會標示出來。

## 文獻庫裡已經有的論文 {#duplicates}

擴充功能會告訴你，並讓你選擇：補上或取代 PDF、換成較新的版本、兩個都留、另存一筆，或者保持原樣。

## 一般網頁 {#pages}

如果頁面上沒有擴充功能讀得到的論文，可以選「存為網頁」，記下標題、網址和日期。蘭亭不會儲存網頁快照。

## 不打開視窗也能儲存 {#background}

在「設定 › 一般」裡開啟「常駐背景」。這樣關閉蘭亭的視窗以後，還是可以從瀏覽器儲存。它會在你登入時啟動，選單列或系統匣裡會有圖示，可以從那裡結束。Linux 的桌面如果不顯示系統匣圖示（例如沒有安裝擴充功能的 GNOME），關閉最後一個視窗後，蘭亭仍會結束。

## 和 Zotero 的擴充功能一起用 {#with-zotero}

蘭亭的擴充功能是以 Zotero 的為基礎做的，支援的網站也相同。兩者使用不同的連接埠，可以同時安裝。
