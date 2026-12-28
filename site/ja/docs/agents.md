# AIエージェントと使う

Lantiに付属する`lanti`コマンドを使うと、CodexやClaude Codeなどのエージェントが論文を探し、読み、大事な箇所をハイライトできます。エージェントが付けた注釈は、開いている論文にすぐ表示され、エージェントの名前も付きます。

Lanti自体にAI機能はなく、論文をAIモデルに送ることもありません。エージェントが読んだ内容を提供元に送るかどうかは、使っているエージェントによります。

## 準備する {#setup}

「設定 › 一般」の「コマンドラインと AI エージェント」で、次の2つをインストールできます。

- **`lanti`コマンド。** macOSでは、ここでインストールと削除をします。LinuxとWindowsでは、アプリと一緒にインストールされます。
- **AI エージェント用スキル。** Lantiの使い方をエージェントに伝える説明書です。`~/.claude/skills`（Claude Code）と`~/.agents/skills`（Codexなど）に置かれ、アプリと一緒に更新されます。

Lantiを初めて開いたときにも、インストールするかどうかを選べます。スキルをコマンドラインからインストールするには、次を実行します：

```sh
lanti skill install
```

エージェントがスキルに対応していない場合は、`lanti --help`を実行させてください。

## 試してみる {#try}

プロジェクトフォルダでエージェントを開き、普段の言葉で頼みます。

- 「arXivの1706.03762をtransformersコレクションに追加して」
- 「2020年以降の強化学習の論文は、どれを持ってる？」
- 「@vaswani2017attentionを読んで、学習コストについて書いてあるところをハイライトして、コメントも付けて」
- 「draft.texの引用を全部確認して。論文に本当にそう書いてある？」
- 「まだ読んでいない論文を、テーマごとにコレクションに分けて」
- 「draft.mdで引用している論文の参考文献リストを、APAで作って」

## 文をハイライトする {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "中心となる主張" --by Claude
```

- `@`のあとには引用キーを書きます。
- `--quote`は論文の中のテキストです。位置はLantiが探します。見つからないときや、同じテキストが2か所以上にあるときは、エラーになり、何も書き込まれません。
- `--page`は省略できます。省略すると論文全体から探します。
- `--by`はエージェントの名前です。自分の注釈と区別できます。
- `--kind`には`underline`、`squiggly`、`strikeout`、`note`（`--comment`が必要）も指定できます。`--color`で色を変えられます。

論文の注釈をすべて表示するには、次を実行します：

```sh
lanti annotations @vaswani2017attention
```

この一覧では、注釈ごとにIDが付いています。変更や削除にはこのIDを使います。

```sh
lanti annotate edit @vaswani2017attention --id ID --text "第3節の根拠"
lanti annotate delete @vaswani2017attention --id ID
```

## 参考文献リストを作る {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

1つ目のコマンドは、指定した論文の参考文献リストを書き出します。論文を指定しなければ、プロジェクト全体が対象です。`--style`を省略すると、プロジェクトで決めたスタイル、なければAPAになります。2つ目は、[スタイル](/ja/docs/styles/)を名前で探します。

## ファイルを直接読み書きする {#files}

タグは`lanti lib tag`で付けたり、外したり、名前を変えたりでき、`ref.bib`の内容は`lanti lib file edit`で変更できます。メモを書くコマンドはありません。エージェントは[プロジェクトフォルダ](/ja/docs/files/)のファイルを直接編集し、`lanti lib check`で問題がないかを確認します。

## エージェントに壊されないもの {#safety}

- `lanti`コマンドが論文のPDFを変更することはありません。編集結果はコピーに書き込まれます。出力先に、Lantiが論文と一緒に保存しているファイルを指定して上書きすることもできません。
- ライブラリを変更するコマンドには`--dry-run`を付けられます。何が起きるかを表示するだけで、実際には変更しません。
- プロジェクトをGitで管理していれば、エージェントが変更したところをすべて確認でき、元に戻すこともできます。
