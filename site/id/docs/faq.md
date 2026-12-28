# Pertanyaan umum

## Apakah ada penginstalnya? {#download}

Ya, untuk macOS, Windows, dan Linux, di [halaman unduhan](/id/download/). Cara menginstalnya ada di [Mulai menggunakan Lanti](/id/docs/#install).

## Apakah berbayar? {#free}

Tidak. Lanti bersumber terbuka dengan lisensi AGPL-3.0, dan semua fiturnya gratis.

## Ada makalah yang tidak dikenali. Lalu bagaimana? {#not-recognised}

Makalah itu ditandai “Perlu dilengkapi”. Cara tercepat: cari DOI makalahnya, isikan di bidang DOI pada item itu, lalu klik “Coba lagi”. Untuk makalah di arXiv, isikan alamatnya di bidang URL. Anda juga dapat mengisi sendiri detailnya.

## Apa arti “Tidak ditemukan letaknya” pada anotasi? {#unlocated}

Setelah PDF diganti, Lanti mencari lagi teks yang ditandai. Jika teks itu sudah tidak ada, atau muncul lebih dari sekali, Lanti tidak menebak dan menandai anotasinya “Tidak ditemukan letaknya”. Anotasi itu tidak lagi digambar di halaman, tetapi tetap ada di daftar anotasi.

## Mengapa tertulis bahwa lampirannya tidak ada di komputer ini? {#missing}

Detail dan anotasinya terbawa, tetapi PDF-nya tidak, biasanya karena PDF tidak dimasukkan ke Git. PDF yang berasal dari web dapat diambil lagi dengan `lanti lib fetch`. PDF yang Anda seret sendiri perlu disalin dari komputer yang lain.

## Bolehkah saya memindahkan atau mengganti nama di pengelola file? {#move}

Folder makalah boleh dipindahkan ke koleksi lain, tetapi tautan ke makalah itu akan rusak. Jangan mengubah kunci sitasi dengan mengganti nama foldernya. Cara paling aman adalah melakukan keduanya di aplikasi, atau dengan `lanti lib move` dan `lanti lib rename`.

## Bisakah saya mencari di dalam teks makalah? {#full-text}

Kotak pencarian di pustaka hanya mencakup detailnya. Saat sebuah makalah terbuka, Anda dapat mencari di dalamnya. Untuk mencari di banyak makalah, jalankan `lanti grep "kata" "refs/**/*.pdf"` di folder proyek.

## Bisakah saya mengutip di Word? {#word}

Bisa, dengan menempelkannya. Pilih makalahnya, salin sitasi atau daftar pustakanya dalam gaya yang Anda perlukan, lalu tempelkan. Tidak ada plugin untuk Word, LibreOffice, atau Google Docs, jadi teks yang sudah ditempel tidak berubah sendiri. Caranya ada di [Gaya sitasi](/id/docs/styles/#bibliography). Untuk LaTeX, Typst, dan Markdown, lihat [Mengutip](/id/docs/cite/#write).

## Apakah ada aplikasi untuk ponsel? {#mobile}

Tidak. Karena pustaka adalah folder biasa, Anda dapat membuka PDF di penyimpanan cloud dengan aplikasi lain di ponsel. Anotasi Anda tidak terlihat di sana, kecuali Anda [mengekspor PDF beserta anotasinya](/id/docs/read/#exchange).

## Bisakah dipakai berdampingan dengan Zotero? {#with-zotero}

Ya. Mengimpor dari Zotero tidak mengubah apa pun di dalamnya, dan kedua aplikasi beserta ekstensi browsernya tidak saling mengganggu. Namun, keduanya tidak saling menyinkronkan.

## Bagaimana jika saya ingin berhenti memakai Lanti? {#leave}

Tidak ada yang perlu dipindahkan keluar: makalah dan detailnya sudah berupa PDF dan BibTeX di folder Anda sendiri. Untuk pengelola referensi lain, ekspor satu file `.bib`.

## Di mana saya melaporkan masalah? {#report}

[Di GitHub](https://github.com/ifsheldon/lanti/issues). Log sering menunjukkan apa yang salah: “Pengaturan › Pemecahan masalah” menyebutkan letak filenya. Periksa dulu isinya sebelum Anda membagikannya, karena bisa memuat nama file. Log menyimpan 3 hari terakhir, dan itu dapat Anda ubah di sana.
