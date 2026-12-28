# Dibangun di atas open source

Lanti terwujud berkat banyak proyek open source, yang para pembuatnya membagikan karya mereka agar siapa pun dapat memakai dan mengembangkannya. Halaman ini menyebut proyek-proyek yang paling banyak membantu kami, dan apa yang dikerjakan masing-masing di Lanti. Kepada semua yang pernah menulis, menguji, menerjemahkan, atau memperbaiki sesuatu di sana: terima kasih.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) adalah pembaca PDF yang menjadi dasar Lanti. Menampilkan halaman, menyorot teks, mengisi formulir, menandatangani, dan mengenali teks pada hasil pindaian sebagian besar adalah karyanya. Kami menambahkan pustaka di sekelilingnya, dan terus mengambil perbaikannya. Terima kasih kepada Anomaly dan semua kontributor Darkline, karena telah membuat pembaca sebaik ini dan membagikannya secara cuma-cuma.

## Zotero {#zotero}

Selama bertahun-tahun [Zotero](https://www.zotero.org) menunjukkan bahwa pengelola referensi bisa bebas, terbuka, dan dibuat untuk peneliti. Tanpa Zotero, Lanti tidak akan ada:

- Kode yang mencari data bibliografi, serta membaca dan menulis file referensi, diadaptasi dari kode Zotero.
- Lanti Connector, ekstensi browser kami, adalah [Zotero Connector](https://github.com/zotero/zotero-connectors) yang dimodifikasi.
- Ekstensi ini mengenal ratusan situs berkat [translator Zotero](https://github.com/zotero/translators), yang ditulis oleh banyak orang dan terus diperbaiki setiap kali situs-situs itu berubah.
- Saat Lanti tidak dapat mengenali sebuah PDF sendiri, ia bertanya kepada layanan pengenalan Zotero.

Terima kasih kepada tim Zotero dan setiap penulis translator. Lanti adalah proyek tersendiri: bukan buatan tim Zotero dan tidak didukung secara resmi oleh mereka.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) menggambar semua yang Anda lihat di aplikasi: jendela, daftar, teks, tombol, dan animasi. Berkat Rune, satu kode menghasilkan aplikasi untuk macOS, Windows, dan Linux. Rune juga buatan Anomaly, jadi kami berterima kasih dua kali.

## Proyek lain di dalam Lanti {#more}

| Proyek | Yang dikerjakan di Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Membaca file PDF dan mencari tahu isi setiap halaman |
| [Vello](https://github.com/linebender/vello) | Menggambar halaman, dengan kartu grafis atau prosesor |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) dan [ICU4X](https://github.com/unicode-org/icu4x) | Menemukan font dan menata teks dalam berbagai aksara dunia |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) dan [RTen](https://github.com/robertknight/rten) | Model yang mengenali teks pada hasil pindaian, dan yang menjalankannya |
| [Oxc](https://github.com/oxc-project/oxc) dan [PsychoScript](https://github.com/anomalyco/psychoscript) | Menjalankan skrip di dalam formulir PDF |
| [RustCrypto](https://github.com/RustCrypto) dan [rustls](https://github.com/rustls/rustls) | Tanda tangan digital dan koneksi aman |
| [Citation Style Language](https://citationstyles.org), [komunitas Zotero Tiongkok](https://github.com/zotero-chinese/styles), dan [citeproc-js](https://github.com/Juris-M/citeproc-js) | Gaya sitasi, dan kode yang menerapkannya, diadaptasi dari citeproc-js |
| [SQLite](https://sqlite.org) | Membaca pustaka Zotero Anda saat diimpor, dan mengingat di mana Anda berhenti membaca |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Mengubah tulisan Tionghoa menjadi pinyin, untuk pencarian dan kunci sitasi |
| [Fluent](https://projectfluent.org) | Mengelola teks aplikasi dalam 15 bahasa |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) dan [Liberation](https://github.com/liberationfonts/liberation-fonts) | Font untuk situs ini dan untuk teks yang Anda edit dalam PDF |

## Dan ratusan lainnya {#everyone}

Lanti ditulis dengan [Rust](https://github.com/rust-lang/rust) dan memakai ratusan pustaka kode open source lain, banyak di antaranya dirawat oleh satu atau dua orang di waktu luang mereka. Kami tidak dapat menyebut semuanya di sini, tetapi aplikasinya bisa: buka “Tentang Lanti” lalu pilih “Ucapan terima kasih”. Setiap unduhan juga memuat teks lengkap lisensinya.

## Meneruskannya {#licence}

Lanti juga open source, dengan lisensi [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Anda boleh memakainya, membaca kodenya, mengubahnya, dan membagikannya. Jika Anda membagikan versi yang sudah diubah, bagikan kodenya dengan ketentuan yang sama.

Jika Lanti berguna bagi Anda, sebagian terima kasih itu milik proyek-proyek di halaman ini. Banyak di antaranya menyambut laporan bug, terjemahan, kode, atau donasi.
