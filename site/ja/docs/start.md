# はじめに

Lantiは、論文を集め、読み、引用するためのアプリです。このページでは、インストールから、最初の論文の追加、文のハイライト、自分の文章での引用までを順に説明します。

## インストール {#install}

[ダウンロードページ](/ja/download/)から入手できます。

- **macOS：** `.dmg`を開き、Lantiを「アプリケーション」にドラッグします。Appleシリコン搭載のMacと、macOS 13以降が必要です。
- **Windows：** インストーラを実行します。まだ署名がないため、Windowsの警告が表示されます。「詳細情報」をクリックし、「実行」をクリックしてください。インストールすると、エクスプローラーでPDFの最初のページが表示され、プレビューもできます。
- **Linux：** 下のコマンドを実行します。パッケージをダウンロードし、`sudo apt install ./FILE.deb`または`sudo dnf install ./FILE.rpm`でインストールすることもできます。Ubuntu 22.04、Debian 12、Fedora 35以降が必要です。

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

macOS版、Windows版、このコマンドで入れたLinux版は、自動でアップデートされます。Linuxのパッケージで入れた場合は、新しいバージョンが出ると通知されるので、自分でダウンロードしてください。

Windowsでは、PowerShellで次を実行してインストールすることもできます：

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

先に様子を見たい場合は、何もインストールせずに[ブラウザで試せます](/try/)。お試し版には短い小説と論文が1本ずつ入っています。自分の論文は追加できません。WebGPUに対応したブラウザが必要です。

## コマンドラインだけを使う {#cli-only}

アプリには`lanti`コマンドが付属しています。サーバーなど、アプリが要らない環境には、コマンドだけをインストールできます。

macOSとLinuxでは、ターミナルで次を実行します：

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Windowsでは、PowerShellで次を実行します：

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

管理者権限は必要ありません。MacはAppleシリコン搭載のものに限ります。Linuxはどのディストリビューションでも動きます。あとでアップデートするには、`lanti update`を実行します。

macOSとLinuxでは、コマンドは`~/.local/bin`に入ります。ターミナルで`lanti`が見つからない場合は、このフォルダを`PATH`に追加してください。

## 自分でビルドする {#build}

[rustup](https://rustup.rs)でRustをインストールします。Linuxでは`libxkbcommon-dev`も必要です。そのあと、次を実行します：

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

最後の行でアプリが開きます。コマンドは、同じフォルダにある`lanti`です。

## 初めて開いたとき {#first-launch}

最初にいくつか質問があります。Returnキーを押していくだけで先に進めます。どれもあとから設定で変更できます。

1. **名前。** 自分が付けた注釈に記録され、エージェントが付けた注釈と区別できます。空欄でもかまいません。
2. **見た目。** 言語、ライトかダークか、カラーを選びます。
3. **ライブラリの保存場所。** 変更しなければ、書類フォルダの中の`Lanti`フォルダになります。選んだフォルダにすでにライブラリがあれば、それをそのまま使います。PDFを自動で認識するかどうかもここで選びます。認識する場合は、[最初の数ページがZoteroのサービスに送信されます](/ja/docs/privacy/)。
4. **Zoteroのライブラリ。** このコンピュータにあれば、ここで[Lantiにコピー](/ja/docs/zotero/)できます。スキップして、あとから「ファイル」メニューで読み込むこともできます。
5. **システムとの連携。** PDFや、`.bib`と`.ris`のファイルをLantiで開くか、`lanti`コマンドとAIエージェント用スキルをインストールするかを選びます。macOSでは、バックグラウンドに常駐するかどうかも選びます。

## 最初の論文を追加する {#first-paper}

次のどの方法でも追加できます。

- PDFをウインドウにドラッグする。
- DOI、arXiv ID、論文のアドレスのどれかをコピーして、ライブラリでペーストする。
- ツールバーの「追加…」をクリックして入力する。

タイトル、著者、年などの情報は自動で取得されます。arXivから追加した論文には、PDFも付いてきます。

手元に論文がなければ、空のライブラリに表示される「サンプルの論文で試す」をクリックしてください。

![ライブラリ。左にコレクションとタグ、中央に論文、右に選択した論文の詳細](/pics/en-lib-light.webp)

## 読んで、ハイライトする {#read}

論文をダブルクリックすると開きます。文を選択し、ツールバーの「ハイライト」をクリックしてください。すぐに保存され、PDF自体は変わりません。

次に開いたときは、前回の続きから読めます。読んでいる途中の論文は[リーディングリスト](/ja/docs/read/#shelf)に並びます。

## 引用する {#cite}

ライブラリに戻って論文を選択し、右側の詳細で「BibTeX をコピー」か「引用キーをコピー」をクリックして、書いている文章にペーストします。プロジェクト全体をまとめて書き出すには、「ファイル › BibTeX を書き出す…」を選びます。詳しくは[引用する](/ja/docs/cite/)をご覧ください。

## 次に読むページ {#next}

- Zoteroを使っている方：[Zoteroからの移行](/ja/docs/zotero/)
- ワンクリックで論文を保存する：[ブラウザから保存する](/ja/docs/browser/)
- CodexやClaudeに手伝ってもらう：[AIエージェントと使う](/ja/docs/agents/)
- 複数のコンピュータで使う：[同期とバックアップ](/ja/docs/sync/)
