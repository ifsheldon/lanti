# Makale ekleme

Sürükleyin, yapıştırın ya da tarayıcınızda bir kez tıklayın. Künye bilgilerini Lanti sizin için bulur.

## PDF sürükleyin {#pdf}

Bir veya daha çok PDF’yi pencerenin üzerine sürükleyin. Bırakmadan önce nereye ekleneceklerini görürsünüz:

- Makale listesinin üzerinde: açık olan koleksiyona.
- Soldaki bir koleksiyonun üzerinde: o koleksiyona.
- Soldaki başka bir projenin üzerinde: o projeye.
- PDF’si olmayan bir öğenin üzerinde: o öğeye ek olarak.
- Sağdaki “Yalnızca aç”ın üzerinde: yalnızca açılır, kitaplığa eklenmez.

![PDF sürüklerken pencere, dosyanın nereye ekleneceğini gösterir](/pics/en-drag-light.webp)

Lanti PDF’yi kopyalar, özgün dosyanız olduğu yerde kalır.

Ardından bunun hangi makale olduğunu saptar ve künye bilgilerini bulur. arXiv PDF’lerinin ilk sayfasında arXiv numarası basılıdır, doğrudan o kullanılır. Diğerleri için ilk 5 sayfanın içeriği Zotero’nun tanıma hizmetine gönderilir. Bunu [kapatabilirsiniz](/tr/docs/privacy/). Bir kerede çok sayıda PDF bırakırsanız sırayla işlenirler. İş bitmeden çıkmak isterseniz Lanti önce sorar; isterseniz hepsi bitince kendiliğinden kapanır.

## Kitap ekleyin {#books}

EPUB’u da aynı şekilde sürükleyin. Lanti, kitabın kendisi hakkında söylediklerini okur ve içinde ISBN veya DOI varsa kalanını bulur. Kitabın metninden hiçbir şey gönderilmez.

Bir öğenin hem PDF’si hem EPUB’u olabilir. Çift tıklayınca PDF açılır.

Kopya korumalı (DRM) kitaplar eklenebilir, ama Lanti onları açamaz.

## Bir klasörü topluca ekleyin {#folder}

“Dosya › PDF veya EPUB klasörünü içe aktar…” komutunu seçin ya da klasörü pencerenin üzerine sürükleyin. Lanti önce kaç dosya bulduğunu söyler. Onayladığınızda dosyaları geçerli projeye kopyalar, içerideki klasörler de koleksiyon olur.

Klasörün kendisi olduğu gibi kalır, projeye dönüşmez. Bir klasörü bulunduğu yerde kullanmak için onu [proje olarak ekleyin](/tr/docs/library/#projects). Aynı klasörü sonra yeniden içe aktarırsanız yalnızca yeni olanlar eklenir.

## Kimlik veya adres yapıştırın {#identifiers}

Kitaplığa yapıştırın ya da “Ekle…” düğmesini tıklayıp yazın. Lanti şunları anlar:

- DOI’ler, örneğin `10.1109/CVPR.2016.90`
- arXiv kimlikleri, örneğin `1706.03762`, ya da belirli bir sürüm: `1706.03762v7`
- ISBN’ler
- DOI ve arXiv makalelerinin adresleri
- Bir PDF’nin veya EPUB’un adresi

arXiv kimliğiyle PDF de gelir. DOI ile yalnızca künye bilgileri gelir: PDF’yi öğenin üzerine kendiniz sürükleyin.

## Kaynakça dosyalarını içe aktarın {#files}

Başka bir yazılımdan veya veri tabanından dışa aktarılmış bir dosyayı sürükleyin ya da içeriğini yapıştırın. Lanti dosyanın içine bakar, bu yüzden uzantısının yanlış olması sorun değildir.

- **Yaygın biçimler:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Kütüphane katalogları:** MARC, MARCXML, MAB2, MODS, METS
- **Diğerleri:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, DataCite ve OpenAlex’in JSON’u, tarayıcıdan dışa aktarılan yer imleri

BibTeX’teki atıf anahtarları mümkün olduğunca korunur. Dosyalar UTF-8 veya UTF-16 olmalıdır. Kaynakça dosyasından eklerken internete bağlanılmaz ve PDF indirilmez. Dosyada kitaplıkta karşılığı olmayan alanlar varsa Lanti dışarıda bıraktıklarını tek tek söyler.

## Eklemeden açın {#open-file}

`.bib`, RIS veya benzeri bir dosyayı kitaplığa eklemeden tek başına da açabilirsiniz: sağdaki “Yalnızca aç”ın üzerine bırakın ya da “Dosya › Aç…” komutunu kullanın. Sonra şunları yapabilirsiniz:

- Alanları ve atıf anahtarlarını değiştirip ⌘S (Ctrl+S) ile kaydedin. `.bib` dosyasında yalnızca değiştirdiğiniz yerler yeniden yazılır, yorumlar ve düzen korunur. Diğer biçimler yeni bir `.bib` olarak kaydedilir.
- Dosyayı BibTeX, RIS, CSL JSON veya EndNote XML biçimine dönüştürün. Yeni biçime sığmayan bir şey varsa kaydetmeden önce listesini görürsünüz.
- Yinelenenleri bulun ve kayıtlara tek bir kurala uyan atıf anahtarları verin.
- Kayıtların bir kısmını veya tamamını kitaplığınıza ekleyin.

Bu dosyaları çift tıklayarak açmak için “Ayarlar › Genel” bölümünde istediğiniz türleri işaretleyin. Kendi derlediğiniz uygulamada bu seçenek yoktur.

## Boş bir öğeyle başlayın {#blank}

“Dosya › Yeni öğe” altında dergi makalesi, kitap veya doktora tezi gibi bir tür seçip bilgileri sağda doldurun. Tab tuşu sonraki alana geçirir. Başlık veya yazar yazıldığında Lanti uygun bir atıf anahtarı önerir.

## Tamamlanacak öğeler {#incomplete}

Bir PDF tanınamazsa ya da eklediğiniz sırada çevrimdışıysanız PDF yine eklenir ve “Tamamlanacak” olarak işaretlenir. Öğeyi seçin, sonra:

- yeniden aramak için “Yeniden dene”yi tıklayın,
- DOI’sini bulup DOI alanına yazın ve “Yeniden dene”yi tıklayın veya
- bilgileri kendiniz doldurun.

DOI, arXiv kimliği ve ISBN için internet gerekir. Çevrimdışıysanız hiçbir şey eklenmez, daha sonra “Yeniden dene”yi tıklayabilirsiniz.

Kaynak olmayan bir şeyi de, örneğin bir resmi veya Word belgesini, sürükleyebilir ya da yapıştırabilirsiniz. Lanti önce sorar, sonra onun için tamamlayacağınız bir öge oluşturur.

Atıf anahtarı sonradan kendiliğinden değişmez. Lanti yenisini isteyip istemediğinizi sorar.

## Zaten sizde olan makaleler {#duplicates}

- **Aynı makale.** Dosyası, DOI’si veya arXiv kimliği, kitaplarda da ISBN’si aynıysa yeniden eklenmez, sizdekine götürülürsünüz. İki tane olmasını gerçekten istiyorsanız “Yine de ekle”yi tıklayın.
- **Belki aynı makale.** Başlığı, ilk yazarı ve yılı aynıysa eklenir, Lanti hangisine benzediğini söyler.
- **Bir arXiv makalesinin başka sürümü.** Lanti PDF’nin değiştirilmesini mi yoksa ikisinin de tutulmasını mı istediğinizi sorar. Değiştirirseniz ek açıklamalarınız, metinlerinin yeni yerine taşınır. Metni bulunamayanlar “Konumu Bulunamadı” olarak işaretlenir.
