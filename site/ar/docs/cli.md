# سطر الأوامر

يكاد الأمر `lanti` يستطيع كل ما يفعله التطبيق بمكتبتك، دون فتح نافذة. لتثبيته انظر [العمل مع الوكلاء](/ar/docs/agents/#setup)، أو انظر [البدء مع Lanti](/ar/docs/#cli-only) لتثبيت الأمر دون التطبيق.

كل أمر يشرح نفسه، مثل `lanti lib add --help`. ويعرض `lanti --help` الأوامر كلها.

## إنشاء مشروع {#init}

```sh
cd my-research
lanti lib init --gitignore
```

بعد ذلك تستخدم الأوامر التي تشغّلها في هذا المجلد، أو في أي مجلد تحته، هذا المشروع، كما في Git تقريبًا. ومن مكان آخر، حدّده بالخيار `--project FOLDER`. أما `--global` فيعني مكتبتك الرئيسية.

## مكتبتك {#library}

| الأمر | ما يفعله |
|---|---|
| `lanti lib add WHAT…` | إضافة أوراق: ملفات PDF أو ملفات EPUB أو معرّفات DOI أو معرّفات arXiv أو أرقام ISBN أو روابط أو ملفات مراجع |
| `lanti lib list` | عرض الأوراق، حسب المجموعة أو الوسم أو المؤلف أو مكان النشر أو التاريخ أو حالة القراءة وغيرها إن أردت |
| `lanti lib search WORDS…` | البحث في العناوين والمؤلفين والمحررين والسنوات وأماكن النشر والناشرين والوسوم ومفاتيح الاستشهاد |
| `lanti lib show KEY` | كل شيء عن ورقة واحدة |
| `lanti lib shelf` | رف القراءة: ما تقرؤه وما هو جديد |
| `lanti lib bib` | ‏BibTeX للمشروع كله، أو للأوراق المذكورة فقط؛ ولصيغة أخرى استخدم `--to ris` أو `csl-json` أو `endnote-xml`؛ و`--without abstract` يستبعد حقلًا |
| `lanti lib fetch` | تنزيل ملفات PDF غير الموجودة على هذا الكمبيوتر والتحقق منها |
| `lanti lib complete KEY` | البحث مرة أخرى عن عنصر بحاجة إلى إكمال |
| `lanti lib rename OLD NEW` | تغيير مفتاح استشهاد |
| `lanti lib move KEY… --collection PATH` | النقل إلى مجموعة أخرى أو مشروع آخر |
| `lanti lib copy KEY… --collection PATH` | إنشاء نسخة مستقلة |
| `lanti lib link KEY… --collection PATH` | إضافة رابط في مجموعة أخرى |
| `lanti lib unlink KEY… --collection PATH` | الإخراج من مجموعة دون حذف |
| `lanti lib delete KEY…` | نقل أوراق أو مجموعات إلى سلة المهملات |
| `lanti lib tag add TAG KEY…` | إضافة وسم إلى عدة أوراق؛ و`tag rename` و`tag remove` لتغيير وسم |
| `lanti lib relate KEY KEY…` | إنشاء صلة بين أوراق؛ و`unrelate` لإزالتها |
| `lanti lib merge KEY KEY…` | دمج نسخ الورقة الواحدة |
| `lanti lib collection rename PATH NAME` | إعادة تسمية مجموعة، وتتبعها الروابط المؤدية إليها |
| `lanti lib relocate KEY` | العثور من جديد على مواضع التعليقات التوضيحية بعد تغيّر ملف PDF |
| `lanti lib export KEY --pdf -o FILE` | تصدير ملف PDF مع تعليقاته التوضيحية |
| `lanti lib import zotero` | الاستيراد من Zotero |
| `lanti lib import folder DIR` | نسخ كل ملفات PDF وEPUB الموجودة في مجلد، وتصبح مجلداته مجموعات |
| `lanti lib connector` | استقبال الأوراق من إضافة المتصفح دون التطبيق |
| `lanti lib check` | فحص المشروع بحثًا عن مشكلات |

مع `lib search`، اكتب الكلمات المتعددة دون علامات تنصيص: `lanti lib search attention vaswani`.

ويمكن كتابة مفتاح الاستشهاد `KEY` أو `@KEY`.

بعض الأمثلة:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## ملفات المراجع {#ref-files}

ملف `.bib` أو RIS أو ملف مراجع آخر وحده، دون مشروع.

| الأمر | ما يفعله |
|---|---|
| `lanti lib file show FILE` | عرض ما فيه |
| `lanti lib file convert FILE -o OUT.ris` | كتابته بصيغة BibTeX أو RIS أو CSL JSON أو EndNote XML، مع ذكر ما يضيع |
| `lanti lib file rekey FILE.bib` | إعطاء مدخلاته مفاتيح استشهاد على طريقة Lanti؛ والخيار `--dry-run` يعرضها فقط |
| `lanti lib file edit FILE.bib KEY --set year=2017` | تغيير حقل واحد، ولا شيء غيره في الملف |
| `lanti lib file duplicates FILE` | الأوراق التي ترد فيه أكثر من مرة |
| `lanti default-app` | التطبيق الذي يفتح ملفات PDF وملفات المراجع؛ والخيار `--set bib,ris` يجعله Lanti (وعلى Windows تُفتح الإعدادات لتختار بنفسك) |

## الاستشهادات وقوائم المراجع {#cite}

أوراق من مكتبتك، مكتوبة بأحد [أنماط الاستشهاد](/ar/docs/styles/).

| الأمر | ما يفعله |
|---|---|
| `lanti lib cite KEY…` | الاستشهاد، مثل `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | قائمة مراجع هذه الأوراق، أو المشروع كله إذا لم تكتب مفاتيح |
| `lanti lib cite --collection PATH` | قائمة مراجع مجموعة |
| `lanti lib style search WORDS…` | البحث عن نمط باسمه؛ ويضيّق `--kind numeric` و`--field biology` البحث |
| `lanti lib style set STYLE` | تعيين نمط للمشروع؛ ويحدد `--locale` لغته، ويضع `--copy` ملفه في المشروع أيضًا |
| `lanti lib style unset` | إزالة نمط المشروع |
| `lanti lib style list` | الأنماط التي أضفتها |
| `lanti lib style add FILE` | إضافة نمط من ملف `.csl` أو من عنوان ويب |
| `lanti lib style remove ID` | نقل نمط أضفته إلى سلة المهملات |
| `lanti lib style check FILE` | بيان الأخطاء في ملف `.csl` وفي أي سطر هي |

دون `--style` يُستخدم نمط المشروع، وإن لم يوجد فنمط APA. ويحدد `--locale ar` اللغة.

لورقة واحدة، يذكر `--locator "p. 5"` الموضع، ويضيف `--prefix` و`--suffix` كلمات قبل الاستشهاد وبعده، ويحذف `--suppress-author` أسماء المؤلفين.

يكتب `-o` ملفًا: `.rtf` أو `.html` أو `.md` أو `.txt`. ودون ملف، اختر الصيغة باستخدام `--format`. ولا يُكتب عنوان ويب للمقالات التي لها أرقام صفحات، إلا إذا أضفت `--urls`.

## داخل الورقة {#pdf}

حيثما يقبل أمر ملف PDF، يدل `@KEY` على ورقة في مكتبتك. ويصلح مسار الملف أيضًا.

| الأمر | ما يفعله |
|---|---|
| `lanti text @KEY --pages 3-5` | استخراج النص |
| `lanti search @KEY "words"` | البحث في ورقة واحدة |
| `lanti grep "words" "refs/**/*.pdf"` | البحث في نصوص ملفات PDF كثيرة |
| `lanti outline @KEY` | جدول المحتويات |
| `lanti render @KEY --pages 1 -o page.png` | تحويل صفحة إلى صورة |
| `lanti annotate @KEY --quote "text"` | [تظليل جملة](/ar/docs/agents/#annotate) |
| `lanti annotations @KEY` | عرض التعليقات التوضيحية |
| `lanti annotate edit @KEY --id ID --text "…"` | تغيير نص تعليق توضيحي، أو لونه باستخدام `--color` |
| `lanti annotate delete @KEY --id ID` | حذف تعليق توضيحي |
| `lanti annotate export @KEY -o FILE.xfdf` | تصدير التعليقات التوضيحية |
| `lanti annotate import FILE --to @KEY` | استيراد التعليقات التوضيحية |
| `lanti takeoff @KEY --csv FILE.csv` | كتابة القياسات في جدول |
| `lanti ocr @KEY` | التعرّف على النص في ورقة ممسوحة ضوئيًا. على Linux، افتح أولًا ورقة ممسوحة ضوئيًا في التطبيق مرة واحدة، لتنزيل النماذج. وعلى Windows يجعل ذلك التعرّف أدق |

وهناك عشرات الأوامر الأخرى لملفات PDF عمومًا: الدمج، والتقسيم، والتدوير، والضغط، والتشفير، والتوقيع، وملء النماذج، ومقارنة إصدارين، وغير ذلك. انظر `lanti --help`. وهي لا تغيّر أبدًا ملف PDF في مكتبتك، ولا تكتب فوق الملفات التي يحفظها Lanti معه: استخدم `-o` للكتابة في ملف آخر.

## الإعدادات والسجلات {#paths}

يعرض `lanti paths` أماكن ملف الإعدادات والسجلات وقائمة مشاريعك، والمشروع الذي يقع فيه المجلد الحالي. أضف اسمًا لعرض مسار واحد، لاستخدامه في برنامج نصي:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## التحديث {#update}

الأمر الذي جاء مع التطبيق يُحدَّث معه. وإذا ثبّتّ الأمر وحده، فإن `lanti update` يستبدله بأحدث إصدار، أما `lanti update --check` فيخبرك فقط هل يوجد إصدار جديد.

## في البرامج النصية {#scripts}

- يعطيك `--json` الناتج بصيغة JSON. وعندها تأتي الأخطاء، ومنها الخيارات الخاطئة، بصيغة JSON على مخرج الخطأ القياسي، مع رمز للخطأ وتلميح في كثير من الأحيان.
- تقبل الأوامر التي تغيّر مكتبتك الخيار `--dry-run`، فيذكر ما سيحدث ولا يغيّر شيئًا.
- يصف `lanti schema lib-list` ناتج `lanti lib list`، وهكذا في بقية الأوامر، ويعرض `lanti commands --json` كل أمر وكل خيار وكل رمز خطأ.
- يقرأ `lanti batch` مهام كثيرة من المدخل القياسي وينفّذها في الوقت نفسه.
- لا تتوقف الأوامر أبدًا لطرح سؤال.

| رمز الخروج | المعنى |
|---|---|
| 0 | نجح الأمر |
| 1 | نُفّذ الأمر، والجواب «لا»: الورقة موجودة بالفعل أو يتعذّر التعرّف عليها، أو لم يعثر `grep` أو `lib style search` على شيء، أو لم يجد `lib cite` ما يستشهد به، أو وجد `lib check` أو `lib style check` أخطاء، أو كان التحويل مع `--strict` سيُضيع بيانات، أو تمت إعادة تسمية أو نقل أو حذف وتعذّر تصحيح رابط يؤدي إليه |
| 2 | خيارات خاطئة، أو لا يوجد مشروع أو عنصر أو مجموعة بهذا الاسم |
| 3 | تعذّرت قراءة ملف أو كتابته، أو ظل برنامج آخر يغيّر المشروع |
| 4 | ملف تالف أو غير مفهوم |
| 5 | تلزم كلمة سر |
| 6 | خطأ آخر |
| 7 | مشكلة في الماسح الضوئي |
| 8 | عطل في الشبكة أو في خدمة على الإنترنت |
