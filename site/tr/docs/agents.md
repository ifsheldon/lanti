# Yapay zekâ aracılarıyla çalışma

Lanti’yle birlikte `lanti` komutu gelir. Codex ve Claude Code gibi yapay zekâ aracıları bu komutla makale bulur, okur ve önemli yerleri vurgular. Ekledikleri, açık olan makalenizde hemen ve kendi adlarıyla görünür.

Lanti’nin içinde yapay zekâ yoktur ve makalelerinizi hiçbir zaman bir modele göndermez. Bir aracının okuduklarını sağlayıcısına gönderip göndermediği, kullandığınız aracıya bağlıdır.

## Kurulum {#setup}

“Ayarlar › Genel” bölümündeki “Komut satırı ve yapay zekâ aracıları” iki şey yükler:

- **`lanti` komutu.** macOS’ta buradan yükler ve kaldırırsınız. Linux ve Windows’ta uygulamayla birlikte yüklenir.
- **Yapay zekâ aracıları için skill.** Aracıya Lanti’yi nasıl kullanacağını anlatan yönergeler. `~/.claude/skills` (Claude Code) ve `~/.agents/skills` (Codex ve diğerleri) klasörlerine konur, uygulamayla birlikte güncellenir.

Lanti bunları ilk açılışta da sorar. Skill’i komut satırından yüklemek için:

```sh
lanti skill install
```

Yapay zekâ aracınız skill desteklemiyorsa ona `lanti --help` komutunu çalıştırmasını söyleyin.

## Deneyin {#try}

Yapay zekâ aracınızı proje klasöründe açın ve isteğinizi gündelik dille yazın:

- “arXiv’deki 1706.03762’yi transformers koleksiyonuna ekle.”
- “2020’den bu yana pekiştirmeli öğrenme üzerine hangi makalelerim var?”
- “@vaswani2017attention makalesini oku, eğitim maliyetinden söz ettiği yeri vurgula ve bir yorum ekle.”
- “draft.tex içindeki her atfı denetle. Makale gerçekten bunu mu söylüyor?”
- “Okumadığım makaleleri konularına göre koleksiyonlara ayır.”
- “draft.md’de atıf yapılan makalelerin APA kaynakçasını hazırla.”

## Bir cümleyi vurgulama {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "ana fikir" --by Claude
```

- `@` işaretinden sonra atıf anahtarı gelir.
- `--quote`, makaleden alınan metindir. Yerini Lanti bulur. Metin yoksa ya da birden çok yerde geçiyorsa hata alırsınız ve hiçbir şey yazılmaz.
- `--page` isteğe bağlıdır. Yazmazsanız makalenin tamamında aranır.
- `--by`, aracının adıdır; böylece onun ek açıklamalarını kendinizinkilerden ayırt edersiniz.
- `--kind` için `underline`, `squiggly`, `strikeout` veya `note` (bu, `--comment` ister) de yazılabilir; `--color` rengi değiştirir.

Bir makaledeki bütün ek açıklamaları listelemek için:

```sh
lanti annotations @vaswani2017attention
```

Bu listede her birinin bir kimliği vardır. Değiştirmek ya da silmek için onu kullanın:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "3. bölümü destekliyor"
lanti annotate delete @vaswani2017attention --id ID
```

## Kaynakça hazırlama {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

İlk komut, belirttiğiniz makalelerin kaynakçasını yazar; hiçbirini belirtmezseniz projenin tamamınınkini yazar. `--style` verilmezse projenin stili, o da yoksa APA kullanılır. İkinci komut bir [stili](/tr/docs/styles/) adıyla bulur.

## Dosyaları okuma ve yazma {#files}

`lanti lib tag` makalelere etiket verir, etiketleri kaldırır ve yeniden adlandırır; `lanti lib file edit` ise bir `ref.bib` dosyasındaki künye bilgilerini değiştirir. Not yazmak için ayrı bir komut yoktur. Aracılar [proje klasöründeki](/tr/docs/files/) dosyaları doğrudan düzenler, sonra her şeyin yolunda olduğundan emin olmak için `lanti lib check` komutunu çalıştırır.

## Aracıların bozamayacağı şeyler {#safety}

- `lanti` komutları bir makalenin PDF’sini hiçbir zaman değiştirmez. Düzenlemeler bir kopyaya yazılır ve hiçbir çıktı, Lanti’nin makaleyle birlikte tuttuğu dosyaların yerini alamaz.
- Kitaplığınızı değiştiren komutlar `--dry-run` seçeneğini kabul eder; bu seçenek yalnızca ne olacağını söyler.
- Projeniz Git’teyse aracının değiştirdiği her şeyi görebilir ve geri dönebilirsiniz.
