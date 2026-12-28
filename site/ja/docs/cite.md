# 引用する

論文には、`vaswani2017attention`のような引用キーが1つずつ付いています。文章を書くときはこのキーで論文を指定し、参考文献リストはBibTeXに任せます。Lantiで[参考文献リストを直接作る](#styles)こともでき、スタイルも選べます。

## コピーする {#copy}

論文を選択し、詳細で「引用キーをコピー」か「BibTeX をコピー」をクリックします。どちらも右クリックメニューにもあります。複数の論文を選択していれば、全部まとめてコピーされます。引用キーはコンマ区切りになるので、そのまま`\cite{}`に入れられます。

## プロジェクト全体を書き出す {#export}

「ファイル › BibTeX を書き出す…」を選ぶと、プロジェクト全体が1つの`.bib`ファイルに書き出されます。どのコレクションを表示していても、必ずすべての論文が入ります。

コマンドラインでも同じことができるので、論文をビルドするスクリプトに組み込めます：

```sh
lanti lib bib -o references.bib
```

## 一部の論文を書き出す {#export-some}

論文、選択した複数の論文、またはコレクションを右クリックして「書き出す」を選びます。形式はBibTeX、RIS、CSL JSON、EndNote XMLです。コレクションを書き出すと、その中のコレクションも含まれます。

## 文章で引用する {#write}

**LaTeX**

```tex
Transformerは注意機構だけを用いる~\cite{vaswani2017attention}。

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Transformerは注意機構だけを用いる @vaswani2017attention。

#bibliography("references.bib")
```

**Markdown（Pandoc、Quarto）**

```md
Transformerは注意機構だけを用いる [@vaswani2017attention]。
```

引用の見た目は、これらのツールが決めます。

## 参考文献リストと引用スタイル {#styles}

Lantiで引用と参考文献リストを直接作ることもできます。[11,000以上のスタイル](/ja/docs/styles/)があります。コピーして、Word、LibreOffice、Google Docsやメールにペーストしてください。

これらのソフト用のプラグインはないので、ペーストしたものは自動では変わりません。Markdownで書いているなら、同じ`.csl`のスタイルを使って、PandocでWordファイルを作れます：

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## TeXとPDFの間をジャンプする {#synctex}

LaTeXで書いているなら、執筆中の論文をLantiで表示し、エディタと連動させられます。ビルドするときに`-synctex=1`を付けてください。`latexmk -synctex=1`でもかまいません。

- **PDFからソースへ：** ⇧⌘（Ctrl+Shift）を押しながらクリックするか、右クリックして「TeX ソースへジャンプ」を選びます。先に「設定 › リーダー」でエディタを選んでおいてください。VS Code、Cursor、Zed、Sublime Text、Emacs、VimTeXのほか、別のプログラムも指定できます。
- **ソースからPDFへ：** エディタから次のコマンドを実行するように設定します。ファイル名と行番号は、エディタ側の書き方に置き換えてください：

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## 引用キー {#keys}

引用キーは、論文を追加したときに作られます。筆頭著者の姓、年、タイトルの最初の意味のある語をつなげたものです。中国語の名前とタイトルはピンインになります。同じキーがすでにあれば、末尾に`a`や`b`が付きます。

すでに文章で使っているかもしれないので、その後は勝手に変わることはありません。

変更するには、詳細で引用キーをクリックし、新しいキーを入力してReturnキーを押します。フォルダ名、PDFのファイル名、BibTeXの中のキーが一緒に変わります。原稿の中のキーは、自分で直してください。

キーには英字、数字、`_`、`-`、`.`が使え、先頭は英字か数字です。

## 情報を変更する {#edit}

詳細で編集するか、項目のフォルダにある`ref.bib`を好きなエディタで開きます。自分で加えた変更が、ネットで見つかった情報で上書きされることはありません。

タイトルの中で大文字のまま残したい語は、`{BERT}`のように波括弧で囲みます。これはBibTeXの決まりです。
