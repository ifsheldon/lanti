# Menata pustaka

Pustaka terdiri atas tiga bagian: koleksi dan tag di kiri, daftar makalah di tengah, dan detail makalah yang dipilih di kanan.

## Koleksi {#collections}

Koleksi adalah folder, dan dapat berisi koleksi lain.

- **Membuat koleksi:** klik + di samping “Koleksi” di bagian kiri. Untuk membuatnya di dalam koleksi lain, klik kanan koleksi itu, lalu pilih “Koleksi baru”.
- **Memasukkan makalah:** seret makalah dari daftar ke koleksinya, atau potong lalu tempel.
- **Mengeluarkan makalah:** klik kanan makalahnya, lalu pilih “Keluarkan dari ‘…’”. Makalah tetap ada di pustaka, hanya tidak lagi di koleksi ini.

Nama koleksi tidak boleh berisi `/ \ : * ? " < > |`, supaya foldernya dapat dipakai di semua sistem.

## Satu makalah di beberapa koleksi {#links}

Gunakan tautan. Klik kanan makalahnya, pilih “Tambahkan tautan ke”, lalu pilih koleksi. Atau tahan Alt (Option di Mac) saat Anda melepas makalah di atas koleksi.

Tautan adalah makalah yang sama. Dari koleksi mana pun Anda membukanya, sorotan dan perubahan Anda ada di semuanya.

**Lain halnya dengan salinan.** Salinan adalah item lain dengan kunci sitasinya sendiri, dan sejak itu keduanya berjalan sendiri-sendiri.

Menekan Delete pada tautan di dalam koleksi hanya menghapus tautannya. Makalahnya tetap ada.

## Tag {#tags}

Tambahkan dan hapus tag di bagian detail di kanan. Klik tag di bagian kiri untuk menampilkan hanya makalah yang memilikinya.

Untuk memberi tag pada beberapa makalah sekaligus, pilih makalahnya lalu pilih “Tag…”. Klik kanan tag di bagian kiri untuk mengganti namanya atau menghapusnya di seluruh proyek. Jika diberi nama tag lain, keduanya menjadi satu.

## Pencarian {#search}

Tekan ⌘F (Ctrl+F di Windows dan Linux), lalu ketik: daftar menyempit selagi Anda mengetik. Pencarian mencakup judul, penulis, editor, tahun, nama jurnal atau konferensi, penerbit, tag, dan kunci sitasi. Jika Anda mengetik beberapa kata, semuanya harus cocok. Huruf besar-kecil dan tanda aksen tidak berpengaruh.

Makalah berbahasa Tionghoa dapat dicari dengan pinyin. Untuk 《深度学习综述》, semua ini bisa:

- suku kata lengkap: `shendu xuexi`, `shenduxuexi`
- huruf awal: `sdxx`

Pencarian ini mencakup detail makalah, bukan isi teksnya. Untuk mencari di dalam teks banyak PDF, gunakan [`lanti grep`](/id/docs/cli/#pdf) di baris perintah.

## Filter {#filters}

Klik tombol di samping kolom pencarian, lalu pilih dasar filternya: tag, penulis, jurnal atau konferensi, jenis item, status baca, ada tidaknya PDF atau anotasi, bahasa, penerbit, atau rentang tanggal. Anda juga bisa mengeklik kanan judul kolom.

- Centang nilai sebanyak yang Anda mau. Angka di sampingnya menunjukkan berapa makalah yang akan terlihat. Jika daftarnya panjang, ketik untuk mencari nilainya.
- Makalah yang datanya kurang ada di “(kosong)”, jadi Anda bisa menemukan yang tanpa penulis atau tanpa jurnal.
- Untuk tag, pilih apakah cukup salah satu atau harus semuanya.
- Untuk tanggal, ketik tahun, bulan, atau hari di salah satu atau kedua ujungnya, misalnya 2020 sampai 2023.

Filter yang dipakai tetap terlihat di atas daftar. Klik salah satunya untuk mengubahnya, atau klik × untuk menghapusnya.

## Isi sebuah makalah {#contents}

Ikon di depan judul menunjukkan jenisnya: artikel jurnal, pracetak, buku, halaman web, dan sebagainya. Arahkan penunjuk ke ikon itu untuk membaca jenisnya. Klip kertas di ujung baris berarti ada PDF atau EPUB. Jika warnanya pudar, file itu tidak ada di komputer ini.

Klik panah di depan sebuah makalah untuk melihat PDF, catatan, dan file lainnya di bawahnya, dan panah di depan sebuah PDF untuk melihat anotasi Anda di dalamnya. Pilih salah satunya untuk melihat detailnya di kanan, atau klik dua kali untuk membukanya.

## Kolom {#columns}

Klik kanan judul kolom untuk:

- memilih kolom yang ditampilkan; yang jarang dipakai ada di “Kolom lainnya”
- menyesuaikan lebar kolom dengan isinya
- memfilter menurut isinya

Klik judul kolom untuk mengurutkan, dan seret untuk memindahkan kolomnya.

## Detail {#details}

Klik bidang mana pun untuk mengubahnya, termasuk abstrak. Anda mengetik teks biasa, dan Lanti yang menuliskan BibTeX-nya. Perubahan tersimpan begitu Anda selesai. Klik kanan nama bidang untuk memilih mana yang ditampilkan. Referensi di bagian atas juga bisa disembunyikan.

Di bawah bidang-bidang itu ada file, catatan, dan anotasinya. Klik sebuah anotasi untuk membuka halamannya.

Jika beberapa makalah dipilih (Shift-klik, atau ⌘/Ctrl-klik), Anda dapat menyalin BibTeX, kunci sitasi, atau daftar pustakanya sekaligus, mengekspornya, memberinya tag, atau menandai semuanya sudah dibaca.

## Makalah terkait {#related}

Pilih dua makalah atau lebih, lalu pilih “Hubungkan item” di menu klik kanan atau di bagian detail. Setelah itu masing-masing menampilkan yang lain di “Terkait”. Klik salah satu untuk membukanya, atau × di sampingnya untuk melepas hubungannya.

## Makalah yang sama dua kali {#merge}

Pilih salinan-salinannya, paling banyak lima, lalu klik kanan dan pilih “Gabungkan 2 item…”. Semuanya ditampilkan berdampingan, dengan hasil gabungannya di kanan. Klik sebuah nilai untuk memakainya, atau ketik sendiri.

Semua PDF, catatan, anotasi, dan tag tetap disimpan, dan item aslinya dipindahkan ke tempat sampah. Anda punya beberapa detik untuk mengurungkannya. Kunci sitasi yang tidak dipilih tetap ada di bidang `ids`, dan biblatex masih menemukannya di sana.

## Beberapa proyek {#projects}

Proyek adalah folder dengan makalah dan koleksinya sendiri. Anda bisa menyimpan bacaan umum di satu proyek, dan bahan untuk sebuah artikel di folder artikel itu sendiri.

- **Menambahkan proyek:** pilih “Tambahkan proyek…” di menu proyek di kiri atas, lalu pilih folder mana pun. Jika folder itu sudah merupakan proyek, Lanti langsung memakainya. Jika belum, folder `refs` dan file proyek dibuat di dalamnya, dan file Anda yang lain tidak disentuh. PDF yang sudah ada di folder itu tidak otomatis ditambahkan: [impor PDF-nya](/id/docs/add/#folder).
- **Berganti proyek:** di menu yang sama.
- **Memindahkan atau menyalin makalah:** potong atau salin, beralih ke proyek lain, lalu tempel. Detail, PDF, dan anotasinya ikut. Makalah yang sudah ada di proyek tujuan tidak ditambahkan lagi.

Tautan juga dapat mengarah ke makalah di proyek lain. Jika Anda kemudian membagikan proyek ini saja, makalah itu tidak ada di dalamnya, dan Lanti mengingatkan Anda.

## Hapus {#delete}

Tekan Delete dan makalah hilang dari daftar. Anda punya waktu 6 detik untuk mengurungkannya. Setelah itu, seluruh foldernya dipindahkan ke Tempat Sampah (Recycle Bin di Windows), dan dari sana masih dapat dikembalikan. Jika Anda keluar atau berganti proyek, folder itu langsung dipindahkan.

Menghapus koleksi juga menghapus makalah di dalamnya, kecuali yang juga ditautkan di koleksi lain.
