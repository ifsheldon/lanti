# Zotero’dan geçiş

Lanti, Zotero kitaplığınızın tamamını kopyalayabilir: öğeler, koleksiyonlar, etiketler, notlar, dosyalar ve PDF’lerinizdeki ek açıklamalar. Zotero’da hiçbir şey değişmez, ikisini birlikte kullanmayı sürdürebilirsiniz.

## İçe aktarma {#import}

1. Bilgisayarınızda Zotero varsa Lanti ilk açılışta içe aktarmayı önerir. Sonradan yapmak için Dosya menüsünde “Zotero’dan içe aktar…” komutunu seçin ya da boş bir kitaplıkta aynı düğmeyi tıklayın.
2. Lanti, Zotero kitaplığınızı kendisi bulur. Bulamazsa içinde `zotero.sqlite` olan klasörü seçin.
3. Nelerin içe aktarılacağını seçin. Kitaplığım’ın yanında grup kitaplıklarını da alabilirsiniz; her biri kendi adını taşıyan bir koleksiyona girer.
4. “İçe aktar”ı tıklayın.

Zotero açık kalabilir. Zotero 5 ve sonrasının kitaplıkları desteklenir. Yarıda durdurursanız yeniden içe aktarın, Lanti kalanları getirir.

Bu işlem komut satırından da yapılabilir. Nelerin geleceğini görmek için önce deneme amaçlı çalıştırın:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## Ne neye dönüşür {#mapping}

| Zotero’da | Lanti’de |
|---|---|
| Koleksiyonlar | Koleksiyonlar, yani klasörler. Boş olanlar da gelir |
| Birkaç koleksiyonda olan öğe | Birine girer, diğerlerinin her birine bir [bağlantı](/tr/docs/library/#links) konur |
| Öğeler | `ref.bib` içinde BibTeX |
| Atıf anahtarları | Zotero’daki veya Better BibTeX’teki anahtarlar mümkün olduğunca korunur. Diğerleri yeniden oluşturulur ve sonuçta listelenir |
| Eklediğiniz etiketler | Etiketler |
| Otomatik etiketler | BibTeX’teki `keywords` alanı |
| İlişkili ögeler | [İlgili makaleler](/tr/docs/library/#related) |
| Makalenin PDF’si veya EPUB’u | `KEY.pdf`, `KEY.epub` |
| Diğer PDF, EPUB ve belgeler | Öğenin ekleri |
| Videolar, ses kayıtları, resimler, web sayfası görüntüleri | Öğenin `assets/` klasörü |
| Bağlantılı dosyalar | İçeri kopyalanır |
| Notlar | `assets/` içinde Markdown dosyaları |
| PDF ve EPUB’lardaki vurgular, altı çizililer, notlar, çizimler ve alanlar | Lanti’nin ek açıklamaları, aynı yerde ve aynı renkte |
| Kaldığınız sayfa | Oradan devam edersiniz |

## Gelmeyenler {#left-out}

- Zotero’nun çöp kutusundaki öğeler ve RSS akışları.
- Zotero’ya kendi eklediğiniz atıf stilleri. Lanti [11.000’den fazla stille](/tr/docs/styles/) gelir. Başka birini eklemek için `.csl` dosyasını stil seçtiğiniz pencereye bırakın.
- Bulunamayan dosyalar. Öğe yine gelir, eksik dosya sonuçta belirtilir. [Sonradan ekleyebilirsiniz](#again).
- Kitaplığınızda zaten olan makaleler; bunlar DOI’ye veya arXiv kimliğine, kitaplar ISBN’ye göre saptanır. Komut satırında `--force` bunları da getirir.

## Zotero’ya yeni makaleler eklediğinizde {#again}

Yeniden içe aktarın. Daha önce gelenler Lanti’de bıraktığınız gibi kalır. İçe aktarılmış öğelerde sonradan Zotero’da yaptığınız değişiklikler gelmez. Lanti’de sildiğiniz bir öğe hâlâ Zotero’daysa geri gelir; bu yüzden onu orada da silin.

Geçen sefer bulunamayan dosyalar artık yerindeyse eklenir. Ek açıklamaları ve notları zaten Lanti’dedir. Sonuçta eksik bir dosya görürseniz onu Zotero’da yerine koyup yeniden içe aktarın.
