# Atıf yapma

Her makalenin `vaswani2017attention` gibi bir atıf anahtarı vardır. Yazarken makaleyi bu anahtarla gösterirsiniz, kaynakçayı BibTeX halleder. Lanti [kaynakçayı kendisi de oluşturabilir](#styles), hem de istediğiniz stilde.

## Kopyalama {#copy}

Bir makale seçip ayrıntılarında “Atıf anahtarını kopyala”yı veya “BibTeX’i kopyala”yı tıklayın. İkisi de sağ tıklama menüsünde bulunur. Birkaç makale seçiliyse hepsini alırsınız; anahtarlar virgülle ayrılır, `\cite{}` içine hazırdır.

## Projenin tamamını dışa aktarma {#export}

“Dosya › BibTeX’i dışa aktar…” bütün projeyi tek bir `.bib` dosyasına yazar. Hangi koleksiyona bakıyor olursanız olun, dosyada her zaman bütün makaleler bulunur.

Komut satırı da aynısını yapar; komutu, yazınızı derleyen betiğe koyabilirsiniz:

```sh
lanti lib bib -o references.bib
```

## Bazı makaleleri dışa aktarma {#export-some}

Bir makaleye, seçtiğiniz birkaç makaleye veya bir koleksiyona sağ tıklayıp “Dışa Aktar”ı seçin: BibTeX, RIS, CSL JSON veya EndNote XML. Koleksiyonla birlikte içindeki koleksiyonlar da aktarılır.

## Alanları dışarıda bırakma {#fields}

Kopyaladığınız BibTeX’te özet ve dosyanın bilgisayarınızdaki yolu bulunmaz. Hangi alanların dışarıda kalacağını “Ayarlar › Genel” bölümündeki “Dışarıda bırakılan alanlar”dan seçin. Kitaplığınızda hepsi durur.

Dışa aktarırken önce makalelerde hangi alanların bulunduğunu görürsünüz. İşaretledikleriniz dosyaya yazılmaz; ayarlardaki alanlar baştan işaretlidir.

Komut satırında alanları yazın:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## Yazınızda {#write}

**LaTeX**

```tex
The Transformer relies on attention alone~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
The Transformer relies on attention alone @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
The Transformer relies on attention alone [@vaswani2017attention].
```

Atıfların nasıl görüneceğini bu araçlar belirler.

## Kaynakça ve atıf stilleri {#styles}

Lanti atıfları ve kaynakçayı kendisi de yazabilir, hem de [11.000’den fazla stilde](/tr/docs/styles/). Kopyalayıp Word’e, LibreOffice’e, Google Dokümanlar’a veya bir e-postaya yapıştırın.

Bu programlar için eklenti yoktur, bu yüzden yapıştırdığınız metin kendiliğinden değişmez. Markdown ile yazıyorsanız Pandoc aynı `.csl` stilleriyle Word dosyasını oluşturabilir:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## TeX ile PDF arasında geçiş {#synctex}

LaTeX kullanıyorsanız Lanti, yazmakta olduğunuz metnin PDF’sini gösterip düzenleyicinizle eşgüdümlü tutabilir. Metni `-synctex=1` ile derleyin; `latexmk -synctex=1` de olur.

- **PDF’den kaynağa:** ⇧⌘ (Ctrl+Shift) tuşlarını basılı tutup tıklayın ya da sağ tıklayıp “TeX kaynağına atla”yı seçin. Önce “Ayarlar › Okuyucu” bölümünde düzenleyicinizi seçin: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX veya başka bir program.
- **Kaynaktan PDF’ye:** Düzenleyicinizin şu komutu çalıştırmasını sağlayın; dosya ve satır yerine düzenleyicinin kendi değişkenlerini yazın:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Atıf anahtarları {#keys}

Anahtar, makaleyi eklediğinizde oluşturulur: ilk yazarın soyadı, yıl ve başlığın anlam taşıyan ilk sözcüğü. Çince adlar ve başlıklar pinyin ile yazılır. Anahtar kullanılıyorsa sonuna `a` veya `b` eklenir.

Bundan sonra kendiliğinden hiç değişmez, çünkü onu yazınızda kullanmış olabilirsiniz.

Değiştirmek için ayrıntılarda atıf anahtarını tıklayın, yenisini yazıp Return tuşuna basın. Klasörün adı, PDF’nin adı ve BibTeX’teki anahtar birlikte değişir. Kendi metninizi siz güncelleyin.

Anahtarda harf, rakam, `_`, `-` ve `.` bulunabilir; anahtar harf veya rakamla başlar.

## Künye bilgilerini değiştirme {#edit}

Bilgileri ayrıntılar bölümünde düzenleyin ya da öğenin klasöründeki `ref.bib` dosyasını istediğiniz düzenleyiciyle açın. Lanti, internette bulduklarını değişikliklerinizin üzerine yazmaz.

Ayrıntılar bölümünde, göründüğü gibi düz metin yazarsınız. BibTeX’in gerektirdiklerini Lanti ekler: büyük harfleri korunması gereken sözcükleri `{BERT}` örneğindeki gibi süslü ayraç içine alır, `&` ve `%` gibi işaretlerin önüne ters eğik çizgi koyar. Değiştirmedikleriniz eskiden yazıldığı gibi kalır.
