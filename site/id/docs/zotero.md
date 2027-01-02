# Pindah dari Zotero

Lanti dapat menyalin seluruh pustaka Zotero Anda: item, koleksi, tag, catatan, file, dan anotasi di PDF. Tidak ada yang berubah di Zotero, dan Anda tetap dapat memakai keduanya.

## Impor {#import}

1. Saat pertama kali dibuka, Lanti menawarkan impor ini jika Anda punya Zotero. Setelah itu, pilih “Impor dari Zotero…” di menu File, atau klik pilihan itu di pustaka yang masih kosong.
2. Lanti mencari sendiri pustaka Zotero Anda. Jika tidak ditemukan, pilih folder yang berisi `zotero.sqlite`.
3. Pilih yang akan diimpor. Selain Pustaka Saya, Anda dapat memilih pustaka grup; masing-masing masuk ke koleksi dengan namanya sendiri.
4. Klik “Impor”.

Zotero boleh tetap terbuka. Pustaka dari Zotero 5 dan yang lebih baru dapat diimpor. Jika Anda berhenti di tengah jalan, impor lagi dan Lanti mengambil sisanya.

Impor juga bisa dilakukan dari baris perintah. Lakukan simulasi dulu untuk melihat apa saja yang akan dibawa:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## Apa menjadi apa {#mapping}

| Di Zotero | Di Lanti |
|---|---|
| Koleksi | Koleksi, yang berupa folder. Koleksi kosong juga ikut |
| Item di beberapa koleksi | Masuk ke salah satunya, dengan [tautan](/id/docs/library/#links) di setiap koleksi lainnya |
| Item | BibTeX di `ref.bib` |
| Kunci sitasi | Kunci dari Zotero atau Better BibTeX dipertahankan jika memungkinkan. Sisanya dibuat baru dan dicantumkan di hasil impor |
| Tag yang Anda tambahkan | Tag |
| Tag otomatis | Bidang `keywords` di BibTeX |
| Item terkait | [Makalah terkait](/id/docs/library/#related) |
| PDF atau EPUB makalah | `KEY.pdf`, `KEY.epub` |
| PDF lain, EPUB, dokumen | Lampiran item |
| Video, rekaman, gambar, tangkapan halaman web | Folder `assets/` milik item |
| File tertaut | Disalin ke dalam pustaka |
| Catatan | File Markdown di `assets/` |
| Sorotan, garis bawah, catatan, gambar, dan area di PDF dan EPUB | Anotasi Lanti, dengan letak dan warna yang sama |
| Halaman terakhir yang Anda baca | Anda melanjutkan dari sana |

## Yang tidak ikut {#left-out}

- Item di tempat sampah Zotero, dan feed.
- Gaya sitasi yang Anda tambahkan sendiri ke Zotero. Lanti sudah membawa [lebih dari 11.000](/id/docs/styles/). Untuk menambahkan yang lain, seret file `.csl`-nya ke jendela tempat memilih gaya.
- File yang tidak ditemukan. Itemnya tetap diimpor, dan hasil impor menyebutkan apa yang kurang. Anda dapat [menambahkannya nanti](#again).
- Makalah yang sudah ada di pustaka Anda, berdasarkan DOI atau ID arXiv, dan untuk buku berdasarkan ISBN. Di baris perintah, `--force` tetap mengimpornya.

## Jika Anda menambahkan makalah lagi di Zotero {#again}

Impor lagi. Yang sudah pernah diimpor tetap seperti keadaannya di Lanti. Perubahan yang Anda buat di Zotero pada item yang sudah diimpor tidak ikut terbawa. Item yang Anda hapus di Lanti akan muncul lagi jika masih ada di Zotero, jadi hapus juga di sana.

File yang sebelumnya tidak ditemukan akan ditambahkan jika sekarang sudah ada. Anotasi dan catatannya sudah ada di Lanti. Jika hasil impor menyebutkan ada file yang hilang, kembalikan file itu di Zotero, lalu impor lagi.
