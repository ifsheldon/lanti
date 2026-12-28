# Menyimpan dari browser

Buka halaman makalah di Chrome, Edge, Safari, atau Firefox, klik ekstensinya, lalu pastikan tempat menyimpannya. Makalah langsung masuk ke pustaka, dan PDF-nya menyusul.

## Instal ekstensi {#install}

- **Chrome:** instal dari [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge:** instal dari [Add-on Microsoft Edge](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari:** ekstensinya sudah termasuk dalam Lanti untuk macOS. Buka Lanti sekali, lalu centang ekstensinya di pengaturan Safari, di bagian Ekstensi. Anda memerlukan Safari 18.4 atau yang lebih baru.

Chrome dan Edge menaruh ekstensi baru di balik ikon potongan puzzle di bilah alat. Sematkan dari sana supaya tombolnya selalu terlihat.

**Firefox:** ekstensinya belum tersedia di tokonya. Untuk sementara, bangun dari [kode sumbernya](https://github.com/ifsheldon/lanti/tree/lanti/extension). Anda memerlukan Node.js, `jq`, `rsync`, dan `rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

Hasilnya ada di `target/extension/firefox`. Buka `about:debugging`, pilih “Firefox ini”, klik “Muat Pengaya Sementara…”, lalu pilih `manifest.json` di folder itu. Setiap kali Firefox dimulai ulang, ekstensi ini perlu dimuat lagi.

## Simpan makalah {#save}

1. Di halaman makalah, klik tombol ekstensi.
2. Periksa makalah dan koleksi tujuannya. Jika mau, pilih koleksi lain atau tambahkan tag.
3. Klik “Simpan”, atau tekan Return.

Tidak ada yang ditulis sebelum Anda menyimpan. Tekan Esc untuk membatalkan.

Di Chrome dan Edge, saat pertama kali Anda mengeklik tombolnya, ekstensi meminta izin untuk membaca halaman yang Anda kunjungi. Sebelum Anda setuju, tidak ada yang dibaca.

Makalah masuk ke proyek dan koleksi yang terakhir Anda pakai di Lanti. Jika Lanti tidak terbuka, ekstensi menanyakan apakah Lanti perlu dibuka.

Jika PDF dibuka langsung di Firefox, semua ini ditanyakan di jendela kecil terpisah.

## Simpan beberapa sekaligus {#several}

Di halaman hasil pencarian atau daftar isi jurnal, tombol ekstensi menampilkan daftar makalah di halaman itu. Centang yang Anda inginkan. Makalah yang sudah ada di pustaka diberi tanda.

## Makalah yang sudah Anda punya {#duplicates}

Ekstensi memberi tahu Anda dan memberi pilihan: tambahkan atau ganti PDF-nya, ambil versi yang lebih baru, simpan keduanya, simpan salinan lain, atau biarkan semuanya apa adanya.

## Halaman web biasa {#pages}

Jika di halaman itu tidak ada makalah yang dapat dibaca ekstensi, pilih “Simpan sebagai halaman web” untuk menyimpan judul, alamat, dan tanggalnya. Lanti tidak menyimpan tangkapan halaman web.

## Simpan tanpa membuka jendela {#background}

Aktifkan “Tetap di latar belakang” di “Pengaturan › Umum”. Setelah itu, Anda tetap dapat menyimpan dari browser meskipun jendela Lanti sudah ditutup. Lanti mulai saat Anda masuk ke komputer, dengan ikon di bilah menu atau baki sistem; dari ikon itu Anda dapat keluar dari Lanti. Di desktop Linux yang tidak menampilkan ikon baki sistem, seperti GNOME tanpa ekstensi untuk itu, Lanti tetap tertutup bersama jendela terakhirnya.

## Berdampingan dengan ekstensi Zotero {#with-zotero}

Ekstensi Lanti dibuat berdasarkan ekstensi Zotero dan mengenali situs yang sama. Keduanya memakai port yang berbeda, jadi Anda dapat menginstal kedua-duanya.
