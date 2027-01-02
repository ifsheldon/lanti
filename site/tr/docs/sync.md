# Eşitleme ve yedekleme

Kitaplığınız bir klasördür; diğer dosyalarınızı nasıl eşitliyorsanız onu da öyle eşitleyin. Lanti’nin kendi eşitleme hizmeti ve hesabı yoktur.

## Bulut sürücüsüyle {#cloud}

Proje klasörünü iCloud Drive, OneDrive, Dropbox veya başka bir bulut sürücüsüne koyun. Diğer bilgisayarınızda dosyaların inmesini bekleyin, sonra proje menüsünde “Proje ekle…” komutunu seçip klasörü gösterin.

Aynı makaleye iki bilgisayarda aynı anda ek açıklama eklerseniz çoğu bulut sürücüsü dosyanın iki sürümünü saklar. Bilgisayar değiştirmeden önce eşitlemenin bitmesini bekleyin.

## Git ile {#git}

PDF’ler ve sizin eklediğiniz dosyalar dışında Lanti’nin yazdığı her şey metindir. Her ek açıklama ve her BibTeX alanı ayrı bir satırda olduğundan neyin değiştiğini bir bakışta görürsünüz, birleştirmelerde de nadiren çakışma çıkar.

Makale PDF’lerinin herkese açık bir depoda yeri genellikle yoktur. Proje oluştururken Git’in onları yok saymasını sağlayın:

```sh
lanti lib init --gitignore
```

Projeniz zaten varsa `.gitignore` dosyasına şu satırları ekleyin:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Depoyu alan kişi aşağıdaki komutu çalıştırabilir. İnternetten gelen PDF’ler aynı adresten yeniden indirilir ve aynı dosya oldukları denetlenir:

```sh
lanti lib fetch
```

Kendiniz sürüklediğiniz PDF’lerin adresi yoktur, onları başka bir yolla gönderin.

## Başkalarıyla paylaşma {#share}

Klasörü veya Git deposunu paylaşın. Her ek açıklamada ekleyenin adı yazar; bu ad “Ayarlar › Genel” bölümündeki addır. Projenin bir [atıf stili](/tr/docs/styles/#project) varsa herkesin atıfları aynı görünür. Lanti’de birlikte çalışmaya yönelik başka bir özellik yoktur.

## Taşınmayanlar {#local}

Kaldığınız sayfa ve okuduklarınız her bilgisayarda ayrı ayrı hatırlanır.

## Yedekleme {#backup}

Proje klasörünün yedeğini almanız yeterlidir. Lanti henüz genç bir yazılım, bu yüzden mutlaka bir yedeğiniz olsun.
