# Okuma ve ek açıklamalar

Bir makaleyi açmak için çift tıklayın. Eklediğiniz her şey hemen kaydedilir, PDF’nin kendisi hiç değişmez.

## Okuma rafı {#shelf}

Raf, ikinci sekmedir. Önce okumakta olduğunuz makaleler kaldığınız sayfayla, ardından henüz açmadığınız yeniler durur. Her projenin bir satırı vardır; hiçbir projede olmayan PDF’ler en üstte ayrı bir satırdadır. Kaldığınız yere dönmek için makaleyi tıklayın.

![Okuma rafı: her proje için bir satır, her makalede kalınan sayfa](/pics/en-shelf-light.webp)

Bir makale, açtığınız anda okunuyor sayılır. Bitirdiğinizde makaleye sağ tıklayıp “Okundu olarak işaretle”yi seçin, raftan kalkar.

## Ek açıklama yapma {#annotate}

Metin seçip araç çubuğunda “Vurgula”yı tıklayın. Ya da önce aracı seçin, sonra metni işaretleyin.

- **Metin üzerinde:** vurgu, altı çizili, dalgalı altı çizili, üstü çizili
- **Sayfa üzerinde:** not, çizim, dikdörtgen, elips, çizgi, ok, metin kutusu
- **Ölçüm:** uzunluk, çevre, alan, adet. Sayfa ölçekli çizilmişse önce “Ölçeği ayarla…”yı seçin

Rengini değiştirmek, yorum yazmak veya silmek için ek açıklamayı tıklayın. “Başka renk…” ile kendi renginizi oluşturabilirsiniz. Daha çok veya daha az metni kapsamak için vurgunun ucunu, boyutunu değiştirmek için bir şeklin köşesini sürükleyin. ⌘Z (Ctrl+Z) geri alır.

![Okumak için açılmış, bir cümlesi vurgulanmış bir makale](/pics/en-read1-light.webp)

“Görüntü › Kenar Çubuğu › Notlar”, sağda bütün ek açıklamaları sayfa sırasıyla listeler; yapay zekâ aracılarının ekledikleri de buradadır. Birden çok kişinin adı varsa yalnızca birininkileri gösterebilirsiniz.

“Görüntü › Kenar Çubuğu › İşaretlemeler” bunları sayfanın altında, ölçümlerin değerleriyle birlikte bir tabloda gösterir. Tabloyu sıralayıp filtreleyebilir, her birini kabul edildi ya da reddedildi olarak işaretleyebilir ve tümünü CSV veya PDF olarak dışa aktarabilirsiniz.

Ek açıklamalar makalenin yanındaki `annotation.jsonc` dosyasında tutulur. Biçimi [Proje klasörü](/tr/docs/files/#annotations) sayfasında anlatılır.

## Kitaplar {#books}

EPUB kitaplar aynı pencerede, aynı okuma rafı, kenar çubuğu ve aramayla açılır. Metin boyutunu, yazı tipini ve kenar boşluklarını ayarlamak için araç çubuğunda “Aa”yı tıklayın.

Vurgulayabilir, altını veya üstünü çizebilir ve not ekleyebilirsiniz. Sayfalar değişse de ek açıklamalarınız kendi sözcüklerinde kalır. “Dosya › Dışa Aktar › Ek açıklamalı PDF…”, kitabı ek açıklamalarınız sayfalarda olacak şekilde PDF olarak kaydeder.

Çizim ve ölçüm yalnızca PDF’lerde çalışır. Dikey metin henüz desteklenmiyor, formüller de tek satırda yazılıyor.

## PDF’de zaten bulunan ek açıklamalar {#own}

Başkalarının PDF’de işaretledikleri her zamanki gibi görünür ama değiştirilemez. Üzerlerinde çalışmak için ⇧⌘P (Ctrl+Shift+P) ile “Tüm Komutlar”ı açıp “PDF’nin kendi ek açıklamalarını kitaplığa kopyala” komutunu çalıştırın.

## Diğer PDF yazılımlarıyla ek açıklama alışverişi {#exchange}

- **İnsanlar için:** “Dosya › Dışa Aktar › Ek açıklamalı PDF…”, ek açıklamalarınız sayfalara çizilmiş yeni bir PDF oluşturur. Her okuyucu bunları gösterir.
- **Başka yazılımlar için:** “Dosya › Dışa Aktar › Ek açıklamalar (XFDF)…”. XFDF, ek açıklamalar için standart bir biçimdir ve birçok PDF programı onu içe aktarabilir.
- **İçeri almak için:** “Dosya › Ek açıklamaları içe aktar…” komutunu, ardından bir XFDF dosyası veya PDF seçin. Bir `.xfdf` dosyasını makalenin üzerine de bırakabilirsiniz.

Zaten sizde olan ek açıklamalar atlanır, hiçbiri iki kez eklenmez ve kendi değişiklikleriniz korunur.

## Sayfadan ayrılmadan kaynağa bakma {#preview}

İşaretçiyi bir atfın ya da bir şekle, tabloya, denkleme veya bölüme giden bağlantının üzerinde bekletin, Lanti onu hemen orada gösterir. Atıflarda kaynakçadaki kayıt görünür. Oraya gitmek için bağlantıyı tıklayın.

Bu, böyle bağlantıları olan PDF ve EPUB’larda çalışır. Makalede bağlantı yoksa hiçbir şey görünmez.

## Bölünmüş görünüm ve pencereler {#windows}

- İki makaleyi yan yana görmek için bir sekmeyi sayfanın soluna veya sağına sürükleyin.
- Aynı makaleyi iki tarafta görmek için ⌥⌘N’ye (Shift+Alt+N) basıp “Bu Belge”yi seçin. Bir atfı veya şekil bağlantısını diğer tarafta görmek için ona sağ tıklayıp “Bölünmüş Görünümde Aç”ı seçin.
- Bir sekmeyi kendi penceresine almak için pencerenin dışına sürükleyin. İki pencerede açık olan makale ikisinde de aynı ek açıklamaları gösterir. Sekmeye sağ tıklayıp “Yeni pencereye taşı”yı da seçebilirsiniz.
- Sekmeler üstte, altta, solda veya sağda; araç çubuğu sayfanın üstünde veya altında olabilir. Seçmek için ikisinden birinin boş bir yerine sağ tıklayın.
- Çok sekme açıksa aramak için ⇧⌘A’ya (Ctrl+Shift+O) basın.

## Sayfa renkleri {#colours}

Araç çubuğundaki “Görüntü”, kâğıdın ve metnin renklerini değiştirir: özgün, koyu, siyah, kar, sepya veya kendi renkleriniz. “Uygulamayı izle” seçiliyken, uygulama koyu olduğu sürece sayfalar da koyudur. Bu yalnızca okumak içindir. Dosya olduğu gibi kalır; yazdırırken ve dışa aktarırken özgün renkler kullanılır.

Fotoğraflar koyu sayfalarda renklerini korur. Onları da koyulaştırmak için “Ayarlar › Okuyucu” bölümünde “Koyu sayfalarda görüntü renklerini koru” seçeneğini kapatın.

“Görüntü › Okuma Modu” metni tek sütun hâlinde yeniden dizer, dar pencerelerde işe yarar.

## Taranmış makaleler {#ocr}

Taranmış bir belge açtığınızda Lanti metnini kendiliğinden tanır; böylece metni seçebilir, metinde arayabilir ve vurgu yapabilirsiniz. İşlem tamamen bilgisayarınızda gerçekleşir. Windows ve Linux’ta ilk seferde 31 MB’lık bir model indirilir.

Makale kitaplığınızdaysa tanınan metin makalenin klasöründe saklanır; ne bu bilgisayarda ne de eşitlediğiniz başka bir bilgisayarda yeniden tanınması gerekir.

Metnin ne zaman tanınacağına kendiniz karar vermek isterseniz Ayarlar’da “Otomatik metin tanıma”yı kapatın ve “Araçlar › Tüm Sayfaları Tanı”yı kullanın. “Dosya › Aranabilir PDF Olarak Kaydet…”, metni de içeren bir kopya kaydeder; böylece başka uygulamalar da içinde arama yapabilir.

## PDF düzenleme {#edit}

Lanti aynı zamanda eksiksiz bir PDF düzenleyicisidir: metni ve tabloları değiştirin, resim ekleyin, imzalayın, form doldurun, karartın, kırpın, sayfa ekleyip kaldırın.

- **Kitaplığınızdaki makaleler:** Araç çubuğunda “Düzenle”yi tıklayın. Değişiklikleriniz ayrı bir kopyaya kaydedilir; başka bir yer seçmezseniz kopya makalenin `assets/` klasörüne girer. Özgün PDF değişmez.
- **Diğer PDF’ler:** Doğrudan düzenleyip kaydedin.
- **Bir PDF’nin yeni sürümü:** “Sayfalar › Sayfaları değiştir…”, yeni sürümün sayfalarını eskilerinin yerine koyar ve üzerlerindeki ek açıklamalarınızı korur.
- **İki sürümü karşılaştırma:** “Görüntü › Karşılaştır › Üst üste bindir…”, birini ötekinin üzerine koyar. Yalnızca eskide olanlar kırmızı, yalnızca yenide olanlar mavi görünür.
- **Görünmeyen metin:** “Araçlar › İncele › Gizli metni göster”, dosyada olan ama sayfalarında görünmeyen sözcükleri listeler.
