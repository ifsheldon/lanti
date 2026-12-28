# Создано на открытом коде

Lanti появился благодаря множеству открытых проектов. Их авторы делятся своей работой, чтобы каждый мог пользоваться ею и развивать её дальше. На этой странице названы проекты, которым мы обязаны больше всего, и сказано, что каждый из них делает в Lanti. Всем, кто что-то в них написал, проверил, перевёл или исправил: спасибо.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) — программа для чтения PDF, на которой построен Lanti. Показ страниц, выделение текста, заполнение форм, подписи и распознавание текста в сканах — в основном её заслуга. Мы добавили вокруг неё библиотеку и продолжаем переносить к себе её улучшения. Спасибо Anomaly и всем, кто участвовал в создании Darkline, за такую хорошую программу и за то, что она досталась всем.

## Zotero {#zotero}

[Zotero](https://www.zotero.org) уже много лет показывает, что менеджер литературы может быть свободным, открытым и сделанным для исследователей. Без него не было бы и Lanti:

- Код, который ищет библиографические данные, читает и записывает файлы ссылок, перенесён из Zotero.
- Lanti Connector, наше расширение для браузера, — это изменённый [Zotero Connector](https://github.com/zotero/zotero-connectors).
- Расширение знает сотни сайтов благодаря [трансляторам Zotero](https://github.com/zotero/translators). Их написало множество авторов, которые снова и снова чинили их, когда сайты менялись.
- Если Lanti не может определить PDF сам, он обращается к службе распознавания Zotero.

Спасибо команде Zotero и каждому автору транслятора. Lanti — самостоятельный проект: команда Zotero его не создаёт и не одобряла.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) рисует всё, что вы видите в приложении: окна, списки, текст, кнопки и анимацию. Благодаря ему из одного кода получается приложение для macOS, Windows и Linux. Rune тоже создан в Anomaly, поэтому мы благодарим их дважды.

## Другие проекты внутри Lanti {#more}

| Проект | Что он делает в Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Читает файлы PDF и определяет, что находится на каждой странице |
| [Vello](https://github.com/linebender/vello) | Рисует страницы на видеокарте или процессоре |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) и [ICU4X](https://github.com/unicode-org/icu4x) | Находят шрифты и верстают текст на письменностях всего мира |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) и [RTen](https://github.com/robertknight/rten) | Модели, которые распознают текст в сканах, и то, что их запускает |
| [Oxc](https://github.com/oxc-project/oxc) и [PsychoScript](https://github.com/anomalyco/psychoscript) | Выполняют скрипты внутри форм PDF |
| [RustCrypto](https://github.com/RustCrypto) и [rustls](https://github.com/rustls/rustls) | Цифровые подписи и защищённые соединения |
| [Citation Style Language](https://citationstyles.org), [китайское сообщество Zotero](https://github.com/zotero-chinese/styles) и [citeproc-js](https://github.com/Juris-M/citeproc-js) | Стили цитирования и код, который их применяет, перенесённый из citeproc-js |
| [SQLite](https://sqlite.org) | Читает вашу библиотеку Zotero при импорте и помнит, где вы остановились в чтении |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Переводит китайский текст в пиньинь для поиска и ключей цитирования |
| [Fluent](https://projectfluent.org) | Хранит тексты приложения на 15 языках |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) и [Liberation](https://github.com/liberationfonts/liberation-fonts) | Шрифты этого сайта и текста, который вы правите в PDF |

## И ещё сотни {#everyone}

Lanti написан на [Rust](https://github.com/rust-lang/rust) и использует сотни других открытых библиотек. Многие из них поддерживают один-два человека в свободное время. Здесь всех не назвать, но в приложении они есть: откройте «О программе Lanti» и выберите «Благодарности». Полные тексты их лицензий есть и в каждом загружаемом файле.

## Передаём дальше {#licence}

Lanti тоже открыт, по лицензии [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Вы можете пользоваться им, читать его код, менять его и делиться им. Если делитесь изменённой версией, откройте её код на тех же условиях.

Если Lanti вам полезен, часть благодарности принадлежит проектам с этой страницы. Многие из них рады сообщениям об ошибках, переводам, коду и пожертвованиям.
