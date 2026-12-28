# Atıf stilleri

Atıf stili, atıfların ve kaynakçanın nasıl görüneceğini belirler: APA, IEEE, Nature, GB/T 7714 veya derginizin istediği stil. Lanti 11.000’den fazla stille gelir. Yüklemeniz gereken bir şey yoktur, çevrimdışı da çalışırlar.

## Stil bulma {#find}

Stil seçtiğiniz yerde adının bir parçasını yazın: `JAMA`, `7714` veya `nature` gibi. Seçili makaleler hem metin içinde hem kaynakçada hemen o stille görünür; aradığınız stil olup olmadığını böylece anlarsınız.

Listeyi atıf biçimine (yazar ve yıl, numara, dipnot) ve konuya göre de daraltabilirsiniz. Birçok dergi bir başkasıyla aynı stili kullanır; hangisiyle aynı olduğu listede yazar. Dili en altta seçersiniz, stilin kendi dili varsa değiştirilemez.

Komut satırında:

```sh
lanti lib style search jama
```

Her satırın başında stilin kimliği (ID) bulunur. `--style` seçeneğine bunu yazarsınız.

## Kaynakça oluşturma {#bibliography}

Seçili makalelere veya bir koleksiyona sağ tıklayıp kaynakça oluşturun. Projenin tamamı için de oluşturabilirsiniz. Kopyalamadan, yazdırmadan veya RTF, HTML ya da Markdown olarak kaydetmeden önce tamamını görürsünüz. RTF dosyalarını Word ve LibreOffice açar. Yılı eksik olan makaleler işaretlenir; tıklayıp tamamlayabilirsiniz.

Hızlıca kopyalamak için makaleleri seçin, kaynakça için ⇧⌘C (Ctrl+Shift+C), atıf için ⌥⌘C (Alt+Shift+C) tuşlarına basın ve yazdığınız yere yapıştırın. İtalikler korunur. Genellikle kullandığınız stili ayarlardan seçersiniz.

Yapıştırdığınız metin kendiliğinden değişmez. Sonradan başka bir makaleye atıf yaparsanız kaynakçayı yeniden kopyalayın.

Komut satırı da aynısını yapar:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

İlk komut, projenin tamamının kaynakçasını bir dosyaya yazar. İkincisi `(Vaswani et al., 2017, p. 5)` çıktısını verir. Gerisi [Komut satırı](/tr/docs/cli/#cite) sayfasında.

## Projede tek stil {#project}

Kaynakça oluştururken bir stil seçin ve önizlemenin altındaki “Bu projede hep bunu kullan” kutusunu işaretleyin. Böylece projede çalışan herkes aynı atıfları elde eder. Kutunun yanında, proje klasöründeki `lanti.toml` dosyasına yazılacak satır durur:

```toml
style = "ieee"
```

Bunu geri alabilir veya işareti sonradan kaldırabilirsiniz.

Kendi eklediğiniz stil, başkalarında olmadığı için dosya olarak projeye de konur. Lanti ile gelen stillerde ikinci bir kutu vardır: “Stilin dosyasını da projeye koy”. Bunu işaretlerseniz `lanti.toml` dosyasına `ieee.csl` gibi bir dosya adı yazılır ve yeni bir Lanti sürümü daha yenisini getirse bile stil şimdiki gibi kalır.

Komut satırı da aynısını yapar:

```sh
lanti lib style set ieee
lanti lib style set apa --locale tr-TR
lanti lib style unset
```

`--locale` dildir. `--copy` stilin dosyasını da projeye koyar, `--dry-run` ise yalnızca neyin değişeceğini gösterir.

`lanti.toml` dosyasına kendiniz de yazabilirsiniz: `style` bir stilin kimliği veya proje klasöründeki bir `.csl` dosyası, `locale` ise dildir. Projenin stili kullanılamıyorsa veya yalnızca sizde varsa `lanti lib check` bunu söyler.

## Çince ve İngilizce GB/T 7714 {#gbt7714}

`7714` diye arayın ve adında “双语” (iki dilli) geçen bir stil seçin. 2025 ve 2015 sürümleri vardır; her birinin numaralı, yazar ve yıllı ve notlu biçimleri bulunur. Çince eserlerde “等”, İngilizce eserlerde “et al.” yazılır:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti dili başlıktan anlar.

## Kendi stilinizi ekleme {#own}

Derginiz veya üniversiteniz size bir `.csl` dosyası verdiyse dosyayı stil seçtiğiniz pencereye sürükleyin veya listenin en altından ekleyin. Dosyada bir yanlışlık varsa Lanti bunun ne olduğunu ve hangi satırda bulunduğunu söyler.

Komut satırında bir dosya veya web adresi verebilirsiniz:

```sh
lanti lib style add my-journal.csl
```

Aynı kimliğe sahip bir stil, daha önce eklediğinizin yerine geçer. `lanti lib style list` eklediğiniz stilleri gösterir. 2010 öncesinin eski biçimindeki stiller kullanılamaz.

## Bir stili değiştirme {#change}

`.csl` düz metin dosyasıdır; istediğiniz metin düzenleyicisinde değiştirebilir veya bunu aracınızdan isteyebilirsiniz. İhtiyacınıza yakın bir stilden başlayın: hepsi GitHub’da, [CSL projesinde](https://github.com/citation-style-language/styles) ve [Çince Zotero topluluğunda](https://github.com/zotero-chinese/styles) bulunur. Başka bir adla kaydedip içindeki `<title>` ve `<id>` değerlerini değiştirin, böylece özgün stil de kalır. Dosyaya neler yazılabileceğini [CSL belgeleri](https://docs.citationstyles.org) açıklar.

Her değişiklikten sonra dosyayı denetleyin ve sonuca bakın:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` her hatayı satırıyla birlikte gösterir:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

İstediğiniz gibi olunca Lanti’ye ekleyin ya da proje klasöründe bırakıp adını `lanti.toml` dosyasına yazın.

## Stilleri kimler hazırlıyor {#authors}

Stiller, [Citation Style Language projesinin](https://citationstyles.org) ve Çince Zotero topluluğunun eseridir. Çok sayıda yazar bunları [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) lisansıyla paylaşır. Hepsine teşekkür ederiz.

Dergi adlarının kısaltmaları, MEDLINE’ın dergi listesinden ve [ISSN Uluslararası Merkezi’nin](https://www.issn.org) güncel tuttuğu List of Title Word Abbreviations’tan gelir. Onlara da teşekkür ederiz.
