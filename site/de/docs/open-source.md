# Auf Open Source gebaut

Lanti ist nur dank vieler Open-Source-Projekte möglich, deren Autorinnen und Autoren ihre Arbeit für alle zum Verwenden und Weiterentwickeln freigeben. Diese Seite nennt die Projekte, denen wir am meisten verdanken, und sagt, was jedes in Lanti tut. An alle, die dort etwas geschrieben, getestet, übersetzt oder repariert haben: Danke.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) ist der PDF-Reader, auf dem Lanti aufbaut. Dass Lanti Seiten anzeigt, Text markiert, Formulare ausfüllt, signiert und Text in Scans erkennt, ist größtenteils sein Verdienst. Wir haben die Bibliothek darum herum gebaut und übernehmen laufend seine Verbesserungen. Danke an Anomaly und an alle, die zu Darkline beigetragen haben, für einen so guten Reader und dafür, dass sie ihn verschenken.

## Zotero {#zotero}

[Zotero](https://www.zotero.org) zeigt seit vielen Jahren, dass eine Literaturverwaltung frei, offen und für Forschende gemacht sein kann. Ohne Zotero gäbe es Lanti nicht:

- Der Code, der bibliografische Daten nachschlägt und Literaturdateien liest und schreibt, ist von Zotero portiert.
- Der Lanti Connector, unsere Browser-Erweiterung, ist ein veränderter [Zotero Connector](https://github.com/zotero/zotero-connectors).
- Die Erweiterung kennt Hunderte Websites dank der [Translators von Zotero](https://github.com/zotero/translators). Ihre vielen Autorinnen und Autoren haben sie geschrieben und immer wieder angepasst, wenn sich die Websites änderten.
- Wenn Lanti ein PDF nicht selbst zuordnen kann, fragt es den Erkennungsdienst von Zotero.

Danke an das Zotero-Team und an alle, die einen Translator geschrieben haben. Lanti ist ein eigenständiges Projekt: Es stammt nicht vom Zotero-Team und wird von ihm nicht unterstützt.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) zeichnet alles, was du in der App siehst: Fenster, Listen, Text, Schaltflächen und Animationen. Dank Rune entsteht aus einem einzigen Code die App für macOS, Windows und Linux. Auch Rune kommt von Anomaly, also danken wir ihnen gleich zweimal.

## Weitere Projekte in Lanti {#more}

| Projekt | Was es in Lanti tut |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Liest PDF-Dateien und ermittelt, was auf jeder Seite steht |
| [Vello](https://github.com/linebender/vello) | Zeichnet die Seiten, auf der Grafikkarte oder dem Prozessor |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) und [ICU4X](https://github.com/unicode-org/icu4x) | Finden Schriften und setzen Text in den Schriftsystemen der Welt |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) und [RTen](https://github.com/robertknight/rten) | Die Modelle, die Text in Scans erkennen, und das Programm, das sie ausführt |
| [Oxc](https://github.com/oxc-project/oxc) und [PsychoScript](https://github.com/anomalyco/psychoscript) | Führen die Skripte in PDF-Formularen aus |
| [RustCrypto](https://github.com/RustCrypto) und [rustls](https://github.com/rustls/rustls) | Digitale Signaturen und sichere Verbindungen |
| [Citation Style Language](https://citationstyles.org), die [chinesische Zotero-Community](https://github.com/zotero-chinese/styles) und [citeproc-js](https://github.com/Juris-M/citeproc-js) | Die Zitierstile und der Code, der danach formatiert, portiert von citeproc-js |
| [SQLite](https://sqlite.org) | Liest beim Import deine Zotero-Bibliothek und merkt sich, wo du aufgehört hast zu lesen |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Wandelt Chinesisch in Pinyin um, für Suche und Zitierschlüssel |
| [Fluent](https://projectfluent.org) | Verwaltet die Texte der App in 15 Sprachen |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) und [Liberation](https://github.com/liberationfonts/liberation-fonts) | Schriften für diese Website und für Text, den du in einem PDF bearbeitest |

## Und Hunderte mehr {#everyone}

Lanti ist in [Rust](https://github.com/rust-lang/rust) geschrieben und nutzt Hunderte weitere Open-Source-Bibliotheken, viele davon von ein oder zwei Menschen in ihrer Freizeit gepflegt. Hier können wir nicht alle nennen, die App tut es: Öffne „Über Lanti“ und wähle „Danksagungen“. Zu jeder Version gehören außerdem ihre vollständigen Lizenzen.

## Weitergeben {#licence}

Auch Lanti ist Open Source, unter der Lizenz [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Du darfst es verwenden, seinen Code lesen, ändern und weitergeben. Wenn du eine geänderte Version weitergibst, gib ihren Code unter denselben Bedingungen weiter.

Wenn Lanti dir nützt, gilt ein Teil des Danks den Projekten auf dieser Seite. Viele freuen sich über Fehlerberichte, Übersetzungen, Code oder Spenden.
