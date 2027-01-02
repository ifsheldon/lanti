# Gizlilik ve ağ

Makaleleriniz, ek açıklamalarınız ve notlarınız kendi bilgisayarınızda kalır. Hesap yoktur ve Lanti kullanım verisi toplamaz.

## Lanti ne zaman internete bağlanır {#network}

| Ne zaman | Ne gönderilir | Nereye |
|---|---|---|
| Lanti’nin kendi başına tanıyamadığı bir PDF eklediğinizde: sürükleyerek, adresinden veya tarayıcıdan kaydederek | Dosya adı, içine gömülü bilgiler ve ilk 5 sayfasının metni ile sayfa düzeni | Zotero’nun tanıma hizmeti |
| DOI, arXiv kimliği veya ISBN ile makale eklediğinizde ya da bir PDF veya EPUB tanındığında | O kimlik | doi.org, arXiv veya kütüphane katalogları |
| arXiv’den veya bir adresten makale eklediğinizde | PDF için bir istek | PDF’nin bulunduğu site |
| Bir adresten atıf stili eklediğinizde | Stil için bir istek | Stilin bulunduğu site |
| Günde bir kez, yeni sürüm var mı diye bakmak için | Sizdeki sürüm | GitHub |
| Taranmış bir belgede ilk kez metin tanıdığınızda (Windows ve Linux) | Tanıma modeli için bir istek; dosyanızdan hiçbir şey gönderilmez | Darkline’ın sunucusu |
| Bir PDF’yi buluttaki bir sağlayıcıyla veya zaman damgasıyla imzaladığınızda | İmzalanacak bir özet, bulutta ayrıca oturum bilgileriniz; PDF’nin içeriğinden hiçbir şey gönderilmez | Seçtiğiniz sağlayıcı |
| Ayarlarda “AB Güvenilir Listesi’ni denetle” seçeneğini açtığınızda veya listeyi güncellediğinizde | Listeler için bir istek | Avrupa Komisyonu ve AB üyesi ülkeler |

arXiv PDF’lerinin ilk sayfasında arXiv numarası basılıdır. Bu numara yeter, içeriklerinden hiçbir şey gönderilmez. Taranmış belgelerdeki metin tamamen sizin bilgisayarınızda tanınır.

## Kapatma {#switches}

“Ayarlar › Genel” bölümünde, “Ağ” altında dört anahtar vardır:

- **Bırakılan PDF’leri otomatik tanı.** Bir adresten veya tarayıcıdan gelen PDF’ler için de geçerlidir. Kapalıyken, bilgisayarınızda tanınamayan makaleler “Tamamlanacak” olarak işaretlenir, bilgileri siz doldurursunuz.
- **Künye bilgilerini ara.** Kapalıyken, kimliğiyle eklenen bir makalede yalnızca o kimlik bulunur.
- **Makalelerin PDF’lerini indir.** Kapalıyken PDF’leri kendiniz sürüklersiniz. Bir PDF’nin adresini yapıştırırsanız yine de indirilir.
- **Güncellemeleri otomatik denetle.** Kapalıyken yalnızca “Güncellemeleri Denetle”yi seçtiğinizde denetlenir.

Yeni sürüm kendiliğinden indirilir ve uygulamadan çıktığınızda yüklenir. Önce size sorulmasını isterseniz “Güncellemeler” altında “Güncellemeleri otomatik olarak indir”i kapatın.

Kendi derlediğiniz sürüm güncelleme aramaz ve bu anahtarların sonuncusu onda yoktur.

## Komut satırı {#cli}

Bu anahtarlar, sizin veya bir yapay zekâ aracısının çalıştırdığı `lanti` komutları için geçerli değildir. İnternete bağlananlar başlıca `lib add`, `lib complete`, `lib fetch` ve `update` komutlarıdır.

## Tarayıcı uzantısı {#extension}

Uzantı bize hiçbir şey göndermez. Hesabı, istatistikleri ve reklamı yoktur; Zotero’nun sunucularına da hiçbir şey kaydetmez. Chrome ve Edge’de, herhangi bir şey okumadan önce sorar.

- **Açtığınız sayfalarda**, kaydedilecek bir makale olup olmadığına tarayıcının içinde bakar ve sonucu düğmesinde gösterir. Buldukları tarayıcıda kalır.
- **Düğmesini tıkladığınızda** o sayfayı okur: makalenin bilgilerini, sayfanın adresini ve başlığını, PDF veya EPUB dosyasını. Bunları aynı bilgisayardaki Lanti’ye verir, başka kimseye vermez.
- **Bir makalenin bilgilerini bulmak için** sitenin kendisine, doi.org’a, arXiv’e veya kütüphane kataloglarına bağlanır.
- **Çerezler** yalnızca, oturum açtığınız sitede makalenin bilgilerini okumak ve PDF veya EPUB dosyasını almak için, tarayıcının yapacağı gibi kullanılır. Saklanmaz ve Lanti’ye verilmez.
- **Kütüphanenizin vekil sunucusu üzerinden okuyorsanız** vekil sunucunun adresini ve onun üzerinden açtığınız siteleri hatırlar. Bunlar tarayıcıda kalır; uzantının ayarlarından değiştirebilir veya kapatabilirsiniz.

Bu verileri satmayız, başkasına aktarmayız ve seçtiğiniz makaleleri kaydetmek dışında hiçbir şey için kullanmayız. Uzantının veri kullanımı, Sınırlı Kullanım şartları da dahil olmak üzere Chrome Web Mağazası Kullanıcı Verileri Politikası’na uyar.

Lanti’nin dinlediği bağlantı noktasına yalnızca bilgisayarınızdaki programlar ulaşabilir. Web sayfaları onu kullanamaz.

## Yapay zekâ aracıları {#agents}

Lanti hiçbir yapay zekâ modeline başvurmaz. Bir aracıya makale okutursanız içeriğin aracının sağlayıcısına gidip gitmediği o aracıya bağlıdır.

## Bu web sitesi {#site}

Bu sitede ziyaretçi analizi yoktur; başka yerlerden yazı tipi veya betik yüklenmez. Çevrimiçi deneme sürümü arXiv’den örnek bir makale indirir.
