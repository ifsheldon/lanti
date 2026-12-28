# الحفظ من المتصفح

افتح صفحة ورقة بحثية في Chrome أو Edge أو Safari أو Firefox، وانقر زر الإضافة، وأكّد مكان الحفظ. تصبح الورقة في مكتبتك، ويلحق بها ملف PDF.

## تثبيت الإضافة {#install}

- **متصفح Chrome:** ثبّتها من [سوق Chrome الإلكتروني](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **متصفح Edge:** ثبّتها من [الوظائف الإضافية من Microsoft Edge](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **متصفح Safari:** تأتي الإضافة مع Lanti لنظام macOS. افتح Lanti مرة واحدة، ثم حدّدها في إعدادات Safari، ضمن «الملحقات». يلزمك Safari 18.4 أو أحدث.

يضع Chrome وEdge الإضافات الجديدة خلف أيقونة قطعة الأحجية في شريط الأدوات. ثبّتها في الشريط من هناك ليبقى زرها ظاهرًا.

**متصفح Firefox:** ليست الإضافة في المتجر بعد. في الوقت الحالي، ابنِها من [الشيفرة المصدرية](https://github.com/ifsheldon/lanti/tree/lanti/extension). يلزمك Node.js و`jq` و`rsync` و`rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

تجد الناتج في `target/extension/firefox`. افتح `about:debugging`، واختر «Firefox هذا»، ثم انقر «حمّل إضافة مؤقتا…» واختر `manifest.json` في هذا المجلد. وعليك تحميلها من جديد كلما أعدت تشغيل Firefox.

## حفظ ورقة {#save}

1. في صفحة الورقة، انقر زر الإضافة.
2. تحقق من الورقة ومن المجموعة التي ستوضع فيها. ويمكنك اختيار مجموعة أخرى أو إضافة وسوم إن أردت.
3. انقر «حفظ»، أو اضغط Return.

لا يُكتب شيء قبل أن تحفظ. ويلغي مفتاح Esc العملية.

في Chrome وEdge، عند نقر الزر أول مرة، تسألك الإضافة هل تسمح لها بقراءة الصفحات التي تزورها. ولا تقرأ شيئًا حتى توافق.

تذهب الورقة إلى آخر مشروع ومجموعة استخدمتهما في Lanti. وإن لم يكن Lanti مفتوحًا، سألتك الإضافة هل تريد فتحه.

وعندما يكون ملف PDF مفتوحًا وحده في Firefox، يُعرض ذلك كله في نافذة صغيرة منفصلة.

## حفظ عدة أوراق دفعة واحدة {#several}

في صفحة نتائج بحث أو فهرس محتويات مجلة، يعرض الزر قائمة بالأوراق الموجودة فيها. حدّد ما تريده منها. وتظهر علامة على ما هو موجود في مكتبتك بالفعل.

## الأوراق الموجودة لديك {#duplicates}

تخبرك الإضافة بذلك وتترك لك الاختيار: إضافة ملف PDF أو استبداله، أو أخذ الإصدار الأحدث، أو الاحتفاظ بكليهما، أو حفظ نسخة أخرى، أو ترك كل شيء كما هو.

## صفحات الويب العادية {#pages}

إذا لم تكن في الصفحة ورقة تستطيع الإضافة قراءتها، فاختر «حفظ كصفحة ويب» للاحتفاظ بعنوانها ورابطها والتاريخ. لا يحفظ Lanti لقطات من صفحات الويب.

## الحفظ دون فتح النافذة {#background}

فعّل «البقاء في الخلفية» في «الإعدادات › عام». عندها يمكنك الحفظ من المتصفح حتى بعد إغلاق نافذة Lanti. ويبدأ Lanti عند تسجيل دخولك، وتظهر له أيقونة في شريط القوائم أو علبة النظام يمكنك إنهاؤه منها.

## إلى جانب إضافة Zotero {#with-zotero}

إضافة Lanti مبنية على إضافة Zotero وتعرف المواقع نفسها. وتستخدم كل منهما منفذًا مختلفًا، لذا يمكنك تثبيتهما معًا.
