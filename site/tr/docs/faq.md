# Sık sorulan sorular

## Yükleyicisi var mı? {#download}

Evet; macOS, Windows ve Linux için [indirme sayfasında](/tr/download/). Nasıl yükleneceği [Başlarken](/tr/docs/#install) sayfasında anlatılıyor.

## Ücretli mi? {#free}

Hayır. Lanti, AGPL-3.0 lisanslı açık kaynak bir yazılımdır ve bütün özellikleri ücretsizdir.

## Bir makale tanınmadı. Ne yapmalıyım? {#not-recognised}

Makale “Tamamlanacak” olarak işaretlenir. En hızlı yol, makalenin DOI’sini bulup öğenin DOI alanına yazmak ve “Yeniden dene”yi tıklamaktır. Makale arXiv’deyse adresini URL alanına yazın. Bilgileri kendiniz de doldurabilirsiniz.

## Ek açıklamadaki “Konumu Bulunamadı” ne demek? {#unlocated}

Bir PDF değiştirildiğinde Lanti işaretlenmiş metni yeniden arar. Metin artık yoksa ya da birden çok yerde geçiyorsa tahmin yürütmez, ek açıklamayı “Konumu Bulunamadı” olarak işaretler. Artık sayfada çizilmez ama ek açıklama listesinde durur.

## Neden ekin bu bilgisayarda olmadığını söylüyor? {#missing}

Künye bilgileri ve ek açıklamalar gelmiş, PDF gelmemiştir; çoğunlukla PDF’ler Git’te tutulmadığı için. İnternetten gelenleri `lanti lib fetch` geri getirir. Kendiniz sürüklediklerinizi diğer bilgisayardan kopyalayın.

## Dosya yöneticisinde taşıma veya yeniden adlandırma yapabilir miyim? {#move}

Bir makalenin klasörünü başka bir koleksiyona taşıyabilirsiniz ama ona giden bağlantılar bozulur. Atıf anahtarını klasörün adını değiştirerek değiştirmeyin. En güvenli yol, ikisini de uygulamada ya da `lanti lib move` ve `lanti lib rename` ile yapmaktır.

## Makalelerimin metninde arayabilir miyim? {#full-text}

Kitaplığın arama kutusu yalnızca künye bilgilerini kapsar. Bir makale açıkken onun içinde arayabilirsiniz. Çok sayıda makalede aramak için proje klasöründe `lanti grep "sözcükler" "refs/**/*.pdf"` komutunu çalıştırın.

## Word’de atıf yapabilir miyim? {#word}

Evet, yapıştırarak. Makaleleri seçin, atıflarını veya kaynakçalarını istediğiniz stilde kopyalayıp yapıştırın. Word, LibreOffice veya Google Dokümanlar için eklenti yoktur, bu yüzden yapıştırdığınız metin kendiliğinden değişmez. Nasıl yapıldığı [Atıf stilleri](/tr/docs/styles/#bibliography) sayfasında. LaTeX, Typst ve Markdown için [Atıf yapma](/tr/docs/cite/#write) sayfasına bakın.

## Telefon uygulaması var mı? {#mobile}

Hayır. Kitaplık sıradan bir klasör olduğundan, bulut sürücünüzdeki PDF’leri telefonunuzda başka bir uygulamayla açabilirsiniz. [Ek açıklamalı bir PDF dışa aktarmadıkça](/tr/docs/read/#exchange) ek açıklamalarınız orada görünmez.

## Zotero’yla birlikte kullanabilir miyim? {#with-zotero}

Evet. Zotero’dan içe aktarmak Zotero’da hiçbir şeyi değiştirmez; iki uygulama ve tarayıcı uzantıları birbirine engel olmaz. Ancak kendi aralarında eşitlenmezler.

## Ayrılmak istersem ne olur? {#leave}

Çıkarmanız gereken bir şey yok: makaleleriniz ve künye bilgileri zaten kendi klasörünüzde, PDF ve BibTeX olarak duruyor. Başka bir kaynakça yöneticisi için tek bir `.bib` dışa aktarın.

## Sorunları nereye bildirebilirim? {#report}

[GitHub’da](https://github.com/ifsheldon/lanti/issues). Neyin ters gittiği çoğu zaman günlükte görünür: dosyanın yeri “Ayarlar › Sorun Giderme” bölümünde yazar. Paylaşmadan önce dosyaya göz atın, içinde dosya adları bulunabilir. Günlük son 3 günü tutar, bunu orada değiştirebilirsiniz.
