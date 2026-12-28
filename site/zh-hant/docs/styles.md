# 引用樣式

引用樣式決定引用和參考文獻表的樣子：APA、IEEE、Nature、GB/T 7714，或是期刊指定的那一種。蘭亭內建一萬一千多種，不必安裝，沒有網路也能用。

## 尋找樣式 {#find}

在選擇樣式的地方輸入名稱的一部分，例如 `JAMA`、`7714`、`nature`。你選取的論文會立刻以這種樣式顯示，內文的引用和參考文獻表都有，一看就知道是不是你要的。

也可以依引用的格式（作者和年份、編號、註腳）和學科來篩選。許多期刊用的是同一種樣式，列表裡會寫明和哪一種相同。語言在最下面選；有些樣式自己規定了語言，就不能另選。

用命令列尋找：

```sh
lanti lib style search jama
```

每行開頭是樣式的 id，`--style` 後面寫的就是它。

## 建立參考文獻表 {#bibliography}

選取幾篇論文，或選一個集合，按右鍵建立參考文獻表，整個專案也可以。你會先看到完整的結果，再拷貝、列印，或存成 RTF、HTML、Markdown。RTF 可以用 Word 和 LibreOffice 開啟。沒有年份的論文會標示出來，按一下就能補上。

想快速拷貝，就選取論文，按 ⇧⌘C（Ctrl+Shift+C）拷貝參考文獻表，或按 ⌥⌘C（Alt+Shift+C）拷貝引用，再貼到你的文章裡，斜體等格式都會保留。常用的樣式在設定裡選。

貼上以後不會自動更新。之後又引用了別的論文，就再拷貝一次參考文獻表。

命令列也可以：

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

第一條把整個專案的參考文獻表寫進檔案，第二條輸出 `(Vaswani et al., 2017, p. 5)`。其他用法見[命令列](/zh-hant/docs/cli/#cite)。

## 整個專案用同一種樣式 {#project}

在專案資料夾的 `lanti.toml` 裡寫上樣式，一起寫文章的人得到的引用就都一樣：

```toml
style = "apa"
locale = "zh-TW"
```

`locale` 是語言，可以不寫。`style` 也可以是專案資料夾裡的一個 `.csl` 檔案，例如 `my-journal.csl`。

## 中英文雙語的 GB/T 7714 {#gbt7714}

搜尋 `7714`，選名稱裡有「双语」（雙語）的。有 2025 年版和 2015 年版，各有編號、作者和年份、註釋三種。中文文獻會寫「等」，英文文獻會寫「et al.」：

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

蘭亭看標題就知道是中文還是英文，不必逐條填寫。要讓整個專案都用它，把它的 id 寫進 `lanti.toml`：

```toml
style = "GB-T-7714—2025（顺序编码，双语）"
```

## 加入自己的樣式 {#own}

如果期刊或學校給了你一個 `.csl` 檔案，把它拖到選擇樣式的視窗上，或在列表底部加入。檔案裡有寫錯的地方，蘭亭會告訴你錯在哪裡、在第幾行。

用命令列加入，可以給檔案，也可以給網址：

```sh
lanti lib style add my-journal.csl
```

再加入一個 id 相同的，會換掉你以前加的那個。`lanti lib style list` 列出你加過的樣式。2010 年以前的舊格式不能用。

## 修改樣式 {#change}

`.csl` 是純文字檔案，用任何文字編輯器都能改，也可以交給 AI agent 改。先找一種最接近的：全部樣式都在 GitHub 上，分別來自 [CSL 專案](https://github.com/citation-style-language/styles)和 [Zotero 中文社群](https://github.com/zotero-chinese/styles)。另存成一個新檔案，把裡面的 `<title>` 和 `<id>` 也改掉，這樣原來的那種還在。檔案裡能寫什麼，見 [CSL 的文件](https://docs.citationstyles.org)。

每改一次，檢查一遍，再看看結果：

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` 會列出每一處錯誤和它的行號：

```text
my-journal.csl:7: there is no variable titel; is it title?
```

改好以後，加入蘭亭；或放在專案資料夾裡，在 `lanti.toml` 裡寫上它的名稱。

## 樣式是誰做的 {#authors}

這些樣式來自 [CSL 專案](https://citationstyles.org)和 Zotero 中文社群，由許多作者寫成，以 [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) 授權分享。感謝他們每一位。

期刊名的縮寫來自 MEDLINE 的期刊表，以及 [ISSN 國際中心](https://www.issn.org)維護的刊名用詞縮寫表（LTWA）。同樣感謝他們。
