# ओपन सोर्स पर बना

Lanti कई ओपन सोर्स प्रोजेक्टों की बदौलत बन पाया है। उनके लेखक अपना काम सबके साथ बाँटते हैं, ताकि कोई भी उसे इस्तेमाल कर सके और आगे बढ़ा सके। इस पेज पर वे प्रोजेक्ट हैं जिनके हम सबसे ज़्यादा आभारी हैं, और यह भी कि Lanti में हर एक क्या करता है। जिन लोगों ने इनमें कुछ भी लिखा, जाँचा, अनुवाद किया या ठीक किया, उन सबको धन्यवाद।

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) वह PDF रीडर है जिस पर Lanti बना है। पेज दिखाना, हाइलाइट करना, फ़ॉर्म भरना, हस्ताक्षर करना और स्कैन में टेक्स्ट पहचानना, यह ज़्यादातर उसी का काम है। हमने इसके चारों ओर लाइब्रेरी जोड़ी है और इसके सुधार लगातार लेते रहते हैं। इतना अच्छा रीडर बनाने और उसे सबको देने के लिए Anomaly और Darkline के सभी योगदानकर्ताओं को धन्यवाद।

## Zotero {#zotero}

[Zotero](https://www.zotero.org) कई सालों से दिखा रहा है कि संदर्भ प्रबंधक मुफ़्त, खुला और शोधकर्ताओं के लिए बना हो सकता है। Zotero न होता तो Lanti भी न होता:

- ग्रंथसूची की जानकारी खोजने वाला और संदर्भ फ़ाइलें पढ़ने-लिखने वाला कोड Zotero के कोड से लिया गया है।
- हमारा ब्राउज़र एक्सटेंशन, Lanti Connector, [Zotero Connector](https://github.com/zotero/zotero-connectors) का बदला हुआ रूप है।
- एक्सटेंशन सैकड़ों साइटें पहचानता है, क्योंकि [Zotero के translator](https://github.com/zotero/translators) मौजूद हैं। इन्हें कई लेखकों ने लिखा और साइटें बदलने पर बार-बार ठीक किया।
- जब Lanti किसी PDF को खुद नहीं पहचान पाता, तो वह Zotero की पहचान सेवा से पूछता है।

Zotero की टीम और हर translator के लेखक को धन्यवाद। Lanti एक अलग प्रोजेक्ट है: इसे Zotero की टीम ने न बनाया है, न इसका समर्थन किया है।

## Rune {#rune}

ऐप में दिखने वाली हर चीज़ [Rune](https://github.com/anomalyco/rune) बनाता है: विंडो, सूचियाँ, टेक्स्ट, बटन और ऐनिमेशन। इसी की वजह से एक ही कोड से macOS, Windows और Linux का ऐप बनता है। Rune भी Anomaly का है, इसलिए उन्हें दो बार धन्यवाद।

## Lanti के अंदर और प्रोजेक्ट {#more}

| प्रोजेक्ट | Lanti में क्या करता है |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | PDF फ़ाइलें पढ़ता है और समझता है कि हर पेज पर क्या है |
| [Vello](https://github.com/linebender/vello) | ग्राफ़िक्स कार्ड या प्रोसेसर से पेज बनाता है |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) और [ICU4X](https://github.com/unicode-org/icu4x) | फ़ॉन्ट ढूँढते हैं और दुनिया की लिपियों में टेक्स्ट सजाते हैं |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) और [RTen](https://github.com/robertknight/rten) | स्कैन में टेक्स्ट पहचानने वाले मॉडल, और उन्हें चलाने वाला प्रोग्राम |
| [Oxc](https://github.com/oxc-project/oxc) और [PsychoScript](https://github.com/anomalyco/psychoscript) | PDF फ़ॉर्म के अंदर की स्क्रिप्ट चलाते हैं |
| [RustCrypto](https://github.com/RustCrypto) और [rustls](https://github.com/rustls/rustls) | डिजिटल हस्ताक्षर और सुरक्षित कनेक्शन |
| [Citation Style Language](https://citationstyles.org), [चीनी Zotero समुदाय](https://github.com/zotero-chinese/styles) और [citeproc-js](https://github.com/Juris-M/citeproc-js) | उद्धरण शैलियाँ, और उन्हें लागू करने वाला कोड, जो citeproc-js के कोड से लिया गया है |
| [SQLite](https://sqlite.org) | आयात करते समय आपकी Zotero लाइब्रेरी पढ़ता है, और याद रखता है कि आपने पढ़ना कहाँ छोड़ा था |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | खोज और उद्धरण कुंजियों के लिए चीनी को पिनयिन में बदलता है |
| [Fluent](https://projectfluent.org) | ऐप के शब्द 15 भाषाओं में सँभालता है |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) और [Liberation](https://github.com/liberationfonts/liberation-fonts) | इस वेबसाइट के और PDF में बदले जाने वाले टेक्स्ट के फ़ॉन्ट |

## और सैकड़ों अन्य {#everyone}

Lanti [Rust](https://github.com/rust-lang/rust) में लिखा है और सैकड़ों दूसरी ओपन सोर्स लाइब्रेरी इस्तेमाल करता है। इनमें से कई को एक-दो लोग अपने खाली समय में सँभालते हैं। यहाँ सबके नाम नहीं आ सकते, पर ऐप में हैं: “Lanti के बारे में” खोलें और “आभार” चुनें। हर रिलीज़ के साथ उनके पूरे लाइसेंस भी होते हैं।

## आगे बाँटना {#licence}

Lanti भी ओपन सोर्स है, [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE) लाइसेंस के तहत। आप इसे इस्तेमाल कर सकते हैं, इसका कोड पढ़ सकते हैं, बदल सकते हैं और बाँट सकते हैं। बदला हुआ संस्करण बाँटें, तो उसका कोड भी इन्हीं शर्तों पर बाँटें।

अगर Lanti आपके काम आता है, तो धन्यवाद का एक हिस्सा इस पेज के प्रोजेक्टों का है। इनमें से कई बग की सूचना, अनुवाद, कोड या दान का स्वागत करते हैं।
