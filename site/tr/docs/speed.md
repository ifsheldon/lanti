# Hız karşılaştırması

Lanti, Zotero’dan 7 kat hızlı açılır, 2 kattan da hızlı arar ve on makale açıkken Zotero’nun dörtte biri kadar bellek kullanır.

## Sonuçlar {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Açılış, 500 kaynak | 115 ms | 864 ms |
| Açılış, 5000 kaynak | 199 ms | 1039 ms |
| Arama, 500 kaynak | 33 ms | 78 ms |
| Arama, 5000 kaynak | 36 ms | 110 ms |
| Bellek, yalnızca kitaplık, 500 kaynak | 171 MB | 385 MB |
| Bellek, yalnızca kitaplık, 5000 kaynak | 188 MB | 432 MB |
| Bellek, on PDF açıkken | 365 MB | 1548 MB |
| Bunun grafik sürücüsüne düşen kısmı | 81 MB | 112 MB |

25 Aralık 2026’da ölçüldü. Her sayı bir ortancadır: açılış ve aramada on, bellekte beş ölçümün ortancası.

## Nasıl ölçtük {#method}

Lanti’nin geliştirme sürümü ile Zotero 11.0; NVIDIA ekran kartı olan aynı Linux bilgisayarda, 1920×1080 pencerelerde, aynı kaynaklar ve PDF’lerle çalıştı. İkisi de çizim için ekran kartını kullandı.

- **Açılış:** Uygulamanın açılmasından ilk kaynağın ekranda görünmesine kadar.
- **Arama:** Aramanın kendisi, sonuçların ekranda görünmesine kadar. Zotero, siz yazmayı bıraktıktan sonra önce yarım saniye bekler. Biz Return tuşuna bastık; bu, Zotero’nun hemen aramasını sağlar, dolayısıyla o bekleme sayılmadı.
- **Bellek:** Uygulamanın kullandığı her şey; ekran kartındaki bellek dahil değildir. Grafik sürücüsünün payı, sürücünün kendi dosyalarıdır; ekran kartıyla çizim yapan her uygulama bunları yükler.

## Aklınızda bulunsun {#caveats}

- İki uygulama da daha önce açılmıştı. Bilgisayar açıldıktan sonraki ilk açılış daha uzun sürer, onu ölçmedik.
- Bunlar tek bir bilgisayarın sonuçları. macOS’ta ve Windows’ta ölçüm yapmadık.
- Sizin sayılarınız bilgisayarınıza ve kitaplığınıza göre değişir.

Betikler ve yöntemin tamamı herkese açıktır: [kaynak kodunda docs/perf](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (Çince).
