# Proje klasörü

Proje sıradan bir klasördür ve içindeki dosyalar kitaplığın ta kendisidir. Başka bir yerde saklı bir veri tabanı yoktur. Dosyaları bir düzenleyicide değiştirin, betiklerle işleyin veya bir yapay zekâ aracısına değiştirtin; Lanti sonucu hemen gösterir.

## Nasıl görünür {#layout}

```
my-research/
  lanti.toml                      projeyi belirtir, ayarlarını tutar
  refs/                           makaleler burada
    transformers/                 bir koleksiyon
      vaswani2017attention/       bir makale, adı atıf anahtarı
        vaswani2017attention.pdf
        ref.bib                   künye bilgileri
        metadata.toml             etiketler ve eklenme zamanı
        lock.toml                 PDF’nin kaynağı ve sağlama toplamı
        annotation.jsonc          ek açıklamalar
        assets/                   notlar, slaytlar, videolar
    course/week1/                 başka bir koleksiyon
      vaswani2017attention/
        link.toml                 yukarıdaki makaleye bağlantı
```

Kendi metniniz ve kodunuz da proje klasöründe durabilir. Lanti yalnızca `refs/` klasörüyle ilgilenir.

## Dosyalar tek tek {#each}

| Dosya | İçinde ne var | Düzenleyebilir miyim? |
|---|---|---|
| `lanti.toml` | Projenin adı, atıf stili ve öbür ayarları | Evet |
| `KEY.pdf`, `KEY.epub` | Makale | Düzenlemeseniz iyi olur: ek açıklamaların yeri kayar |
| `ref.bib` | Tek bir BibTeX kaydı | Evet |
| `metadata.toml` | Etiketler ve eklenme zamanı | Evet |
| `annotation.jsonc` | Ek açıklamalar | Evet |
| `KEY.pdf.ocr.json` | Taranmış belgede tanınan metin | Lanti yazar |
| `assets/` | Makaleyle ilgili diğer her şey | Evet, istediğinizi koyun |
| `lock.toml` | Her PDF’nin indirme adresi ve sağlama toplamı | Lanti yazar |
| `link.toml` | Başka bir koleksiyondaki öğeyi gösterir | Lanti yazar |

Düzenledikten sonra her şeyin hâlâ okunabildiğini denetleyin:

```sh
lanti lib check
```

Atıf anahtarını klasörün adını değiştirerek değil, uygulamada veya `lanti lib rename` ile değiştirin: anahtar birkaç dosyanın içinde de yazılıdır.

## Projenin ayarları {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

Bu, `lanti.toml` dosyasıdır. Her satırı isteğe bağlıdır, boş bir dosya da yeter.

- `name`, projenin uygulamadaki adıdır. Yoksa klasörün adı kullanılır.
- `refs`, makalelerin bulunduğu klasörlerdir.
- `style`, [atıf stilidir](/tr/docs/styles/#project); böylece projesi olan herkes aynı atıfları elde eder. Lanti ile gelmeyen bir stil için `.csl` dosyasını `lanti.toml` dosyasının yanına koyun ve buraya dosyanın adını yazın.
- `locale`, kendi dilini belirlemeyen stillerde atıfların dilidir.
- `related`, [ilişkilendirdiğiniz makaleleri](/tr/docs/library/#related) içerir, her satırda bir grup.

İçine yazdığınız yorumlar korunur.

## Künye bilgileri {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Her dosyada tek bir kayıt vardır ve anahtarı klasörün adıdır. Türkçe karakterleri, aksanlı harfleri ve Çince karakterleri olduğu gibi yazın. Film ya da konuşma gibi BibTeX’te türü olmayan şeyler `@misc` olarak yazılır; ne oldukları `entrysubtype` alanında durur.

## Etiketler {#metadata}

```toml
tags = ["nlp", "dikkatle oku"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` isteğe bağlıdır. `assets/` içindeki dosyalardan burada listelenenlerin sağlama toplamı da `lock.toml` dosyasına yazılır.

## Ek açıklamalar {#annotations}

Her ek açıklama kendi satırındadır; böylece Git hangisinin eklendiğini veya değiştiğini gösterir.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "ana fikir", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` işaretlenen metin, `comment` üzerine yazılan yorum, `by` ise ekleyenin adıdır.
- `quads` gibi konumlar PDF’nin kendi koordinatlarıyla yazılır. Ek açıklama eklemek için [`lanti annotate`](/tr/docs/agents/#annotate) daha kolaydır, çünkü konumu sizin yerinize hesaplar.
- Kitaplarda `page` ve `quads` yerine `chapter` ve `at` bulunur: ek açıklamanın hangi bölümde ve hangi karakterlerde olduğu.
- `//` ile yorum yazabilirsiniz. Kendi satırında duran yorumlar korunur.

Bu dosyalardan birinin biçimini eksiksiz görmek için örneğin şunu çalıştırın:

```sh
lanti schema annotation.jsonc
```

## Projede olmayanlar {#outside}

Kaldığınız sayfa, okuduklarınız, pencerelerin ve listelerin düzeni ve ayarlarınız yalnızca bu bilgisayarda, projenin dışında tutulur. Bunlar kaybolsa bile makaleleriniz ve ek açıklamalarınız yerinde durur.

| Sistem | Ayarlar | Diğerleri | Günlük |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | aynı klasör | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | bir önceki klasörde `Logs` |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | bir önceki klasörde `logs` |

Kendi bilgisayarınızda nerede olduklarını görmek için şunu çalıştırın:

```sh
lanti paths
```

- **Ayarlar** `settings.toml` dosyasındadır. Bütün ayarlar, varsayılan değerleri ve birer açıklamayla burada listelenir; Ayarlar penceresinde bulunmayan birkaçı da vardır. Dosyayı düzenleyin, Lanti’nin penceresine döndüğünüzde değişiklik görünür.
- **Günlük** son 3 günü tutar. Bunu “Ayarlar › Sorun Giderme” bölümünde değiştirebilirsiniz.
