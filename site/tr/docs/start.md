# Başlarken

Lanti, makale toplamanıza, okumanıza ve atıf yapmanıza yardımcı olur. Bu sayfada Lanti’yi yükleyecek, ilk makalenizi ekleyecek, bir cümleyi vurgulayacak ve kendi yazınızda makaleye atıf yapacaksınız.

## Yükleme {#install}

Lanti’yi [indirme sayfasından](/tr/download/) alın.

- **macOS:** `.dmg` dosyasını açıp Lanti’yi Uygulamalar klasörüne sürükleyin. Apple Silicon yongalı bir Mac ve macOS 13 veya sonrası gerekir.
- **Windows:** Yükleyiciyi çalıştırın. Henüz imzalı olmadığı için Windows bir uyarı gösterir: önce “Ek bilgi”yi, ardından “Yine de çalıştır”ı tıklayın. Kurulumdan sonra Dosya Gezgini PDF’lerin ilk sayfasını ve önizlemesini gösterir.
- **Linux:** Aşağıdaki komutu çalıştırın ya da bir paket indirip `sudo apt install ./FILE.deb` veya `sudo dnf install ./FILE.rpm` ile yükleyin. Ubuntu 22.04, Debian 12, Fedora 35 veya sonrası gerekir.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

macOS’ta, Windows’ta ve bu komutla yüklediğinizde Lanti kendini günceller. Linux paketi kullanıyorsanız yeni sürüm çıktığında haber verir, indirmek size kalır.

Windows’ta PowerShell’de şunu çalıştırarak da yükleyebilirsiniz:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Önce bir göz atmak isterseniz hiçbir şey yüklemeden [tarayıcınızda deneyin](/try/). Deneme sürümünde bir öykü ve bir makale vardır, kendi makalenizi ekleyemezsiniz ve tarayıcınızın WebGPU’yu desteklemesi gerekir.

## Yalnızca komut satırı {#cli-only}

`lanti` komutu uygulamayla birlikte gelir. Uygulamaya gerek duymadığınız bir yerde, örneğin bir sunucuda, komutu tek başına yükleyebilirsiniz.

macOS ve Linux’ta terminalde şunu çalıştırın:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Windows’ta PowerShell’de şunu çalıştırın:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

Yönetici olmanız gerekmez. Mac’in Apple Silicon yongalı olması gerekir; Linux’ta her dağıtım olur. Sonradan güncellemek için `lanti update` komutunu çalıştırın.

Komut, macOS ve Linux’ta `~/.local/bin` klasörüne yüklenir. Terminaliniz `lanti` komutunu bulamıyorsa bu klasörü `PATH` değişkeninize ekleyin.

## Kendiniz derleyin {#build}

[rustup](https://rustup.rs) ile Rust’ı, Linux’ta ayrıca `libxkbcommon-dev` paketini yükleyin. Sonra şunları çalıştırın:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

Son satır uygulamayı açar. Komut, aynı klasördeki `lanti` dosyasıdır.

## İlk açılış {#first-launch}

Lanti birkaç şey sorar. Hepsini Return tuşuyla geçebilir, sonra Ayarlar’dan istediğinizi değiştirebilirsiniz:

1. **Size nasıl hitap edileceği.** Adınız, eklediğiniz ek açıklamalara yazılır; böylece bir yapay zekâ aracısının eklediklerinden ayırt edilirler. Boş bırakabilirsiniz.
2. **Görünüm.** Dil, açık veya koyu görünüm ve bir renk.
3. **Kitaplığınızın yeri.** Başka bir yer seçmezseniz Belgeler’deki `Lanti` klasörü. Seçtiğiniz klasörde zaten bir kitaplık varsa Lanti onu kullanır. Burada PDF’lerin otomatik tanınıp tanınmayacağı da sorulur; bu özellik [PDF’lerin ilk sayfalarını Zotero’nun hizmetine gönderir](/tr/docs/privacy/).
4. **Zotero kitaplığınız**, bu bilgisayarda varsa: Hemen [Lanti’ye kopyalayabilir](/tr/docs/zotero/) ya da bu adımı atlayıp sonra Dosya menüsünden yapabilirsiniz.
5. **Bilgisayarınızla bağlantısı.** PDF’lerin, `.bib` ve `.ris` dosyalarının Lanti ile açılıp açılmayacağı, `lanti` komutunun ve yapay zekâ aracılarına yönelik yönergelerin yüklenip yüklenmeyeceği ve macOS’ta Lanti’nin arka planda kalıp kalmayacağı.

## İlk makalenizi ekleyin {#first-paper}

Şunlardan herhangi biri olur:

- Bir PDF’yi pencereye sürükleyin.
- Bir DOI’yi, arXiv kimliğini veya makalenin adresini kopyalayıp kitaplığa yapıştırın.
- Araç çubuğunda “Ekle…” düğmesini tıklayıp kendiniz yazın.

Başlık, yazarlar, yıl ve diğer bilgiler sizin için bulunur. arXiv’den eklenen makale PDF’siyle birlikte gelir.

Elinizin altında makale yok mu? Boş bir kitaplıkta “Örnek bir makaleyle dene” seçeneği çıkar.

![Kitaplık: solda koleksiyonlar ve etiketler, ortada makaleler, sağda seçili makalenin ayrıntıları](/pics/en-lib-light.webp)

## Okuyun ve vurgulayın {#read}

Bir makaleyi açmak için çift tıklayın. Bir cümle seçip araç çubuğunda “Vurgula”yı tıklayın. Vurgu hemen kaydedilir, PDF’nin kendisi değişmez.

Makaleyi yeniden açtığınızda kaldığınız yerden devam edersiniz. Okumakta olduğunuz makaleler [okuma rafında](/tr/docs/read/#shelf) durur.

## Atıf yapın {#cite}

Kitaplığa dönüp makaleyi seçin, sağdaki ayrıntılarda “BibTeX’i kopyala”yı veya “Atıf anahtarını kopyala”yı tıklayın ve yazdığınız yere yapıştırın. Word’de yazıyorsanız makaleyi sağ tıklayıp “Şu biçimde kopyala › Kaynakça” komutunu seçin: yapıştırdığınız, biçimlendirilmiş hazır bir kaynak olur. Projenin tamamını bir kerede almak için “Dosya › BibTeX’i dışa aktar…” komutunu seçin. Daha fazlası [Atıf yapma](/tr/docs/cite/) ve [Atıf stilleri](/tr/docs/styles/) sayfalarında.

## Sırada ne var? {#next}

- Zotero’dan geliyorsanız: [Zotero’dan geçiş](/tr/docs/zotero/)
- Makaleleri tek tıklamayla kaydetmek için: [Tarayıcıdan kaydetme](/tr/docs/browser/)
- Codex veya Claude’dan yardım almak için: [Yapay zekâ aracılarıyla çalışma](/tr/docs/agents/)
- Birden çok bilgisayar kullanıyorsanız: [Eşitleme ve yedekleme](/tr/docs/sync/)
