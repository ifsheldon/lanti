# 開始使用

蘭亭幫你收集、閱讀和引用論文。這一頁帶你裝好它，加入第一篇論文，標出一句話，再把這篇論文引用到你的文章裡。

## 安裝 {#install}

到[下載頁面](/zh-hant/download/)下載。

- **macOS：** 打開 `.dmg`，把蘭亭拖進「應用程式」。需要 Apple 晶片的 Mac，macOS 13 或以上版本。
- **Windows：** 執行安裝程式。它還沒有簽章，所以 Windows 會跳出警告：按「其他資訊」，再按「仍要執行」。裝好以後，檔案總管會顯示 PDF 的第一頁，也能預覽。
- **Linux：** 執行下面的指令。也可以下載套件，用 `sudo apt install ./檔名.deb` 或 `sudo dnf install ./檔名.rpm` 安裝。需要 Ubuntu 22.04、Debian 12、Fedora 35 或以上版本。

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

macOS 版、Windows 版，以及用這行指令裝的，都會自動更新。用 Linux 套件裝的，有新版本時蘭亭會通知你，由你自己下載。

Windows 版也可以在 PowerShell 裡用一行指令裝：

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

想先看看的話，可以[在瀏覽器裡試用](/try/)，什麼都不用裝。試用版裡有一篇小說和一篇論文，不能加入自己的論文，瀏覽器也要支援 WebGPU。

## 只裝命令列 {#cli-only}

App 裡就附有 `lanti` 指令。如果用不到 App，例如在伺服器上，可以只裝指令。

macOS 和 Linux，在終端機裡執行：

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Windows，在 PowerShell 裡執行：

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

不需要系統管理員權限。Mac 需要 Apple 晶片，Linux 任何發行版都可以。之後要更新，執行 `lanti update`。

在 macOS 和 Linux 上，指令會裝在 `~/.local/bin`。如果終端機找不到 `lanti`，把這個資料夾加進 `PATH`。

## 自己編譯 {#build}

先用 [rustup](https://rustup.rs) 裝好 Rust，Linux 上還要裝 `libxkbcommon-dev`。然後執行：

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

最後一行會打開 App。指令是同一個資料夾裡的 `lanti`。

## 第一次打開 {#first-launch}

蘭亭會問你幾件事。一路按 Return 就能完成，之後都可以在設定裡更改：

1. **怎麼稱呼你。** 名字會寫在你加的標注上，用來和 AI agent 加的分開。可以不填。
2. **外觀。** 語言、淺色或深色，還有主題色。
3. **文獻庫放在哪裡。** 預設是「文件」裡的 `Lanti` 資料夾，也可以另選。如果選的資料夾裡已經有文獻庫，蘭亭會直接使用它。這一步也會問要不要自動辨識 PDF，辨識時[前幾頁會傳到 Zotero 的服務](/zh-hant/docs/privacy/)。
4. **你的 Zotero 文獻庫。** 這台電腦上有的話，可以現在就[複製到蘭亭](/zh-hant/docs/zotero/)，也可以先略過，之後再從「檔案」選單匯入。
5. **和系統接上。** 要不要用蘭亭打開 PDF、打開 `.bib` 和 `.ris` 檔案，要不要安裝 `lanti` 指令和給 AI agent 用的說明，在 macOS 上還有要不要常駐背景。

## 加入第一篇論文 {#first-paper}

下面幾種方法都可以：

- 把一個 PDF 拖進視窗。
- 拷貝 DOI、arXiv 編號或論文的網址，在文獻庫裡貼上。
- 按工具列上的「新增…」，把編號或網址打進去。

標題、作者、年份等資訊會自動幫你查好。從 arXiv 加入的論文會連 PDF 一起下載。

手邊沒有論文？空的文獻庫裡有「用一篇範例論文試試」。

![文獻庫：左邊是集合和標籤，中間是論文，右邊是選取論文的詳細資訊](/pics/en-lib-light.webp)

## 閱讀和標示 {#read}

按兩下論文就能打開。選取一句話，按工具列上的「螢光標示」。標注會馬上存好，PDF 本身不會改變。

下次再打開這篇論文，會回到你上次讀到的地方。正在讀的論文都在[閱讀架](/zh-hant/docs/read/#shelf)上。

## 引用 {#cite}

回到文獻庫，選取論文，在右邊的詳細資訊裡按「拷貝 BibTeX」或「拷貝引用鍵」，再貼到你的文章裡。如果用 Word 寫，在論文上按右鍵，選「拷貝為 › 參考文獻表」，貼上的就是排好的參考文獻。要一次匯出整個專案，選「檔案 › 匯出 BibTeX…」。更多說明見[引用](/zh-hant/docs/cite/)和[引文樣式](/zh-hant/docs/styles/)。

## 接下來 {#next}

- 原本用 Zotero：[從 Zotero 搬過來](/zh-hant/docs/zotero/)
- 想在瀏覽器裡按一下就儲存：[從瀏覽器儲存](/zh-hant/docs/browser/)
- 想請 Codex 或 Claude 幫忙：[和 AI agent 一起用](/zh-hant/docs/agents/)
- 想在幾台電腦上使用：[同步和備份](/zh-hant/docs/sync/)
