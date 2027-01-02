# Menambahkan makalah

Seret, tempel, atau klik sekali di browser. Lanti mencarikan detailnya untuk Anda.

## Seret PDF {#pdf}

Seret satu atau beberapa PDF ke atas jendela. Sebelum Anda melepasnya, Lanti menunjukkan ke mana PDF itu akan masuk:

- Di atas daftar makalah: ke koleksi yang sedang dibuka.
- Di atas koleksi di sebelah kiri: ke koleksi itu.
- Di atas proyek lain di sebelah kiri: ke proyek itu.
- Di atas item yang belum punya PDF: menjadi lampirannya.
- Di atas “Buka saja” di sebelah kanan: hanya dibuka, tidak ditambahkan ke pustaka.

![Menyeret PDF: jendela menunjukkan ke mana PDF akan ditambahkan](/pics/en-drag-light.webp)

Lanti menyalin PDF-nya dan membiarkan file asli di tempatnya.

Setelah itu, Lanti mencari tahu makalah apa ini dan mencarikan detailnya. PDF dari arXiv memuat nomornya di halaman pertama, jadi nomor itu langsung dipakai. Untuk PDF lainnya, isi 5 halaman pertamanya dikirim ke layanan pengenalan Zotero. Anda dapat [menonaktifkannya](/id/docs/privacy/). Jika Anda menyeret banyak PDF sekaligus, semuanya diproses satu per satu. Jika Anda keluar sebelum selesai, Lanti bertanya dulu, dan dapat keluar sendiri setelah semuanya selesai.

## Tambahkan buku {#books}

Seret EPUB dengan cara yang sama. Lanti membaca keterangan yang ada di dalam buku itu, lalu mencari selebihnya jika ada ISBN atau DOI. Isi buku tidak dikirim sama sekali.

Satu item bisa memiliki PDF sekaligus EPUB. Klik dua kali membuka PDF-nya.

Buku dengan perlindungan salinan (DRM) bisa ditambahkan, tetapi Lanti tidak dapat membukanya.

## Tambahkan satu folder penuh {#folder}

Pilih “File › Impor folder berisi PDF atau EPUB…”, atau seret foldernya ke atas jendela. Lanti memberi tahu dulu berapa file yang ditemukan. Setelah Anda menyetujui, Lanti menyalin semuanya ke proyek saat ini, dan folder di dalamnya menjadi koleksi.

Folder aslinya tetap seperti semula dan tidak menjadi proyek. Untuk memakai folder langsung di tempatnya, [tambahkan sebagai proyek](/id/docs/library/#projects). Jika nanti Anda mengimpor folder yang sama lagi, hanya yang baru yang ditambahkan.

## Tempelkan nomor atau alamat {#identifiers}

Tempelkan di pustaka, atau klik “Tambah…” lalu ketikkan. Lanti memahami:

- DOI, misalnya `10.1109/CVPR.2016.90`
- ID arXiv, misalnya `1706.03762`, atau versi tertentu: `1706.03762v7`
- ISBN
- Alamat web DOI dan makalah arXiv
- Alamat web PDF atau EPUB

Dengan ID arXiv, PDF-nya ikut diunduh. Dengan DOI, hanya detailnya yang didapat: seret sendiri PDF-nya ke item tersebut.

## Impor file referensi {#files}

Seret file yang diekspor dari perangkat lunak lain atau dari basis data, atau tempelkan isinya. Lanti melihat isinya, jadi ekstensi file yang salah tidak menjadi masalah.

- **Format umum:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Katalog perpustakaan:** MARC, MARCXML, MAB2, MODS, METS
- **Lainnya:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON dari DataCite dan OpenAlex, penanda yang diekspor dari browser

Kunci sitasi di BibTeX dipertahankan jika memungkinkan. File harus memakai UTF-8 atau UTF-16. Saat menambahkan dari file referensi, Lanti tidak terhubung ke internet dan tidak mengunduh PDF. Jika file berisi bidang yang tidak punya tempat di pustaka, Lanti menyebutkan bidang mana saja yang tidak disimpan.

## Buka tanpa menambahkan {#open-file}

File `.bib`, RIS, atau sejenisnya juga dapat dibuka begitu saja tanpa ditambahkan ke pustaka: letakkan di “Buka saja” di sebelah kanan, atau gunakan “File › Buka…”. Setelah itu Anda dapat:

- Mengubah bidang dan kunci sitasi, lalu menyimpan dengan ⌘S (Ctrl+S). Di file `.bib`, hanya bagian yang Anda ubah yang ditulis ulang, jadi komentar dan tata letaknya tetap. Format lain disimpan sebagai file `.bib` baru.
- Mengonversinya ke BibTeX, RIS, CSL JSON, atau EndNote XML. Jika ada yang tidak dapat dimuat, Anda melihat daftarnya sebelum file disimpan.
- Mencari duplikat, dan memberi entri kunci sitasi dengan satu aturan yang sama.
- Menambahkan sebagian atau semua entri ke pustaka.

Agar file ini terbuka dengan klik dua kali, centang jenis yang Anda inginkan di “Pengaturan › Umum”. Aplikasi yang Anda bangun sendiri tidak punya pilihan ini.

## Mulai dari item kosong {#blank}

Pilih jenisnya di “File › Item baru”, misalnya artikel jurnal, buku, atau disertasi, lalu isi detailnya di sebelah kanan. Tekan Tab untuk pindah ke bidang berikutnya. Begitu ada judul atau penulis, Lanti menawarkan kunci sitasi yang sesuai.

## Item yang perlu dilengkapi {#incomplete}

Jika PDF tidak dikenali, atau Anda sedang offline saat menambahkannya, PDF itu tetap ditambahkan dan ditandai “Perlu dilengkapi”. Pilih itemnya, lalu:

- klik “Coba lagi” untuk mencari detailnya sekali lagi,
- cari DOI-nya, isikan di bidang DOI, lalu klik “Coba lagi”, atau
- isi sendiri detailnya.

DOI, ID arXiv, dan ISBN memerlukan jaringan. Jika Anda sedang offline, tidak ada yang ditambahkan, dan Anda dapat mengeklik “Coba lagi” nanti.

Anda juga dapat menyeret atau menempelkan sesuatu yang bukan referensi, misalnya gambar atau dokumen Word. Lanti bertanya dulu, lalu membuatkan item yang perlu Anda lengkapi.

Setelah itu, kunci sitasi tidak berubah sendiri. Lanti menanyakan apakah Anda ingin memakai kunci yang baru.

## Makalah yang sudah Anda punya {#duplicates}

- **Makalah yang sama.** Jika file, DOI, atau ID arXiv-nya sama, atau untuk buku ISBN-nya sama, makalah tidak ditambahkan lagi dan Anda dibawa ke yang sudah ada. Jika memang ingin punya dua, klik “Tetap tambahkan”.
- **Mungkin makalah yang sama.** Jika judul, penulis pertama, dan tahunnya sama, makalah tetap ditambahkan, dan Lanti memberi tahu makalah mana yang mirip.
- **Versi lain dari makalah arXiv.** Lanti menanyakan apakah PDF-nya diganti atau keduanya disimpan. Jika diganti, anotasi Anda pindah mengikuti letak teksnya yang baru. Anotasi yang teksnya tidak ditemukan ditandai “Tidak ditemukan letaknya”.
