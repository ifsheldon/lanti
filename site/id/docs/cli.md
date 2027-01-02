# Baris perintah

Hampir semua yang dapat dilakukan aplikasi dengan pustaka Anda juga dapat dilakukan perintah `lanti` tanpa membuka jendela. Untuk menginstalnya, lihat [Bekerja dengan agen AI](/id/docs/agents/#setup), atau [Mulai menggunakan Lanti](/id/docs/#cli-only) untuk perintahnya saja tanpa aplikasi.

Setiap perintah punya penjelasannya sendiri, misalnya `lanti lib add --help`. `lanti --help` menampilkan daftar semuanya.

## Membuat proyek {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Perintah yang Anda jalankan di folder ini, atau di folder mana pun di dalamnya, sekarang memakai proyek ini, mirip dengan Git. Dari tempat lain, sebutkan proyeknya dengan `--project FOLDER`. `--global` berarti pustaka utama Anda.

## Pustaka {#library}

| Perintah | Fungsinya |
|---|---|
| `lanti lib add SUMBER…` | Menambahkan makalah: PDF, EPUB, DOI, ID arXiv, ISBN, alamat web, file referensi |
| `lanti lib list` | Menampilkan daftar makalah, bisa disaring menurut koleksi, tag, penulis, jurnal atau konferensi, tanggal, status baca, dan lainnya |
| `lanti lib search KATA…` | Mencari judul, penulis, editor, tahun, jurnal atau konferensi, penerbit, tag, dan kunci sitasi |
| `lanti lib show KEY` | Semua informasi tentang satu makalah |
| `lanti lib shelf` | Rak baca: yang sedang Anda baca dan yang baru |
| `lanti lib bib` | BibTeX seluruh proyek, atau hanya makalah yang disebutkan; untuk format lain, `--to ris`, `csl-json`, atau `endnote-xml`; `--without abstract` menghilangkan satu bidang |
| `lanti lib fetch` | Mengunduh PDF yang tidak ada di komputer ini, dan memeriksanya |
| `lanti lib complete KEY` | Mencari sekali lagi detail item yang perlu dilengkapi |
| `lanti lib rename LAMA BARU` | Mengubah kunci sitasi |
| `lanti lib move KEY… --collection KOLEKSI` | Memindahkan ke koleksi atau proyek lain |
| `lanti lib copy KEY… --collection KOLEKSI` | Membuat salinan terpisah |
| `lanti lib link KEY… --collection KOLEKSI` | Menambahkan tautan di koleksi lain |
| `lanti lib unlink KEY… --collection KOLEKSI` | Mengeluarkan dari koleksi tanpa menghapus |
| `lanti lib delete KEY…` | Memindahkan makalah atau koleksi ke tempat sampah |
| `lanti lib tag add TAG KEY…` | Memberi tag pada beberapa makalah; `tag rename` dan `tag remove` mengubah tag |
| `lanti lib relate KEY KEY…` | Menghubungkan makalah satu sama lain; `unrelate` melepasnya |
| `lanti lib merge KEY KEY…` | Menggabungkan salinan makalah yang sama |
| `lanti lib collection rename KOLEKSI NAMA` | Mengganti nama koleksi; tautan ke dalamnya ikut menyesuaikan |
| `lanti lib relocate KEY` | Mencari lagi letak anotasi setelah PDF berubah |
| `lanti lib export KEY --pdf -o FILE` | Mengekspor PDF beserta anotasinya |
| `lanti lib import zotero` | Mengimpor dari Zotero |
| `lanti lib import folder FOLDER` | Menyalin semua PDF dan EPUB di sebuah folder, dengan folder di dalamnya sebagai koleksi |
| `lanti lib connector` | Menerima makalah dari ekstensi browser tanpa aplikasi |
| `lanti lib check` | Memeriksa apakah ada masalah di proyek |

Pada `lib search`, tulis beberapa kata tanpa tanda kutip: `lanti lib search attention vaswani`.

Kunci sitasi dapat ditulis `KEY` atau `@KEY`.

Beberapa contoh:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## File referensi {#ref-files}

File `.bib`, RIS, atau file referensi lain yang berdiri sendiri, tanpa proyek.

| Perintah | Fungsinya |
|---|---|
| `lanti lib file show FILE` | Menampilkan isinya |
| `lanti lib file convert FILE -o HASIL.ris` | Menulisnya sebagai BibTeX, RIS, CSL JSON, atau EndNote XML, dan menyebutkan apa yang hilang |
| `lanti lib file rekey FILE.bib` | Memberi entrinya kunci sitasi seperti kunci Lanti; `--dry-run` hanya menampilkan daftarnya |
| `lanti lib file edit FILE.bib KEY --set year=2017` | Mengubah satu bidang, tanpa mengubah bagian lain di file |
| `lanti lib file duplicates FILE` | Makalah yang muncul lebih dari sekali di dalamnya |
| `lanti default-app` | Aplikasi yang membuka PDF dan file referensi; `--set bib,ris` menjadikannya Lanti (di Windows, pengaturan terbuka dan Anda yang memilih) |

## Sitasi dan daftar pustaka {#cite}

Makalah di pustaka Anda, ditulis dalam sebuah [gaya sitasi](/id/docs/styles/).

| Perintah | Fungsinya |
|---|---|
| `lanti lib cite KEY…` | Menampilkan sitasi, misalnya `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | Menampilkan daftar pustaka makalah-makalah ini; tanpa kunci, seluruh proyek |
| `lanti lib cite --collection KOLEKSI` | Menampilkan daftar pustaka sebuah koleksi |
| `lanti lib style search KATA…` | Mencari gaya menurut nama; `--kind numeric` dan `--field biology` mempersempitnya |
| `lanti lib style set GAYA` | Menetapkan gaya proyek; `--locale` menentukan bahasanya, `--copy` menaruh juga filenya di proyek |
| `lanti lib style unset` | Mencabut gaya proyek |
| `lanti lib style list` | Menampilkan gaya yang Anda tambahkan |
| `lanti lib style add FILE` | Menambahkan gaya dari file `.csl` atau alamat web |
| `lanti lib style remove ID` | Memindahkan gaya yang Anda tambahkan ke tempat sampah |
| `lanti lib style check FILE` | Menyebutkan apa yang salah di file `.csl`, dan di baris mana |

Tanpa `--style`, yang dipakai adalah gaya proyek, atau APA jika tidak ada. `--locale id-ID` menentukan bahasanya.

Untuk satu makalah, `--locator "p. 5"` menunjukkan tempatnya, `--prefix` dan `--suffix` menambahkan kata di depan dan di belakang, dan `--suppress-author` menghilangkan nama penulis.

`-o` menulis ke file: `.rtf`, `.html`, `.md`, atau `.txt`. Tanpa file, pilih formatnya dengan `--format`. Artikel yang punya nomor halaman tidak diberi alamat web, kecuali jika Anda menambahkan `--urls`.

## Isi makalah {#pdf}

Di perintah mana pun yang menerima PDF, `@KEY` berarti makalah di pustaka Anda. Lokasi file juga bisa dipakai.

| Perintah | Fungsinya |
|---|---|
| `lanti text @KEY --pages 3-5` | Mengambil teksnya |
| `lanti search @KEY "kata"` | Mencari di satu makalah |
| `lanti grep "kata" "refs/**/*.pdf"` | Mencari di teks banyak PDF |
| `lanti outline @KEY` | Daftar isinya |
| `lanti render @KEY --pages 1 -o page.png` | Mengubah halaman menjadi gambar |
| `lanti annotate @KEY --quote "teks"` | [Menyorot kalimat](/id/docs/agents/#annotate) |
| `lanti annotations @KEY` | Menampilkan daftar anotasi |
| `lanti annotate edit @KEY --id ID --text "…"` | Mengubah komentar sebuah anotasi, atau warnanya dengan `--color` |
| `lanti annotate delete @KEY --id ID` | Menghapus sebuah anotasi |
| `lanti annotate export @KEY -o FILE.xfdf` | Mengekspor anotasi |
| `lanti annotate import FILE --to @KEY` | Mengimpor anotasi |
| `lanti takeoff @KEY --csv FILE.csv` | Menulis hasil pengukuran sebagai tabel |
| `lanti ocr @KEY` | Mengenali teks di hasil pindaian. Di Linux, buka dulu satu hasil pindaian di aplikasi agar modelnya terunduh. Di Windows, langkah ini membuat hasilnya lebih akurat |

Masih ada puluhan perintah lain untuk PDF pada umumnya: menggabungkan, memisahkan, memutar, mengompresi, mengenkripsi, menandatangani, mengisi formulir, membandingkan dua versi, dan sebagainya. Lihat `lanti --help`. Perintah-perintah itu tidak pernah mengubah PDF di pustaka Anda, dan tidak menimpa file yang disimpan Lanti bersamanya: gunakan `-o` untuk menulis ke file lain.

## Pengaturan dan log {#paths}

`lanti paths` menampilkan lokasi file pengaturan, log, dan daftar proyek Anda, serta proyek tempat folder saat ini berada. Tambahkan sebuah nama untuk menampilkan satu lokasi saja, misalnya untuk skrip:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Pembaruan {#update}

Perintah yang disertakan dalam aplikasi diperbarui bersama aplikasinya. Jika Anda menginstal perintahnya saja, `lanti update` menggantinya dengan rilis terbaru, dan `lanti update --check` hanya memberi tahu apakah ada versi baru.

## Dalam skrip {#scripts}

- `--json` menghasilkan JSON. Kesalahan, termasuk opsi yang salah, juga keluar sebagai JSON di standard error, dengan sebuah kode dan sering kali petunjuk.
- Perintah yang mengubah pustaka menerima `--dry-run`, yang memberi tahu apa yang akan terjadi tanpa mengubah apa pun.
- `lanti schema lib-list` menjelaskan keluaran `lanti lib list`, begitu pula untuk perintah lain, dan `lanti commands --json` menampilkan daftar semua perintah dan opsi, serta semua kode kesalahan.
- `lanti batch` membaca banyak tugas dari standard input dan menjalankannya bersamaan.
- Perintah tidak pernah berhenti untuk bertanya.

| Kode keluar | Artinya |
|---|---|
| 0 | Berhasil |
| 1 | Perintah berjalan, tetapi jawabannya tidak: makalahnya sudah ada atau tidak dapat dikenali, `grep` atau `lib style search` tidak menemukan apa pun, `lib cite` tidak punya apa pun untuk disitasi, `lib check` atau `lib style check` menemukan kesalahan, konversi dengan `--strict` akan menghilangkan detail, atau penggantian nama, pemindahan, atau penghapusan sudah selesai tetapi ada tautan ke sana yang tidak dapat diperbaiki |
| 2 | Opsi salah, atau proyek, item, atau koleksi itu tidak ada |
| 3 | File tidak dapat dibaca atau ditulis, atau program lain terus mengubah proyek |
| 4 | File rusak atau isinya tidak dapat dipahami |
| 5 | Diperlukan kata sandi |
| 6 | Kegagalan lain |
| 7 | Masalah pada pemindai |
| 8 | Jaringan atau layanan online gagal |
