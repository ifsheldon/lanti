# Komut satırı

Uygulamanın kitaplığınızla yaptığı hemen her şeyi `lanti` komutu pencere açmadan yapabilir. Yüklemek için [Yapay zekâ aracılarıyla çalışma](/tr/docs/agents/#setup) sayfasına, komutu uygulama olmadan yüklemek için [Başlarken](/tr/docs/#cli-only) sayfasına bakın.

Her komut kendini açıklar, örneğin `lanti lib add --help`. `lanti --help` hepsini listeler.

## Proje oluşturma {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Artık bu klasörde veya altındaki herhangi bir yerde çalıştırdığınız komutlar, Git’teki gibi, bu projeyi kullanır. Başka bir yerdeyken projeyi `--project KLASÖR` ile belirtin. `--global` ana kitaplığınız demektir.

## Kitaplığınız {#library}

| Komut | Ne yapar |
|---|---|
| `lanti lib add KAYNAK…` | Makale ekler: PDF’ler, EPUB’lar, DOI’ler, arXiv kimlikleri, ISBN’ler, adresler, kaynakça dosyaları |
| `lanti lib list` | Makaleleri listeler; isterseniz koleksiyona, etikete, yazara, yayın yerine, tarihe, okuma durumuna ve başka ölçütlere göre |
| `lanti lib search SÖZCÜKLER…` | Başlıklarda, yazarlarda, editörlerde, yıllarda, yayın yerlerinde, yayıncılarda, etiketlerde ve atıf anahtarlarında arar |
| `lanti lib show KEY` | Bir makaleyle ilgili her şeyi gösterir |
| `lanti lib shelf` | Okuma rafı: okuduklarınız ve yeniler |
| `lanti lib bib` | Projenin tamamının ya da yalnızca adı verilen makalelerin BibTeX’i; başka biçim için `--to ris`, `csl-json` veya `endnote-xml`; `--without abstract` bir alanı dışarıda bırakır |
| `lanti lib fetch` | Bu bilgisayarda olmayan PDF’leri indirir ve denetler |
| `lanti lib complete KEY` | Tamamlanacak bir öğenin bilgilerini yeniden arar |
| `lanti lib rename ESKİ YENİ` | Atıf anahtarını değiştirir |
| `lanti lib move KEY… --collection YOL` | Başka bir koleksiyona veya projeye taşır |
| `lanti lib copy KEY… --collection YOL` | Ayrı bir kopya oluşturur |
| `lanti lib link KEY… --collection YOL` | Başka bir koleksiyona bağlantı ekler |
| `lanti lib unlink KEY… --collection YOL` | Silmeden koleksiyondan çıkarır |
| `lanti lib delete KEY…` | Makaleleri veya koleksiyonları çöp sepetine taşır |
| `lanti lib tag add TAG KEY…` | Birkaç makaleye etiket verir; `tag rename` ve `tag remove` bir etiketi değiştirir |
| `lanti lib relate KEY KEY…` | Makaleleri birbiriyle ilişkilendirir; `unrelate` bunu geri alır |
| `lanti lib merge KEY KEY…` | Aynı makalenin kopyalarını birleştirir |
| `lanti lib collection rename YOL AD` | Koleksiyonu yeniden adlandırır; içindekilere giden bağlantılar da güncellenir |
| `lanti lib relocate KEY` | PDF değiştikten sonra ek açıklamaların yerini yeniden bulur |
| `lanti lib export KEY --pdf -o DOSYA` | PDF’yi ek açıklamalarıyla dışa aktarır |
| `lanti lib import zotero` | Zotero’dan içe aktarır |
| `lanti lib import folder KLASÖR` | Bir klasördeki bütün PDF ve EPUB’ları kopyalar, alt klasörlerini koleksiyon yapar |
| `lanti lib connector` | Tarayıcı uzantısından gelen makaleleri uygulama olmadan alır |
| `lanti lib check` | Projede sorun olup olmadığını denetler |

`lib search` ile birden çok sözcüğü tırnaksız yazın: `lanti lib search attention vaswani`.

Atıf anahtarı `KEY` veya `@KEY` biçiminde yazılabilir.

Birkaç örnek:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## Kaynakça dosyaları {#ref-files}

Tek başına, projesiz bir `.bib`, RIS veya başka bir kaynakça dosyası için.

| Komut | Ne yapar |
|---|---|
| `lanti lib file show DOSYA` | İçinde ne olduğunu gösterir |
| `lanti lib file convert DOSYA -o ÇIKTI.ris` | BibTeX, RIS, CSL JSON veya EndNote XML olarak yazar ve nelerin kaybolduğunu söyler |
| `lanti lib file rekey DOSYA.bib` | Kayıtlara Lanti’ninkiler gibi atıf anahtarları verir; `--dry-run` yalnızca listeler |
| `lanti lib file edit DOSYA.bib KEY --set year=2017` | Bir alanı değiştirir, dosyada başka hiçbir şeye dokunmaz |
| `lanti lib file duplicates DOSYA` | Dosyada birden çok kez bulunan makaleler |
| `lanti default-app` | PDF ve kaynakça dosyalarını hangi uygulamanın açtığı; `--set bib,ris` Lanti’yi seçer (Windows’ta ayarlar açılır ve seçimi siz yaparsınız) |

## Atıflar ve kaynakçalar {#cite}

Kitaplığınızdaki makaleleri bir [atıf stiliyle](/tr/docs/styles/) yazan komutlar.

| Komut | Ne yapar |
|---|---|
| `lanti lib cite KEY…` | Atıfı yazar, örneğin `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | Bu makalelerin kaynakçasını yazar; anahtar verilmezse projenin tamamınınkini |
| `lanti lib cite --collection YOL` | Bir koleksiyonun kaynakçasını yazar |
| `lanti lib style search SÖZCÜKLER…` | Adıyla stil arar; `--kind numeric` ve `--field biology` aramayı daraltır |
| `lanti lib style set STİL` | Projenin stilini belirler; `--locale` dili seçer, `--copy` stilin dosyasını da projeye koyar |
| `lanti lib style unset` | Projenin stilini kaldırır |
| `lanti lib style list` | Eklediğiniz stilleri gösterir |
| `lanti lib style add DOSYA` | Bir `.csl` dosyasından veya web adresinden stil ekler |
| `lanti lib style remove ID` | Eklediğiniz bir stili çöp sepetine taşır |
| `lanti lib style check DOSYA` | Bir `.csl` dosyasında neyin, hangi satırda yanlış olduğunu söyler |

`--style` yoksa projenin stili, o da yoksa APA kullanılır. Dili `--locale tr-TR` belirler.

Tek bir makale için `--locator "p. 5"` yeri belirtir, `--prefix` ve `--suffix` öncesine ve sonrasına sözcük ekler, `--suppress-author` yazarları çıkarır.

`-o` bir dosyaya yazar: `.rtf`, `.html`, `.md` veya `.txt`. Dosya yoksa biçimi `--format` ile seçin. Sayfa numarası olan makalelere web adresi yazılmaz; yazılması için `--urls` ekleyin.

## Bir makalenin içinde {#pdf}

PDF isteyen her komutta `@KEY`, kitaplığınızdaki bir makaleyi gösterir. Dosya yolu da yazabilirsiniz.

| Komut | Ne yapar |
|---|---|
| `lanti text @KEY --pages 3-5` | Metni alır |
| `lanti search @KEY "sözcükler"` | Tek bir makalede arar |
| `lanti grep "sözcükler" "refs/**/*.pdf"` | Çok sayıda PDF’nin metninde arar |
| `lanti outline @KEY` | İçindekiler |
| `lanti render @KEY --pages 1 -o page.png` | Bir sayfayı resme dönüştürür |
| `lanti annotate @KEY --quote "metin"` | [Bir cümleyi vurgular](/tr/docs/agents/#annotate) |
| `lanti annotations @KEY` | Ek açıklamaları listeler |
| `lanti annotate edit @KEY --id ID --text "…"` | Bir ek açıklamanın yorumunu, `--color` ile de rengini değiştirir |
| `lanti annotate delete @KEY --id ID` | Bir ek açıklamayı siler |
| `lanti annotate export @KEY -o DOSYA.xfdf` | Ek açıklamaları dışa aktarır |
| `lanti annotate import DOSYA --to @KEY` | Ek açıklamaları içe aktarır |
| `lanti takeoff @KEY --csv DOSYA.csv` | Ölçümleri tablo olarak yazar |
| `lanti ocr @KEY` | Taranmış belgedeki metni tanır. Linux’ta modellerin inmesi için önce uygulamada bir kez taranmış belge açın. Windows’ta bunu yapmak sonucu daha doğru kılar |

Genel olarak PDF’ler için onlarca komut daha vardır: birleştirme, bölme, döndürme, sıkıştırma, şifreleme, imzalama, form doldurma, iki sürümü karşılaştırma ve benzerleri. `lanti --help` çıktısına bakın. Bu komutlar kitaplığınızdaki bir PDF’yi hiçbir zaman değiştirmez, Lanti’nin onunla birlikte tuttuğu dosyaların üzerine de yazmaz: başka bir dosyaya yazmak için `-o` kullanın.

## Ayarlar ve günlükler {#paths}

`lanti paths`; ayar dosyasının, günlüklerin ve proje listenizin nerede olduğunu ve geçerli klasörün hangi projede bulunduğunu yazar. Bir betikte kullanmak üzere tek bir yol yazdırmak için adını ekleyin:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Güncelleme {#update}

Uygulamayla gelen komut, uygulamayla birlikte güncellenir. Komutu tek başına yüklediyseniz `lanti update` onu en yeni sürümle değiştirir, `lanti update --check` ise yalnızca yeni sürüm olup olmadığını söyler.

## Betiklerde {#scripts}

- `--json` çıktıyı JSON olarak verir. Bu durumda yanlış seçenekler dahil bütün hatalar da standart hata akışına, bir kod ve çoğu zaman bir ipucuyla JSON olarak yazılır.
- Kitaplığınızı değiştiren komutlar `--dry-run` seçeneğini kabul eder; ne olacağını söyler, hiçbir şeyi değiştirmez.
- `lanti schema lib-list`, `lanti lib list` çıktısını açıklar, diğerleri için de aynı yol izlenir; `lanti commands --json` bütün komutları, seçenekleri ve hata kodlarını listeler.
- `lanti batch` standart girdiden çok sayıda görev okur ve bunları aynı anda çalıştırır.
- Komutlar hiçbir zaman durup soru sormaz.

| Çıkış kodu | Anlamı |
|---|---|
| 0 | Başarılı |
| 1 | Çalıştı ama yanıt olumsuz: makale zaten var veya tanınamadı, `grep` veya `lib style search` hiçbir şey bulamadı, `lib cite` için atıf yapılacak bir şey yoktu, `lib check` veya `lib style check` hata buldu, `--strict` ile yapılan dönüştürmede bilgi kaybolacaktı ya da yeniden adlandırma, taşıma veya silme yapıldı ama ona giden bir bağlantı düzeltilemedi |
| 2 | Yanlış seçenekler ya da böyle bir proje, öğe veya koleksiyon yok |
| 3 | Bir dosya okunamadı veya yazılamadı ya da başka bir program projeyi sürekli değiştirdi |
| 4 | Bir dosya bozuk veya anlamsız |
| 5 | Parola gerekiyor |
| 6 | Başka bir hata |
| 7 | Belge tarayıcısında sorun |
| 8 | Ağda veya çevrimiçi bir hizmette hata oluştu |
