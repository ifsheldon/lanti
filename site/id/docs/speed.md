# Uji kinerja

Lanti terbuka 7 kali lebih cepat daripada Zotero, mencari lebih dari dua kali lebih cepat, dan hanya memakai seperempat memori Zotero saat sepuluh makalah terbuka.

## Hasil {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Waktu buka, 500 referensi | 115 ms | 841 ms |
| Waktu buka, 5000 referensi | 175 ms | 1058 ms |
| Pencarian, 500 referensi | 33 ms | 79 ms |
| Pencarian, 5000 referensi | 39 ms | 126 ms |
| Memori, pustaka saja, 500 referensi | 161 MB | 379 MB |
| Memori, pustaka saja, 5000 referensi | 178 MB | 426 MB |
| Memori, dengan sepuluh PDF terbuka | 367 MB | 1566 MB |
| Dari jumlah itu, driver grafis | 72 MB | 101 MB |

Diukur pada 24 Desember 2026. Setiap angka adalah median: dari sepuluh kali percobaan untuk waktu buka dan pencarian, dan dari lima kali untuk memori.

## Cara kami mengukurnya {#method}

Versi pengembangan Lanti dan Zotero 11.0 dijalankan di komputer Linux yang sama dengan kartu grafis NVIDIA, dalam jendela 1920×1080, dengan referensi dan PDF yang sama, dan keduanya menggambar dengan kartu grafis.

- **Waktu buka:** dari membuka aplikasi sampai referensi pertama muncul di layar.
- **Pencarian:** pencariannya saja, sampai hasilnya muncul di layar. Zotero menunggu dulu setengah detik setelah Anda berhenti mengetik. Kami menekan Return, yang membuatnya langsung mencari, jadi waktu tunggu itu tidak dihitung.
- **Memori:** semua yang dipakai aplikasi, tidak termasuk memori di kartu grafis. Bagian driver grafis adalah file milik driver itu sendiri, yang dimuat setiap aplikasi yang menggambar dengan kartu grafis.

## Yang perlu diingat {#caveats}

- Kedua aplikasi sudah pernah dibuka sebelumnya. Pembukaan pertama setelah komputer dinyalakan lebih lama, dan itu tidak kami ukur.
- Ini hasil dari satu komputer. Kami belum mengukur di macOS atau Windows.
- Angka di komputer Anda akan berbeda, tergantung komputer dan pustaka Anda.

Skrip dan metode lengkapnya terbuka untuk umum, [di docs/perf dalam kode sumber](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (dalam bahasa Tionghoa).
