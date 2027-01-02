# プロジェクトフォルダ

プロジェクトは普通のフォルダで、中のファイルがライブラリそのものです。別の場所に隠れたデータベースはありません。エディタで編集しても、スクリプトで処理しても、エージェントに変更させても、結果はすぐLantiに表示されます。

## フォルダの構成 {#layout}

```
my-research/
  lanti.toml                      プロジェクトの目印と設定
  refs/                           論文はこの中
    transformers/                 コレクション
      vaswani2017attention/       論文（フォルダ名は引用キー）
        vaswani2017attention.pdf
        ref.bib                   論文の情報
        metadata.toml             タグと追加した日時
        lock.toml                 PDFの入手元とチェックサム
        annotation.jsonc          注釈
        assets/                   メモ、スライド、動画
    course/week1/                 別のコレクション
      vaswani2017attention/
        link.toml                 上の論文へのリンク
```

プロジェクトフォルダには、原稿やコードを置いてもかまいません。Lantiが管理するのは`refs/`の中だけです。

## それぞれのファイル {#each}

| ファイル | 内容 | 編集してよいか |
|---|---|---|
| `lanti.toml` | プロジェクトの名前、引用スタイル、そのほかの設定 | はい |
| `KEY.pdf`、`KEY.epub` | 論文 | 編集しないでください。注釈の位置がずれます |
| `ref.bib` | BibTeXのエントリ1件 | はい |
| `metadata.toml` | タグと追加した日時 | はい |
| `annotation.jsonc` | 注釈 | はい |
| `KEY.pdf.ocr.json` | スキャンから認識したテキスト | Lantiが書き込みます |
| `assets/` | その他、論文に関係するもの | はい。何を入れてもかまいません |
| `lock.toml` | 各PDFのダウンロード元のアドレスとチェックサム | Lantiが書き込みます |
| `link.toml` | 別のコレクションにある項目を指すもの | Lantiが書き込みます |

編集したあとは、すべて正しく読めるかを確認しましょう：

```sh
lanti lib check
```

引用キーは複数のファイルに書かれています。変更するときは、フォルダ名を変えるのではなく、アプリか`lanti lib rename`を使ってください。

## プロジェクトの設定 {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

`lanti.toml`の内容です。どの行も省略でき、空のファイルでもかまいません。

- `name`は、アプリに表示されるプロジェクトの名前です。省略すると、フォルダの名前になります。
- `refs`は、論文が入っているフォルダです。
- `style`は[引用スタイル](/ja/docs/styles/#project)です。書いておくと、このプロジェクトを使う全員の引用が同じ形になります。Lantiに入っていないスタイルを使うには、その`.csl`ファイルを`lanti.toml`と同じ場所に置き、ここにファイル名を書きます。
- `locale`は引用の言語です。スタイルが言語を決めていないときに使われます。
- `related`は[関連付けた論文](/ja/docs/library/#related)で、1行が1つのグループです。

書き込んだコメントは残ります。

## 論文の情報 {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

1つのファイルにエントリは1件で、キーはフォルダ名と同じです。日本語やアクセント記号付きの文字は、そのまま書きます。映画や講演のように、BibTeXに種類がないものは`@misc`になり、何であるかは`entrysubtype`に入ります。

## タグ {#metadata}

```toml
tags = ["nlp", "精読"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track`は省略できます。ここに書いた`assets/`内のファイルは、チェックサムが`lock.toml`にも記録されます。

## 注釈 {#annotations}

注釈は1件につき1行なので、どれが追加または変更されたかがGitでわかります。

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "中心となる主張", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote`は注釈を付けたテキスト、`comment`はコメント、`by`は付けた人です。
- `quads`などの位置は、PDF自体の座標で書かれています。注釈を追加するなら、位置を自動で求めてくれる[`lanti annotate`](/ja/docs/agents/#annotate)のほうが簡単です。
- 本に付けた注釈では、`page`と`quads`の代わりに`chapter`と`at`を使います。どの章の、何文字目から何文字目までかを表します。
- `//`でコメントを書けます。1行を使って書いたコメントは、Lantiが書き込んだあとも残ります。

各ファイルの詳しい形式は、たとえば次のように表示できます：

```sh
lanti schema annotation.jsonc
```

## プロジェクトに入らないもの {#outside}

読んでいたページ、既読かどうか、ウインドウやリストの配置、設定は、プロジェクトの外、このコンピュータだけに保存されます。なくなっても、論文と注釈には影響しません。

| システム | 設定 | その他 | ログ |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | 左と同じフォルダ | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | 左のフォルダの`Logs` |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | 左のフォルダの`logs` |

自分のコンピュータでの場所は、次のコマンドで表示できます：

```sh
lanti paths
```

- **設定**は`settings.toml`に入っています。すべての設定項目が既定値と説明付きで並んでいて、設定ウインドウにないものもいくつかあります。編集してLantiのウインドウに戻ると、変更が反映されます。
- **ログ**には直近3日分が残ります。日数は「設定 › トラブルシューティング」で変更できます。
