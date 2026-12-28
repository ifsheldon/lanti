# 引用スタイル

引用スタイルは、引用と参考文献リストの見た目を決めるものです。APA、IEEE、Nature、GB/T 7714、投稿先の雑誌が指定するものなど、Lantiには11,000以上のスタイルが入っています。インストールは不要で、オフラインでも使えます。

## スタイルを探す {#find}

スタイルを選ぶ画面で、`JAMA`、`7714`、`nature`のように名前の一部を入力します。選択した論文が、本文中の引用も参考文献リストもすぐにそのスタイルで表示されるので、目的のものかどうかがひと目でわかります。

引用の形式（著者と年、番号、脚注）や分野で絞り込むこともできます。ほかの雑誌と同じスタイルを使う雑誌も多く、どれと同じかが一覧に書かれています。言語はいちばん下で選びます。スタイル自体に言語が決められている場合は変えられません。

コマンドラインでは：

```sh
lanti lib style search jama
```

各行の先頭がスタイルのidです。`--style`にはこれを指定します。

## 参考文献リストを作る {#bibliography}

選択した論文かコレクションを右クリックして、参考文献リストを作成します。プロジェクト全体のリストも作れます。全体を確かめてから、コピー、プリント、またはRTF、HTML、Markdownでの保存ができます。RTFはWordやLibreOfficeで開けます。年が入っていない論文には印が付き、クリックすると補えます。

すばやくコピーするには、論文を選択して、参考文献リストなら⇧⌘C（Ctrl+Shift+C）、引用なら⌥⌘C（Alt+Shift+C）を押し、書いている文章にペーストします。斜体もそのまま残ります。普段使うスタイルは設定で選びます。

ペーストしたものは自動では変わりません。あとで別の論文を引用したら、参考文献リストをもう一度コピーしてください。

コマンドラインでもできます：

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

1つ目はプロジェクト全体の参考文献リストをファイルに書き出し、2つ目は`(Vaswani et al., 2017, p. 5)`と出力します。ほかの使い方は[コマンドライン](/ja/docs/cli/#cite)をご覧ください。

## プロジェクトで1つのスタイルを使う {#project}

参考文献リストを作るときにスタイルを選び、プレビューの下の「このプロジェクトではいつもこれを使う」にチェックを入れます。すると、一緒に作業する全員が同じ形の引用を得られます。チェックボックスの横にあるのが、プロジェクトフォルダの`lanti.toml`に書かれる行です：

```toml
style = "ieee"
```

取り消すことも、あとでチェックを外すこともできます。

自分で追加したスタイルは、ほかの人が持っていないので、ファイルとしてプロジェクトにも入ります。Lantiに付属するスタイルには、もう1つ「スタイルのファイルもプロジェクトに入れる」というチェックボックスがあります。チェックを入れると、`lanti.toml`には`ieee.csl`のようなファイル名が書かれ、Lantiに新しい版が入っても、スタイルは今のまま変わりません。

コマンドラインでもできます：

```sh
lanti lib style set ieee
lanti lib style set apa --locale ja-JP
lanti lib style unset
```

`--locale`は言語です。`--copy`はスタイルのファイルもプロジェクトに入れ、`--dry-run`は何が変わるかを示すだけです。

`lanti.toml`に自分で書いてもかまいません。`style`にはスタイルのidか、プロジェクトフォルダにある`.csl`ファイル、`locale`には言語を書きます。プロジェクトのスタイルが使えないとき、または自分しか持っていないときは、`lanti lib check`が知らせます。

## 中国語と英語のGB/T 7714 {#gbt7714}

`7714`で検索し、名前に「双语」（2言語）とあるスタイルを選びます。2025年版と2015年版があり、それぞれに番号、著者と年、注の3種類があります。中国語の文献には「等」、英語の文献には「et al.」が付きます：

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lantiはタイトルから言語を判断します。

## 自分のスタイルを追加する {#own}

雑誌や大学から`.csl`ファイルを受け取ったら、スタイルを選ぶウインドウにドロップするか、一覧のいちばん下から追加します。ファイルに間違いがあれば、何が何行目で間違っているかをLantiが示します。

コマンドラインでは、ファイルかWebアドレスを指定します：

```sh
lanti lib style add my-journal.csl
```

同じidのスタイルを追加すると、前に追加したものと置き換わります。`lanti lib style list`で、追加したスタイルを一覧できます。2010年より前の古い形式のスタイルは使えません。

## スタイルを変更する {#change}

`.csl`はプレーンテキストのファイルなので、どのテキストエディタでも変更できますし、エージェントに頼むこともできます。まず、目的のものに近いスタイルを探します。すべてGitHubにあり、[CSLプロジェクト](https://github.com/citation-style-language/styles)と[中国語圏のZoteroコミュニティ](https://github.com/zotero-chinese/styles)が公開しています。別の名前で保存し、中の`<title>`と`<id>`も変えておくと、元のスタイルも残ります。ファイルに書ける内容は[CSLのドキュメント](https://docs.citationstyles.org)で説明されています。

変更するたびに、ファイルを確認して結果を見ます：

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check`は、すべての間違いを行番号付きで示します：

```text
my-journal.csl:7: there is no variable titel; is it title?
```

できあがったら、Lantiに追加するか、プロジェクトフォルダに置いて`lanti.toml`に名前を書きます。

## スタイルを作っている人たち {#authors}

スタイルは、[Citation Style Languageプロジェクト](https://citationstyles.org)と中国語圏のZoteroコミュニティが作っているものです。大勢の作者が[CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/)ライセンスで公開しています。すべての作者に感謝します。

雑誌名の略記は、MEDLINEの雑誌リストと、[ISSN国際センター](https://www.issn.org)が管理するList of Title Word Abbreviations（LTWA）によるものです。両者にも感謝します。
