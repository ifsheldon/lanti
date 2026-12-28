# ブラウザから保存する

Chrome、Edge、Safari、Firefoxで論文のページを開き、拡張機能のボタンをクリックして保存先を確認します。これで論文がライブラリに入り、続けてPDFも保存されます。

## 拡張機能をインストールする {#install}

- **Chrome：** [Chrome ウェブストア](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip)からインストールします。
- **Edge：** [Microsoft Edge アドオン](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok)からインストールします。
- **Safari：** macOS版のLantiに付属しています。Lantiを一度開いてから、Safariの設定の「機能拡張」でチェックを付けてください。Safari 18.4以降が必要です。

ChromeとEdgeでは、新しい拡張機能はツールバーのパズルのアイコンの中に入ります。そこで固定しておくと、ボタンがいつも見えるようになります。

**Firefox：** まだストアでは公開していません。今のところは、[ソースコード](https://github.com/ifsheldon/lanti/tree/lanti/extension)からビルドしてください。Node.js、`jq`、`rsync`、`rsvg-convert`が必要です：

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

できあがったものは`target/extension/firefox`に入ります。`about:debugging`を開き、「この Firefox」を選びます。「一時的なアドオンを読み込む」をクリックし、そのフォルダの`manifest.json`を選択します。Firefoxを再起動したら、もう一度読み込む必要があります。

## 論文を保存する {#save}

1. 論文のページで、拡張機能のボタンをクリックします。
2. 論文と、保存先のコレクションを確認します。必要なら、別のコレクションを選んだり、タグを追加したりします。
3. 「保存」をクリックするか、Returnキーを押します。

保存するまでは、何も書き込まれません。Escキーでキャンセルできます。

ChromeとEdgeでは、ボタンを初めてクリックしたとき、開いたページの読み取りを許可するかどうかの確認が表示されます。同意するまでは、何も読み取りません。

保存先は、Lantiで最後に使ったプロジェクトとコレクションです。Lantiが開いていなければ、開くかどうかの確認が表示されます。

FirefoxでPDFだけを開いているときは、これらの確認は小さな別ウインドウに表示されます。

## まとめて保存する {#several}

検索結果や雑誌の目次のページでは、ボタンをクリックすると、ページにある論文の一覧が表示されます。保存したいものにチェックを付けてください。すでにライブラリにあるものには印が付きます。

## すでにある論文 {#duplicates}

すでにライブラリにある論文だとわかると、どうするかを選べます。PDFの追加や置き換え、新しいバージョンへの置き換え、両方を残す、別の項目として保存する、そのままにする、のいずれかです。

## 普通のウェブページ {#pages}

拡張機能が読み取れる論文がないページでは、「ウェブページとして保存」を選ぶと、タイトル、アドレス、日付を保存できます。ウェブページのスナップショットは保存しません。

## ウインドウを開かずに保存する {#background}

「設定 › 一般」の「バックグラウンドに常駐」をオンにすると、Lantiのウインドウを閉じたあとでも、ブラウザから保存できます。ログイン時に起動し、メニューバーまたはシステムトレイにアイコンが表示されます。終了するときも、このアイコンからできます。トレイアイコンを表示しないLinuxのデスクトップ（拡張機能を入れていないGNOMEなど）では、最後のウインドウを閉じるとLantiも終了します。

## Zoteroの拡張機能と一緒に使う {#with-zotero}

Lantiの拡張機能はZoteroのものをもとにしていて、対応するサイトも同じです。使うポートが違うので、両方をインストールしておけます。
