# Saving from the browser

Open a paper’s page in Chrome, Edge, Safari or Firefox, click the extension and confirm where it goes. The paper is in your library, and its PDF follows.

## Install the extension {#install}

- **Chrome:** install it from the [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge:** install it from [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari:** it comes with Lanti for macOS. Open Lanti once, then tick it in Safari’s settings, under Extensions. You need Safari 18.4 or later.

Chrome and Edge keep new extensions behind the puzzle piece in the toolbar. Pin this one there to keep its button in sight.

**Firefox:** the extension isn’t in the store yet. For now, build it from the [source](https://github.com/ifsheldon/lanti/tree/lanti/extension). You need Node.js, `jq`, `rsync` and `rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

The result is in `target/extension/firefox`. Open `about:debugging`, choose “This Firefox”, click “Load Temporary Add-on” and choose `manifest.json` in that folder. You’ll need to load it again after restarting Firefox.

## Save a paper {#save}

1. On the paper’s page, click the extension’s button.
2. Check the paper and the collection it goes to. Pick another collection or add tags if you like.
3. Click “Save”, or press Return.

Nothing is written until you save. Esc cancels.

In Chrome and Edge, the first time you click the button it asks whether the extension may read the pages you visit. Until you agree, it reads nothing.

The paper goes to the project and collection you last used in Lanti. If Lanti isn’t open, the extension asks whether to open it.

When a PDF is open by itself in Firefox, all this is asked in a small separate window.

## Save several at once {#several}

On a page of search results or a journal’s table of contents, the button lists the papers on it. Tick the ones you want. Those in your library already are marked.

## Papers you already have {#duplicates}

The extension tells you and lets you choose: add or replace the PDF, take the newer version, keep both, save another copy, or leave everything as it is.

## Ordinary web pages {#pages}

If a page has no paper on it that the extension can read, choose “Save as a web page” to keep its title, address and the date. Lanti doesn’t save snapshots of web pages.

## Save without opening the window {#background}

Turn on “Stay in the background” under “Settings › General”. You can then save from the browser after closing Lanti’s window. It starts when you log in, with an icon in the menu bar or system tray that you can quit it from. On a Linux desktop that doesn’t show tray icons, such as GNOME without an extension for them, Lanti still closes with its last window.

## Alongside Zotero’s extension {#with-zotero}

Lanti’s extension is built on Zotero’s and knows the same sites. The two use different ports, so you can have both installed.
