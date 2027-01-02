# Privasi dan jaringan

Makalah, anotasi, dan catatan Anda tetap di komputer Anda sendiri. Tidak ada akun, dan Lanti tidak mengumpulkan data penggunaan.

## Kapan Lanti terhubung ke internet {#network}

| Kapan | Apa yang dikirim | Ke mana |
|---|---|---|
| Anda menambahkan PDF yang tidak dapat dikenali Lanti sendiri: diseret, dari alamatnya, atau disimpan dari browser | Nama filenya, informasi yang tertanam di dalamnya, serta teks dan tata letak 5 halaman pertamanya | Layanan pengenalan Zotero |
| Anda menambahkan makalah dengan DOI, ID arXiv, atau ISBN, atau sebuah PDF atau EPUB berhasil dikenali | Nomor itu | doi.org, arXiv, atau katalog perpustakaan |
| Anda menambahkan makalah dari arXiv atau dari sebuah alamat | Permintaan untuk mengambil PDF-nya | Situs yang menyimpannya |
| Anda menambahkan gaya sitasi dari sebuah alamat | Permintaan untuk mengambil gayanya | Situs yang menyimpannya |
| Sekali sehari, untuk memeriksa versi baru | Versi yang Anda pakai | GitHub |
| Pertama kali Anda mengenali teks di hasil pindaian (Windows dan Linux) | Permintaan untuk mengambil model pengenalan, tanpa apa pun dari file Anda | Server Darkline |
| Anda menandatangani PDF lewat penyedia di cloud atau dengan stempel waktu | Hash untuk ditandatangani dan, untuk cloud, data masuk Anda; tanpa isi PDF | Penyedia yang Anda pilih |
| Anda mengaktifkan “Periksa Daftar Tepercaya UE” di Pengaturan atau memperbarui daftarnya | Permintaan untuk mengambil daftar | Komisi Eropa dan negara anggota UE |

PDF dari arXiv memuat nomornya di halaman pertama. Nomor itu sudah cukup, jadi isinya sama sekali tidak dikirim. Pengenalan teks di hasil pindaian sepenuhnya berlangsung di komputer Anda.

## Menonaktifkannya {#switches}

Ada empat sakelar di “Pengaturan › Umum”, di bagian “Jaringan”:

- **Kenali PDF yang diseret secara otomatis.** Ini juga berlaku untuk PDF dari sebuah alamat atau dari browser. Jika nonaktif, makalah yang tidak dapat dikenali di komputer Anda ditandai “Perlu dilengkapi” untuk Anda isi sendiri.
- **Cari data bibliografi.** Jika nonaktif, makalah yang ditambahkan dengan nomornya hanya berisi nomor itu.
- **Unduh PDF makalah.** Jika nonaktif, Anda menyeret PDF-nya sendiri. Jika Anda menempelkan alamat PDF, PDF itu tetap diunduh.
- **Periksa pembaruan secara otomatis.** Jika nonaktif, pembaruan hanya diperiksa saat Anda memilih “Periksa pembaruan”.

Versi baru diunduh secara otomatis dan diinstal saat Anda keluar. Agar ditanya dulu, nonaktifkan “Unduh pembaruan secara otomatis” di bagian “Pembaruan”.

Versi yang Anda bangun sendiri tidak memeriksa pembaruan dan tidak punya sakelar yang terakhir.

## Baris perintah {#cli}

Sakelar ini tidak berlaku untuk perintah `lanti` yang dijalankan oleh Anda atau agen AI. Yang terhubung ke internet terutama `lib add`, `lib complete`, `lib fetch`, dan `update`.

## Ekstensi browser {#extension}

Ekstensi tidak mengirim apa pun kepada kami. Tidak ada akun, statistik, atau iklan, dan tidak ada yang disimpan ke server Zotero. Di Chrome dan Edge, ekstensi meminta izin sebelum membaca apa pun.

- **Di halaman yang Anda buka**, ekstensi memeriksa di dalam browser apakah ada makalah yang dapat disimpan, supaya tombolnya dapat menunjukkannya. Hasilnya tetap di browser.
- **Saat Anda mengeklik tombolnya**, ekstensi membaca halaman itu: detail makalah, alamat dan judul halaman, serta PDF atau EPUB-nya. Semua itu diserahkan ke Lanti di komputer yang sama, dan tidak ke pihak lain.
- **Untuk mencari data makalah**, ekstensi mengunjungi situs itu sendiri, doi.org, arXiv, atau katalog perpustakaan.
- **Cookie** hanya dipakai untuk membaca detail makalah dan mengambil PDF atau EPUB-nya dari situs tempat Anda masuk, seperti yang dilakukan browser. Cookie tidak disimpan atau diserahkan ke Lanti.
- **Jika Anda membaca lewat proksi perpustakaan**, ekstensi mengingat alamat proksi dan situs yang Anda buka melaluinya. Data ini tetap di browser; Anda dapat mengubah atau menonaktifkannya di pengaturan ekstensi.

Kami tidak menjual data ini, tidak meneruskannya, dan tidak memakainya untuk apa pun selain menyimpan makalah yang Anda pilih. Penggunaan data oleh ekstensi mengikuti Kebijakan Data Pengguna Chrome Web Store, termasuk persyaratan Penggunaan Terbatas.

Hanya program di komputer Anda yang dapat menjangkau port yang didengarkan Lanti. Halaman web tidak dapat memakainya.

## Agen AI {#agents}

Lanti tidak memanggil model AI apa pun. Jika Anda meminta agen AI membaca makalah, apakah isinya dikirim ke penyedia agen itu bergantung pada agennya.

## Situs web ini {#site}

Situs ini tidak memakai analitik dan tidak memuat font atau skrip dari tempat lain. Versi percobaan online mengunduh makalah contoh dari arXiv.
