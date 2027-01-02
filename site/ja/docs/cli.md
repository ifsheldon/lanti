# コマンドライン

アプリがライブラリに対してできることは、ほとんどすべて`lanti`コマンドでも、ウインドウを開かずにできます。インストール方法は[AIエージェントと使う](/ja/docs/agents/#setup)を、アプリなしでコマンドだけを使う場合は[はじめに](/ja/docs/#cli-only)をご覧ください。

どのコマンドも、`lanti lib add --help`のように`--help`を付けると説明が表示されます。`lanti --help`ではすべてのコマンドを一覧できます。

## プロジェクトを作る {#init}

```sh
cd my-research
lanti lib init --gitignore
```

このフォルダとその下のフォルダで実行したコマンドは、このプロジェクトを対象にします。Gitと似た仕組みです。ほかの場所からは`--project FOLDER`で指定します。`--global`はメインのライブラリを指します。

## ライブラリ {#library}

| コマンド | できること |
|---|---|
| `lanti lib add WHAT…` | 論文を追加する。PDF、EPUB、DOI、arXiv ID、ISBN、アドレス、文献ファイルを指定できます |
| `lanti lib list` | 論文を一覧する。コレクション、タグ、著者、掲載誌、日付、読書状況などで絞り込めます |
| `lanti lib search WORDS…` | タイトル、著者、編者、年、掲載誌、出版社、タグ、引用キーを検索する |
| `lanti lib show KEY` | 1本の論文の情報をすべて表示する |
| `lanti lib shelf` | リーディングリストを表示する。読んでいる途中の論文と新しい論文です |
| `lanti lib bib` | プロジェクト全体、または指定した論文のBibTeXを出力する。別の形式にするには`--to ris`、`csl-json`、`endnote-xml`。`--without abstract`でフィールドを省く |
| `lanti lib fetch` | このコンピュータにないPDFをダウンロードし、確認する |
| `lanti lib complete KEY` | 情報不足の項目をもう一度調べる |
| `lanti lib rename OLD NEW` | 引用キーを変更する |
| `lanti lib move KEY… --collection PATH` | 別のコレクションやプロジェクトに移動する |
| `lanti lib copy KEY… --collection PATH` | 独立したコピーを作る |
| `lanti lib link KEY… --collection PATH` | 別のコレクションにリンクを追加する |
| `lanti lib unlink KEY… --collection PATH` | 削除せずにコレクションから外す |
| `lanti lib delete KEY…` | 論文やコレクションをゴミ箱に入れる |
| `lanti lib tag add TAG KEY…` | 複数の論文にタグを付ける。`tag rename`と`tag remove`でタグを変更する |
| `lanti lib relate KEY KEY…` | 論文を互いに関連付ける。`unrelate`で解除する |
| `lanti lib merge KEY KEY…` | 重複した同じ論文を統合する |
| `lanti lib collection rename PATH NAME` | コレクション名を変更する。中を指すリンクも追従します |
| `lanti lib relocate KEY` | PDFが変わったあと、注釈の位置を探し直す |
| `lanti lib export KEY --pdf -o FILE` | 注釈付きのPDFを書き出す |
| `lanti lib import zotero` | Zoteroから読み込む |
| `lanti lib import folder DIR` | フォルダのPDFとEPUBをすべてコピーして取り込む。中のフォルダはコレクションになります |
| `lanti lib connector` | アプリなしで、ブラウザの拡張機能から論文を受け取る |
| `lanti lib check` | プロジェクトに問題がないかを確認する |

`lib search`に複数の語を渡すときは、引用符で囲まずに並べます：`lanti lib search attention vaswani`。

引用キーは`KEY`とも`@KEY`とも書けます。

使用例：

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## 文献ファイル {#ref-files}

`.bib`やRISなどの文献ファイルを、プロジェクトなしで単独で扱うコマンドです。

| コマンド | できること |
|---|---|
| `lanti lib file show FILE` | 中身を表示する |
| `lanti lib file convert FILE -o OUT.ris` | BibTeX、RIS、CSL JSON、EndNote XMLに変換し、失われる情報を表示する |
| `lanti lib file rekey FILE.bib` | エントリにLantiと同じ形の引用キーを付ける。`--dry-run`なら一覧を表示するだけです |
| `lanti lib file edit FILE.bib KEY --set year=2017` | フィールドを1つ変更する。ファイルのほかの部分は変わりません |
| `lanti lib file duplicates FILE` | 重複している論文を探す |
| `lanti default-app` | PDFと文献ファイルを開くアプリを表示する。`--set bib,ris`でLantiに変更できます（Windowsでは設定が開くので、そこで選びます） |

## 引用と参考文献リスト {#cite}

ライブラリの論文を、[引用スタイル](/ja/docs/styles/)に沿って出力するコマンドです。

| コマンド | できること |
|---|---|
| `lanti lib cite KEY…` | `(Vaswani et al., 2017)`のような、本文中の引用 |
| `lanti lib cite KEY… --bibliography` | 指定した論文の参考文献リスト。キーがなければプロジェクト全体 |
| `lanti lib cite --collection PATH` | コレクションの参考文献リスト |
| `lanti lib style search WORDS…` | 名前でスタイルを探す。`--kind numeric`や`--field biology`で絞り込める |
| `lanti lib style set STYLE` | プロジェクトのスタイルにする。`--locale`で言語を指定し、`--copy`でスタイルのファイルもプロジェクトに入れる |
| `lanti lib style unset` | プロジェクトのスタイルの指定をやめる |
| `lanti lib style list` | 自分で追加したスタイル |
| `lanti lib style add FILE` | `.csl`ファイルかWebアドレスからスタイルを追加する |
| `lanti lib style remove ID` | 自分で追加したスタイルをゴミ箱に入れる |
| `lanti lib style check FILE` | `.csl`ファイルの間違いと、その行を示す |

`--style`がなければプロジェクトのスタイル、それもなければAPAになります。言語は`--locale ja-JP`のように指定します。

論文が1本だけのときは、`--locator "p. 5"`で引用箇所を示し、`--prefix`と`--suffix`で前後に言葉を足し、`--suppress-author`で著者を省けます。

`-o`でファイルに書き出します。`.rtf`、`.html`、`.md`、`.txt`が使えます。ファイルに書き出さないときは、`--format`で形式を選びます。ページ番号のある論文にはWebアドレスが付きません。付けるには`--urls`を加えます。

## 論文の中身 {#pdf}

PDFを指定するコマンドでは、`@KEY`と書くとライブラリの論文を指します。ファイルのパスも使えます。

| コマンド | できること |
|---|---|
| `lanti text @KEY --pages 3-5` | テキストを取り出す |
| `lanti search @KEY "words"` | 1本の論文の中を検索する |
| `lanti grep "words" "refs/**/*.pdf"` | たくさんのPDFの本文を検索する |
| `lanti outline @KEY` | 目次を表示する |
| `lanti render @KEY --pages 1 -o page.png` | ページを画像にする |
| `lanti annotate @KEY --quote "text"` | [文をハイライトする](/ja/docs/agents/#annotate) |
| `lanti annotations @KEY` | 注釈を一覧する |
| `lanti annotate edit @KEY --id ID --text "…"` | 注釈のコメントを変える。`--color`で色も変えられる |
| `lanti annotate delete @KEY --id ID` | 注釈を削除する |
| `lanti annotate export @KEY -o FILE.xfdf` | 注釈を書き出す |
| `lanti annotate import FILE --to @KEY` | 注釈を読み込む |
| `lanti takeoff @KEY --csv FILE.csv` | 測定の結果を表に書き出す |
| `lanti ocr @KEY` | スキャンのテキストを認識する。Linuxでは、先に一度アプリでスキャンしたPDFを開き、モデルをダウンロードしておいてください。Windowsでも、そうすると精度が上がります |

ほかにも、結合、分割、回転、圧縮、暗号化、署名、フォームへの入力、2つのバージョンの比較など、PDF全般を扱うコマンドが数十個あります。`lanti --help`をご覧ください。ライブラリのPDFを変更したり、Lantiが一緒に保存しているファイルを上書きしたりすることはありません。結果は、`-o`で別のファイルに書き出してください。

## 設定とログ {#paths}

`lanti paths`は、設定ファイル、ログ、プロジェクト一覧の場所と、今のフォルダがどのプロジェクトに入っているかを表示します。名前を付けるとパスを1つだけ出力するので、スクリプトで使えます：

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## アップデート {#update}

アプリに付属するコマンドは、アプリと一緒に更新されます。コマンドだけをインストールした場合は、`lanti update`で最新版に置き換えられます。`lanti update --check`は、新しいバージョンがあるかどうかを表示するだけです。

## スクリプトで使う {#scripts}

- `--json`を付けるとJSONで出力します。オプションの間違いも含め、エラーは標準エラー出力にJSONで出ます。エラーにはコードが付き、多くの場合ヒントも付きます。
- ライブラリを変更するコマンドには`--dry-run`を付けられます。何が起きるかを表示し、何も変更しません。
- `lanti schema lib-list`は`lanti lib list`の出力形式を説明します。ほかのコマンドも同様です。`lanti commands --json`は、すべてのコマンドとオプション、すべてのエラーコードを一覧します。
- `lanti batch`は、標準入力からたくさんの処理を読み取り、同時に実行します。
- 途中で質問して止まるコマンドはありません。

| 終了コード | 意味 |
|---|---|
| 0 | 成功 |
| 1 | 実行はできたが、答えは「いいえ」。論文がすでにある、または特定できない、`grep`か`lib style search`で何も見つからない、`lib cite`で引用する項目がない、`lib check`か`lib style check`でエラーが見つかった、`--strict`付きの変換で情報が失われる、名前の変更・移動・削除はできたが、それを指すリンクを直せなかった |
| 2 | オプションの間違い、または指定したプロジェクト、項目、コレクションがない |
| 3 | ファイルの読み書きができない、またはほかのプログラムがプロジェクトを変更し続けている |
| 4 | ファイルが壊れているか、内容を解釈できない |
| 5 | パスワードが必要 |
| 6 | その他の失敗 |
| 7 | スキャナの問題 |
| 8 | ネットワークまたはオンラインサービスの失敗 |
