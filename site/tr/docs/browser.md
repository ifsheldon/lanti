# Tarayıcıdan kaydetme

Chrome, Edge, Safari veya Firefox’ta bir makalenin sayfasını açın, uzantıyı tıklayın ve nereye kaydedileceğini onaylayın. Makale kitaplığınıza girer, PDF’si de arkasından gelir.

## Uzantıyı yükleme {#install}

- **Chrome:** Uzantıyı [Chrome Web Mağazası’ndan](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip) yükleyin.
- **Edge:** Uzantıyı [Microsoft Edge Eklentileri](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok) sitesinden yükleyin.
- **Safari:** Uzantı, macOS için Lanti’yle birlikte gelir. Lanti’yi bir kez açın, sonra Safari’nin ayarlarında, Genişletmeler bölümünde uzantıyı işaretleyin. Safari 18.4 veya sonrası gerekir.

Chrome ve Edge yeni uzantıları araç çubuğundaki yapboz parçasının arkasında tutar. Düğmesi hep görünsün diye uzantıyı oradan sabitleyin.

**Firefox:** Uzantı henüz mağazada yok. Şimdilik [kaynak kodundan](https://github.com/ifsheldon/lanti/tree/lanti/extension) kendiniz derleyin. Node.js, `jq`, `rsync` ve `rsvg-convert` gerekir:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

Sonuç, `target/extension/firefox` klasöründedir. `about:debugging` adresini açın, “Bu Firefox”u seçin, “Geçici eklenti yükle”yi tıklayıp bu klasördeki `manifest.json` dosyasını seçin. Firefox’u yeniden başlattığınızda uzantıyı yeniden yüklemeniz gerekir.

## Makale kaydetme {#save}

1. Makalenin sayfasında uzantının düğmesini tıklayın.
2. Makaleyi ve gireceği koleksiyonu denetleyin. İsterseniz başka bir koleksiyon seçin veya etiket ekleyin.
3. “Kaydet”i tıklayın ya da Return tuşuna basın.

Siz kaydedene kadar hiçbir şey yazılmaz. Esc iptal eder.

Chrome ve Edge’de düğmeyi ilk tıkladığınızda, uzantının ziyaret ettiğiniz sayfaları okuyup okuyamayacağı sorulur. Siz kabul edene kadar hiçbir şey okumaz.

Makale, Lanti’de en son kullandığınız projeye ve koleksiyona girer. Lanti açık değilse uzantı, açılıp açılmayacağını sorar.

Firefox’ta bir PDF tek başına açıksa bütün bunlar ayrı, küçük bir pencerede sorulur.

## Birkaç makaleyi birden kaydetme {#several}

Arama sonuçları veya bir derginin içindekiler sayfasında düğme, sayfadaki makaleleri listeler. İstediklerinizi işaretleyin. Zaten kitaplığınızda olanlar belirtilir.

## Zaten sizde olan makaleler {#duplicates}

Uzantı bunu söyler ve seçimi size bırakır: PDF’yi ekleyebilir veya değiştirebilir, yeni sürümü alabilir, ikisini de tutabilir, başka bir kopya kaydedebilir ya da her şeyi olduğu gibi bırakabilirsiniz.

## Sıradan web sayfaları {#pages}

Sayfada uzantının okuyabildiği bir makale yoksa “Web sayfası olarak kaydet”i seçerek başlığını, adresini ve tarihi saklayabilirsiniz. Lanti web sayfalarının görüntüsünü kaydetmez.

## Pencereyi açmadan kaydetme {#background}

“Ayarlar › Genel” bölümünde “Arka planda kal”ı açın. Böylece Lanti’nin penceresini kapattıktan sonra da tarayıcıdan kaydedebilirsiniz. Lanti oturum açtığınızda başlar; menü çubuğunda veya sistem tepsisinde bir simgesi olur, oradan çıkabilirsiniz. Tepsi simgelerini göstermeyen bir Linux masaüstünde (örneğin bunun için eklentisi olmayan GNOME’da) Lanti yine son penceresiyle birlikte kapanır.

## Zotero’nun uzantısıyla birlikte {#with-zotero}

Lanti’nin uzantısı Zotero’nunkini temel alır ve aynı siteleri tanır. İkisi farklı bağlantı noktaları kullanır, bu yüzden ikisi birden yüklü olabilir.
