# Built on open source

Lanti is made possible by many open source projects, whose authors share their work for anyone to use and build on. This page names the projects we owe the most, and says what each one does in Lanti. To everyone who has written, tested, translated or repaired something in them: thank you.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) is the PDF reader that Lanti is built on. Showing pages, highlighting, filling in forms, signing and recognising text in scans are mostly its work. We added the library around it, and we keep taking in its improvements. Thank you to Anomaly and to everyone who has contributed to Darkline, for making such a good reader and giving it away.

## Zotero {#zotero}

[Zotero](https://www.zotero.org) has shown for many years that a reference manager can be free, open and made for researchers. Without it there would be no Lanti:

- The code that looks up bibliographic data, and that reads and writes reference files, is ported from Zotero’s.
- The Lanti Connector, our browser extension, is a modified [Zotero Connector](https://github.com/zotero/zotero-connectors).
- The extension knows hundreds of sites because of [Zotero’s translators](https://github.com/zotero/translators), which their many authors have written and kept working as those sites changed.
- When Lanti can’t identify a PDF by itself, it asks Zotero’s recognition service.

Thank you to the Zotero team and to every author of a translator. Lanti is a project of its own: Zotero’s team doesn’t make or endorse it.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) draws everything you see in the app: windows, lists, text, buttons and motion. Because of it, one set of code makes the app for macOS, Windows and Linux. Rune comes from Anomaly too, so we thank them twice.

## More projects inside Lanti {#more}

| Project | What it does in Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Reads PDF files and works out what is on each page |
| [Vello](https://github.com/linebender/vello) | Draws the pages, on the graphics card or the processor |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) and [ICU4X](https://github.com/unicode-org/icu4x) | Find fonts and lay out text in the world’s scripts |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) and [RTen](https://github.com/robertknight/rten) | The models that recognise text in scans, and what runs them |
| [Oxc](https://github.com/oxc-project/oxc) and [PsychoScript](https://github.com/anomalyco/psychoscript) | Run the scripts inside PDF forms |
| [RustCrypto](https://github.com/RustCrypto) and [rustls](https://github.com/rustls/rustls) | Digital signatures and secure connections |
| [Citation Style Language](https://citationstyles.org), the [Chinese Zotero community](https://github.com/zotero-chinese/styles) and [citeproc-js](https://github.com/Juris-M/citeproc-js) | The citation styles, and the code that writes in them, which is ported from citeproc-js |
| [SQLite](https://sqlite.org) | Reads your Zotero library when you import it, and remembers where you stopped reading |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Turns Chinese into pinyin, for search and citation keys |
| [Fluent](https://projectfluent.org) | Keeps the app’s words in 15 languages |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) and [Liberation](https://github.com/liberationfonts/liberation-fonts) | Fonts for this website and for text you edit in a PDF |

## And hundreds more {#everyone}

Lanti is written in [Rust](https://github.com/rust-lang/rust) and uses hundreds of other open source libraries, many of them looked after by one or two people in their spare time. We can’t name them all here, but the app does: open “About Lanti” and choose “Acknowledgements”. Every download also carries their licences in full.

## Passing it on {#licence}

Lanti is open source too, under the [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE) licence. You may use it, read its code, change it and share it; if you share a changed version, share its code on the same terms.

If Lanti is useful to you, part of the thanks belongs to the projects on this page. Many of them welcome bug reports, translations, code or donations.
