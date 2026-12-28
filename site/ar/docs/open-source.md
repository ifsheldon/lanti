# مبني على المصادر المفتوحة

وُجد Lanti بفضل مشاريع كثيرة مفتوحة المصدر، يشارك مؤلفوها عملهم ليستخدمه أي شخص ويبني عليه. تذكر هذه الصفحة المشاريع التي ندين لها بأكبر الفضل، وما يفعله كل منها في Lanti. إلى كل من كتب شيئًا فيها أو اختبره أو ترجمه أو أصلحه: شكرًا.

## Darkline {#darkline}

‏[Darkline](https://github.com/anomalyco/darkline) هو قارئ PDF الذي بُني عليه Lanti. عرض الصفحات والتمييز وملء النماذج والتوقيع والتعرّف على النص في المستندات الممسوحة ضوئيًا هي في معظمها من عمله. أضفنا المكتبة حوله، وما زلنا نأخذ تحسيناته. شكرًا لـ Anomaly ولكل من ساهم في Darkline على قارئ بهذه الجودة، وعلى إتاحته للجميع.

## Zotero {#zotero}

يُثبت [Zotero](https://www.zotero.org) منذ سنوات طويلة أن برنامج إدارة المراجع يمكن أن يكون حرًا ومفتوحًا ومصنوعًا للباحثين. ولولاه لما وُجد Lanti:

- الشيفرة التي تبحث عن البيانات الببليوغرافية، وتقرأ ملفات المراجع وتكتبها، منقولة عن شيفرة Zotero.
- إضافة المتصفح الخاصة بنا، Lanti Connector، نسخة معدّلة من [Zotero Connector](https://github.com/zotero/zotero-connectors).
- تعرف الإضافة مئات المواقع بفضل [translators الخاصة بـ Zotero](https://github.com/zotero/translators)، التي كتبها مؤلفون كثيرون وظلوا يصلحونها كلما تغيّرت تلك المواقع.
- عندما لا يستطيع Lanti التعرّف على ملف PDF بنفسه، يسأل خدمة التعرّف التابعة لـ Zotero.

شكرًا لفريق Zotero ولجميع مؤلفي translators هؤلاء. أما Lanti فمشروع مستقل: لم يصنعه فريق Zotero ولم يعتمده.

## Rune {#rune}

يرسم [Rune](https://github.com/anomalyco/rune) كل ما تراه في التطبيق: النوافذ والقوائم والنصوص والأزرار والحركة. وبفضله تنتج شيفرة واحدة التطبيق لأنظمة macOS وWindows وLinux. وRune من Anomaly أيضًا، لذلك نشكرهم مرتين.

## مشاريع أخرى داخل Lanti {#more}

| المشروع | ما يفعله في Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | يقرأ ملفات PDF ويحدد ما في كل صفحة |
| [Vello](https://github.com/linebender/vello) | يرسم الصفحات ببطاقة الرسومات أو بالمعالج |
| [Parley](https://github.com/linebender/parley)‏، [HarfRust](https://github.com/harfbuzz/harfrust) و[ICU4X](https://github.com/unicode-org/icu4x) | تجد الخطوط وترتّب النصوص بكتابات العالم المختلفة |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) و[RTen](https://github.com/robertknight/rten) | النماذج التي تتعرّف على النص في المستندات الممسوحة ضوئيًا، وما يشغّلها |
| [Oxc](https://github.com/oxc-project/oxc) و[PsychoScript](https://github.com/anomalyco/psychoscript) | يشغّلان البرامج النصية داخل نماذج PDF |
| [RustCrypto](https://github.com/RustCrypto) و[rustls](https://github.com/rustls/rustls) | التوقيعات الرقمية والاتصالات الآمنة |
| [Citation Style Language](https://citationstyles.org) و[مجتمع Zotero الصيني](https://github.com/zotero-chinese/styles) و[citeproc-js](https://github.com/Juris-M/citeproc-js) | أنماط الاستشهاد، والشيفرة التي تطبّقها، وهي منقولة عن citeproc-js |
| [SQLite](https://sqlite.org) | يقرأ مكتبة Zotero عند استيرادها، ويتذكر أين توقفت عن القراءة |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | يحوّل الصينية إلى بينيين للبحث ومفاتيح الاستشهاد |
| [Fluent](https://projectfluent.org) | يدير نصوص التطبيق بـ 15 لغة |
| [Inter](https://rsms.me/inter/)‏، [Noto Sans CJK](https://github.com/notofonts/noto-cjk) و[Liberation](https://github.com/liberationfonts/liberation-fonts) | خطوط هذا الموقع والنصوص التي تعدّلها في ملف PDF |

## ومئات غيرها {#everyone}

كُتب Lanti بلغة [Rust](https://github.com/rust-lang/rust)، ويستخدم مئات المكتبات الأخرى مفتوحة المصدر، وكثير منها يعتني به شخص أو شخصان في وقت فراغهما. لا يمكننا ذكرها كلها هنا، لكن التطبيق يذكرها: افتح «حول Lanti» واختر «شكر وتقدير». ويتضمن كل إصدار أيضًا نصوص تراخيصها كاملة.

## لنشارك بدورنا {#licence}

‏Lanti أيضًا مفتوح المصدر، برخصة [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). يمكنك استخدامه وقراءة شيفرته وتعديلها ومشاركتها. وإذا شاركت نسخة معدّلة، فشارك شيفرتها بالشروط نفسها.

إذا كان Lanti مفيدًا لك، فجزء من الشكر يعود إلى المشاريع في هذه الصفحة. كثير منها يرحّب بالإبلاغ عن الأخطاء وبالترجمة والشيفرة والتبرعات.
