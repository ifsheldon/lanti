# Kitaplığı düzenleme

Kitaplık üç bölümden oluşur: solda koleksiyonlar ve etiketler, ortada makale listesi, sağda seçili makalenin ayrıntıları.

## Koleksiyonlar {#collections}

Koleksiyonlar birer klasördür ve iç içe olabilir.

- **Oluşturmak için:** Soldaki “Koleksiyonlar”ın yanındaki + düğmesine basın. Başka bir koleksiyonun içinde oluşturmak için ona sağ tıklayıp “Yeni koleksiyon”u seçin.
- **Makale koymak için:** Makaleleri listeden koleksiyonun üzerine sürükleyin ya da kesip yapıştırın.
- **Makale çıkarmak için:** Makaleye sağ tıklayıp “‘…’ koleksiyonundan çıkar”ı seçin. Makale kitaplıkta kalır, yalnızca bu koleksiyondan çıkar.

Klasör her sistemde çalışsın diye adlarda `/ \ : * ? " < > |` karakterleri kullanılamaz.

## Bir makale birkaç koleksiyonda {#links}

Bunun için bağlantı kullanın. Makaleye sağ tıklayın, “Şuraya bağlantı ekle” altında bir koleksiyon seçin. Ya da makaleyi koleksiyonun üzerine bırakırken Alt tuşunu (Mac’te Option) basılı tutun.

Bağlantı aynı makaledir. Hangi koleksiyondan açarsanız açın, vurgularınız ve değişiklikleriniz hepsinde görünür.

**Kopya ise farklıdır.** Kendi atıf anahtarı olan ayrı bir öğedir ve kopyalandığı andan itibaren ikisi birbirinden bağımsızdır.

Koleksiyondaki bir bağlantının üzerinde Delete tuşuna basarsanız yalnızca bağlantı kaldırılır. Makale kalır.

## Etiketler {#tags}

Etiketleri sağdaki ayrıntılarda ekleyip kaldırabilirsiniz. Yalnızca bir etiketi taşıyan makaleleri görmek için solda o etiketi tıklayın.

Birkaç makaleye birden etiket vermek için onları seçip “Etiketler…”i seçin. Soldaki bir etikete sağ tıklayarak onu bütün projede yeniden adlandırabilir veya silebilirsiniz. Başka bir etiketin adını verirseniz ikisi birleşir.

## Arama {#search}

⌘F’ye (Windows ve Linux’ta Ctrl+F) basıp yazın: liste siz yazdıkça daralır. Başlıklarda, yazarlarda, editörlerde, yıllarda, yayın yerlerinde, yayıncılarda, etiketlerde ve atıf anahtarlarında aranır. Birden çok sözcük yazarsanız hepsinin eşleşmesi gerekir. Büyük-küçük harf ve aksan farkı önemsizdir.

Çince makaleleri pinyin ile bulabilirsiniz. 《深度学习综述》 için şunların hepsi işe yarar:

- tam heceler: `shendu xuexi`, `shenduxuexi`
- baş harfler: `sdxx`

Arama, makalelerin künye bilgilerini kapsar, metinlerini kapsamaz. Çok sayıda PDF’nin metninde aramak için komut satırında [`lanti grep`](/tr/docs/cli/#pdf) kullanın.

## Filtreler {#filters}

Arama alanının yanındaki düğmeye basın ve neye göre filtreleneceğini seçin: etiketler, yazarlar, yayın yeri, öğe türü, okuma durumu, PDF’si ya da ek açıklaması olup olmadığı, dil, yayıncı veya bir tarih aralığı. Sütun başlığına sağ tıklamak da olur.

- İstediğiniz kadar değer işaretleyin. Yanındaki sayı kaç makale göreceğinizi söyler. Liste uzunsa değeri bulmak için yazın.
- Bir bilgisi eksik olan makaleler “(boş)” altındadır; yazarı veya yayın yeri olmayanları böyle bulursunuz.
- Etiketlerde, herhangi birinin yetip yetmeyeceğini ya da hepsinin gerekip gerekmediğini seçin.
- Tarihlerde iki uca yıl, ay veya gün yazın, örneğin 2020–2023. Bir ucu boş bırakabilirsiniz.

Filtreler listenin üstünde görünür kalır. Değiştirmek için filtreye, temizlemek için yanındaki × işaretine tıklayın.

## Bir makalede neler var {#contents}

Başlığın önündeki simge onun ne olduğunu gösterir: dergi makalesi, ön baskı, kitap, web sayfası ve benzeri. Türü okumak için işaretçiyi simgenin üzerinde bekletin. Satırın sonundaki ataş, bir PDF veya EPUB olduğu anlamına gelir. Ataş soluksa dosya bu bilgisayarda değildir.

PDF’lerini, notlarını ve diğer dosyalarını altında görmek için bir makalenin önündeki oku, içindeki ek açıklamalarınızı görmek için de bir PDF’nin önündeki oku tıklayın. Ayrıntılarını sağda görmek için birini seçin, açmak için çift tıklayın.

## Sütunlar {#columns}

Bir sütun başlığına sağ tıklayarak:

- hangi sütunların görüneceğini seçebilir (daha az kullanılanlar “Diğer sütunlar” altındadır)
- genişliği içeriğe göre ayarlayabilir
- içeriğine göre filtreleyebilirsiniz

Sıralamak için başlığı tıklayın, sütunu taşımak için sürükleyin.

## Ayrıntılar {#details}

Değiştirmek istediğiniz alanı tıklayın; özet de değiştirilebilir. Siz düz metin yazarsınız, BibTeX’i Lanti hazırlar. İşiniz biter bitmez kaydedilir. Hangi alanların görüneceğini seçmek için bir alanın adına sağ tıklayın. En üstteki kaynak da gizlenebilir.

Alanların altında makalenin dosyaları, notları ve ek açıklamaları bulunur. Sayfasına gitmek için bir ek açıklamayı tıklayın.

Birkaç makale seçiliyken (Shift ile veya ⌘/Ctrl ile tıklayarak) BibTeX’lerini, atıf anahtarlarını veya kaynakçalarını birlikte kopyalayabilir, makaleleri dışa aktarabilir, etiketleyebilir ya da okundu olarak işaretleyebilirsiniz.

## İlgili makaleler {#related}

İki veya daha çok makale seçin, sonra sağ tık menüsünde ya da ayrıntılarda “Ögeleri ilişkilendir”i seçin. Bundan sonra her biri ötekileri “İlgili” altında listeler. Gitmek için birini, ilişkiyi kaldırmak için yanındaki × işaretini tıklayın.

## Aynı makale iki kez {#merge}

Kopyaları seçin (en çok beş), sağ tıklayıp “2 ögeyi birleştir…”i seçin. Yan yana gösterilirler, birleşmiş hâli sağdadır. Kullanmak istediğiniz değeri tıklayın veya kendiniz yazın.

Bütün PDF’ler, notlar, ek açıklamalar ve etiketler korunur, asıl ögeler çöp sepetine gider. Geri almak için birkaç saniyeniz vardır. Seçmediğiniz atıf anahtarları `ids` alanında kalır, biblatex onları orada bulmaya devam eder.

## Birden çok proje {#projects}

Proje, kendi makaleleri ve koleksiyonları olan bir klasördür. Örneğin genel okumalarınızı bir projede, bir makale yazarken kullandıklarınızı da o makalenin kendi klasöründe tutabilirsiniz.

- **Eklemek için:** Sol üstteki proje menüsünde “Proje ekle…” komutunu, ardından istediğiniz klasörü seçin. Klasör zaten bir projeyse Lanti onu kullanır. Değilse içinde bir `refs` klasörü ile bir proje dosyası oluşturur, diğer dosyalarınıza dokunmaz. Klasörde zaten duran PDF’ler bununla eklenmez: onları [içe aktarın](/tr/docs/add/#folder).
- **Geçiş yapmak için:** Aynı menüyü kullanın.
- **Makale taşımak veya kopyalamak için:** Kesin veya kopyalayın, diğer projeye geçip yapıştırın. Künye bilgileri, PDF’leri ve ek açıklamaları da birlikte gider. Diğer projede zaten olan bir makale yeniden eklenmez.

Bağlantı başka bir projedeki makaleye de gidebilir. Bu projeyi sonradan tek başına paylaşırsanız o makale içinde olmaz; Lanti bunu size hatırlatır.

## Silme {#delete}

Delete tuşuna bastığınızda makale listeden kalkar. Geri almak için 6 saniyeniz vardır. Ardından makalenin bütün klasörü Çöp Sepeti’ne (Windows’ta Geri Dönüşüm Kutusu’na) gider, oradan hâlâ geri getirebilirsiniz. Uygulamadan çıkar veya proje değiştirirseniz hemen gider.

Bir koleksiyonu silmek içindeki makaleleri de siler; başka bir koleksiyonda bağlantısı olanlar bunun dışındadır.
