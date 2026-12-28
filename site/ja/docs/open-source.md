# オープンソースへの感謝

Lantiは、多くのオープンソースプロジェクトに支えられています。作者の皆さんは、誰でも使え、発展させられるように成果を公開しています。このページでは、特にお世話になっているプロジェクトと、それぞれがLantiで果たしている役割を紹介します。コードを書いた方、テストした方、翻訳した方、不具合を直した方、すべての皆さんに感謝します。

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline)は、Lantiの土台になっているPDFリーダーです。ページの表示、ハイライト、フォームの入力、署名、スキャンの文字認識は、大部分がDarklineの成果です。私たちはその周りに文献ライブラリを加え、今も改良を取り込み続けています。これほど優れたリーダーを作り、誰もが使えるようにしてくれたAnomalyとDarklineのすべての貢献者に感謝します。

## Zotero {#zotero}

[Zotero](https://www.zotero.org)は、文献管理ソフトが自由でオープンで、研究者のためのものになれることを、長年にわたって示してきました。Zoteroがなければ、Lantiもありませんでした。

- 書誌情報を調べるコードと、文献ファイルを読み書きするコードは、Zoteroから移植したものです。
- ブラウザ拡張機能のLanti Connectorは、[Zotero Connector](https://github.com/zotero/zotero-connectors)を改変したものです。
- 拡張機能が何百ものサイトに対応しているのは、[Zoteroのtranslator](https://github.com/zotero/translators)のおかげです。多くの作者が書き、サイトが変わるたびに直してきました。
- Lantiだけでは特定できないPDFは、Zoteroの認識サービスに問い合わせます。

Zoteroのチームと、translatorの作者の皆さんに感謝します。Lantiは独立したプロジェクトで、Zoteroのチームが開発したものでも、承認したものでもありません。

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune)は、ウインドウ、リスト、文字、ボタン、アニメーションなど、アプリで目にするものすべてを描いています。Runeのおかげで、1つのコードからmacOS、Windows、Linux用のアプリができます。RuneもAnomalyの作品なので、もう一度お礼を言わせてください。

## Lantiの中のそのほかのプロジェクト {#more}

| プロジェクト | Lantiでの役割 |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | PDFファイルを読み、各ページの内容を解釈する |
| [Vello](https://github.com/linebender/vello) | グラフィックカードまたはプロセッサでページを描く |
| [Parley](https://github.com/linebender/parley)、[HarfRust](https://github.com/harfbuzz/harfrust)、[ICU4X](https://github.com/unicode-org/icu4x) | フォントを探し、世界のさまざまな文字を組む |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR)、[RTen](https://github.com/robertknight/rten) | スキャンの文字を認識するモデルと、それを動かすプログラム |
| [Oxc](https://github.com/oxc-project/oxc)、[PsychoScript](https://github.com/anomalyco/psychoscript) | PDFフォームの中のスクリプトを実行する |
| [RustCrypto](https://github.com/RustCrypto)、[rustls](https://github.com/rustls/rustls) | 電子署名と安全な通信 |
| [Citation Style Language](https://citationstyles.org)、[Zotero中国語コミュニティ](https://github.com/zotero-chinese/styles)、[citeproc-js](https://github.com/Juris-M/citeproc-js) | 引用スタイルと、それに従って整形するコード（citeproc-jsから移植） |
| [SQLite](https://sqlite.org) | 読み込み時にZoteroのライブラリを読み、どこまで読んだかを覚えておく |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | 中国語をピンインに変換し、検索と引用キーに使う |
| [Fluent](https://projectfluent.org) | 15言語のアプリの文言を管理する |
| [Inter](https://rsms.me/inter/)、[Noto Sans CJK](https://github.com/notofonts/noto-cjk)、[Liberation](https://github.com/liberationfonts/liberation-fonts) | このサイトと、PDFで編集する文字のフォント |

## さらに何百ものプロジェクト {#everyone}

Lantiは[Rust](https://github.com/rust-lang/rust)で書かれ、ほかにも何百ものオープンソースのライブラリを使っています。その多くは、1人か2人が余暇に保守しているものです。ここにすべての名前は載せられませんが、アプリには載っています。「Lantiについて」を開き、「謝辞」を選んでください。ダウンロードしたファイルにも、ライセンスの全文が入っています。

## 次の人へ {#licence}

Lantiも[AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE)ライセンスのオープンソースです。使うことも、コードを読むことも、変更することも、共有することもできます。変更したものを共有するときは、そのコードも同じ条件で公開してください。

Lantiが役に立ったら、その感謝の一部はこのページのプロジェクトのものです。多くのプロジェクトが、不具合の報告、翻訳、コード、寄付を歓迎しています。
