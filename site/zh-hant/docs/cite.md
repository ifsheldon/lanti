# 引用

每篇論文都有一個引用鍵，例如 `vaswani2017attention`。寫作時用它來指這篇論文，參考文獻就交給 BibTeX 處理。蘭亭也能[直接排好參考文獻表](#styles)，樣式任選。

## 拷貝 {#copy}

選取論文，在詳細資訊裡按「拷貝引用鍵」或「拷貝 BibTeX」，右鍵選單裡也有這兩項。選取多篇論文時會一起拷貝，引用鍵之間以逗號分隔，可以直接貼進 `\cite{}`。

## 匯出整個專案 {#export}

「檔案 › 匯出 BibTeX…」會把整個專案寫成一個 `.bib` 檔案。不管你正在看哪個集合，裡面都會有全部的論文。

命令列也做得到，所以可以寫進編譯文章的腳本裡：

```sh
lanti lib bib -o references.bib
```

## 匯出一部分 {#export-some}

在一篇論文、選取的多篇或一個集合上按右鍵，選「匯出」：BibTeX、RIS、CSL JSON 或 EndNote XML。匯出集合時，裡面的集合也包括在內。

## 去掉不要的欄位 {#fields}

拷貝的 BibTeX 裡沒有摘要，也沒有檔案在你電腦上的路徑。去掉哪些欄位，在「設定 › 一般」的「忽略的欄位」裡選。文獻庫裡的資料一樣不少。

匯出時會先列出這些論文有哪些欄位，勾選的不會寫進檔案。設定裡選的已經勾好了。

用命令列時，寫明要去掉的欄位：

```sh
lanti lib bib --without abstract,file -o references.bib
```

## 在文章裡使用 {#write}

**LaTeX**

```tex
Transformer 只使用注意力機制~\cite{vaswani2017attention}。

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Transformer 只使用注意力機制 @vaswani2017attention。

#bibliography("references.bib")
```

**Markdown（Pandoc、Quarto）**

```md
Transformer 只使用注意力機制 [@vaswani2017attention]。
```

引用的樣式由這些工具決定。

## 參考文獻表和引文樣式 {#styles}

蘭亭也能直接寫出引用和參考文獻表，有[一萬一千多種樣式](/zh-hant/docs/styles/)。拷貝以後貼到 Word、LibreOffice、Google 文件或電子郵件裡就行。

蘭亭沒有這些軟體的外掛，所以貼上以後不會自動更新。如果你用 Markdown 寫作，Pandoc 可以直接產生 Word 檔案，用的也是 `.csl` 樣式：

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## 在 TeX 和 PDF 之間跳轉 {#synctex}

如果你用 LaTeX 寫作，可以用蘭亭看正在寫的文章，並和編輯器互相對應。編譯時要加上 `-synctex=1`，用 `latexmk -synctex=1` 也可以。

- **從 PDF 到原始碼：** 按住 ⇧⌘（Ctrl+Shift）再按一下，或者按右鍵選「跳轉到 TeX 原始碼」。要先在「設定 › 閱讀器」裡選好編輯器：VS Code、Cursor、Zed、Sublime Text、Emacs、VimTeX 或其他程式。
- **從原始碼到 PDF：** 讓編輯器執行這行指令，檔案和行號換成編輯器自己的寫法：

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## 引用鍵 {#keys}

加入論文時會自動產生引用鍵：第一作者的姓、年份，再加上標題裡第一個有意義的詞。中文的姓名和標題用漢語拼音。如果這個鍵已經有別的論文在用，後面會加上 `a` 或 `b`。

之後它不會自己改變，因為你可能已經寫進文章裡了。

要更改的話，在詳細資訊裡按一下引用鍵，輸入新的，再按 Return。資料夾、PDF 的檔名和 BibTeX 裡的鍵會一起改。你自己的文章要自己更新。

引用鍵可以用字母、數字、`_`、`-` 和 `.`，並以字母或數字開頭。

## 修改書目資訊 {#edit}

直接在詳細資訊裡修改，或者用任何編輯器打開條目資料夾裡的 `ref.bib`。蘭亭不會用網路上查到的資訊覆蓋你的修改。

在詳細資訊裡看到什麼就改什麼，輸入一般的文字就好。BibTeX 需要的寫法由蘭亭加上：必須保持大寫的詞加大括號，例如 `{BERT}`；`&`、`%` 這類符號前面加反斜線。沒有修改的部分保持原來的寫法。
