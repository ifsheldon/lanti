# Membaca dan memberi anotasi

Klik dua kali sebuah makalah untuk membukanya. Yang Anda tambahkan langsung tersimpan, dan PDF-nya sendiri tidak pernah berubah.

## Rak baca {#shelf}

Rak baca adalah tab kedua. Isinya makalah yang sedang Anda baca beserta halaman terakhirnya, diikuti makalah baru yang belum dibuka. Setiap proyek punya satu baris, dan PDF yang tidak ada di proyek mana pun punya baris sendiri di paling atas. Klik sebuah makalah untuk kembali ke tempat terakhir Anda membaca.

![Rak baca: satu baris untuk setiap proyek, dengan halaman terakhir setiap makalah](/pics/en-shelf-light.webp)

Makalah dianggap sedang dibaca begitu Anda membukanya. Jika sudah selesai, klik kanan makalahnya dan pilih “Tandai sudah dibaca”, dan makalah itu keluar dari rak.

## Memberi anotasi {#annotate}

Pilih teks, lalu klik “Sorot” di bilah alat. Atau pilih alatnya dulu, baru tandai teksnya.

- **Pada teks:** sorot, garis bawah, garis bawah bergelombang, coret
- **Pada halaman:** catatan, gambar, persegi panjang, elips, garis, panah, kotak teks
- **Pengukuran:** panjang, keliling, luas, jumlah. Jika halamannya digambar dengan skala, pilih dulu “Atur skala…”

Klik sebuah anotasi untuk mengubah warnanya, menulis komentar, atau menghapusnya. Di “Warna lain…” Anda dapat meracik warna sendiri. Seret salah satu ujung sorotan untuk mencakup lebih banyak atau lebih sedikit teks, atau sudut sebuah bentuk untuk mengubah ukurannya. Tekan ⌘Z (Ctrl+Z) untuk mengurungkan.

![Makalah yang sedang dibaca, dengan satu kalimat disorot](/pics/en-read1-light.webp)

“Tampilan › Bilah samping › Catatan” membuka daftar semua anotasi per halaman di sebelah kanan, termasuk yang ditambahkan agen AI. Jika anotasinya berasal dari lebih dari satu nama, Anda dapat menampilkan satu nama saja.

“Tampilan › Bilah samping › Markup” menampilkannya dalam tabel di bawah halaman, lengkap dengan nilai pengukurannya. Anda dapat mengurutkan dan memfilternya, menandai masing-masing sebagai diterima atau ditolak, dan mengekspor semuanya sebagai CSV atau PDF.

Anotasi disimpan di samping makalahnya, di `annotation.jsonc`. Formatnya dijelaskan di [Folder proyek](/id/docs/files/#annotations).

## Buku {#books}

Buku EPUB dibuka di jendela yang sama, dengan rak baca, bilah samping, dan pencarian yang sama. Klik “Aa” di bilah alat untuk mengatur ukuran teks, jenis huruf, dan margin.

Anda bisa menyorot, menggarisbawahi, mencoret, dan menambahkan catatan. Anotasi Anda tetap mengikuti kata-katanya saat halamannya berubah. “File › Ekspor › PDF dengan anotasi…” menyimpan buku sebagai PDF dengan anotasi Anda di halamannya.

Menggambar dan mengukur hanya bisa di PDF. Teks vertikal belum didukung, dan rumus ditulis dalam satu baris.

## Anotasi yang sudah ada di PDF {#own}

Anotasi orang lain di dalam PDF tampil seperti biasa, tetapi tidak dapat diubah. Untuk mengolahnya, tekan ⇧⌘P (Ctrl+Shift+P) untuk membuka “Semua perintah”, lalu jalankan “Salin anotasi milik PDF ke pustaka”.

## Bertukar anotasi dengan perangkat lunak PDF lain {#exchange}

- **Untuk orang lain:** “File › Ekspor › PDF dengan anotasi…” membuat PDF baru dengan anotasi Anda tergambar di halamannya. Semua pembaca PDF dapat menampilkannya.
- **Untuk perangkat lunak lain:** “File › Ekspor › Anotasi (XFDF)…”. XFDF adalah format standar untuk anotasi, dan banyak program PDF dapat mengimpornya.
- **Memasukkan anotasi:** “File › Impor anotasi…”, lalu pilih file XFDF atau PDF. Anda juga dapat meletakkan file `.xfdf` di atas makalah.

Anotasi yang sudah ada dilewati dan tidak pernah menjadi ganda, dan perubahan Anda sendiri dipertahankan.

## Melihat rujukan tanpa meninggalkan halaman {#preview}

Arahkan penunjuk ke sebuah sitasi, atau ke tautan menuju gambar, tabel, persamaan, atau bagian lain, dan Lanti langsung menampilkannya di situ. Untuk sitasi, yang tampil adalah entrinya di daftar pustaka makalah. Klik tautannya untuk pergi ke sana.

Ini berfungsi di PDF dan EPUB yang memiliki tautan semacam itu. Jika makalahnya tidak punya, tidak ada yang ditampilkan.

## Split view dan jendela {#windows}

- Seret sebuah tab ke sisi kiri atau kanan halaman untuk melihat dua makalah berdampingan.
- Untuk melihat satu makalah di kedua sisi, tekan ⌥⌘N (Alt+Shift+N), lalu pilih “Dokumen ini”. Klik kanan sitasi atau tautan ke gambar, lalu pilih “Buka dalam split view” untuk melihatnya di sisi lain.
- Seret tab ke luar jendela untuk membukanya di jendela sendiri. Makalah yang terbuka di dua jendela menampilkan anotasi yang sama di keduanya. Anda juga dapat mengeklik kanan tabnya dan memilih “Pindahkan ke jendela baru”.
- Tab dapat diletakkan di atas, bawah, kiri, atau kanan, dan bilah alat di atas atau di bawah halaman. Klik kanan bagian kosong salah satunya untuk memilih.
- Jika banyak tab terbuka, tekan ⇧⌘A (Ctrl+Shift+O) untuk mencarinya.

## Warna halaman {#colours}

“Tampilan” di bilah alat mengubah warna kertas dan teks: asli, gelap, hitam, salju, sepia, atau warna Anda sendiri. Dengan “Ikuti aplikasi”, halaman ikut gelap selama aplikasinya gelap. Ini hanya untuk membaca. Filenya tetap seperti semula, dan pencetakan serta ekspor memakai warna asli.

Foto tetap berwarna asli di halaman gelap. Agar foto ikut gelap, matikan “Pertahankan warna gambar di halaman gelap” di “Pengaturan › Pembaca”.

“Tampilan › Mode baca” menyusun ulang teks dalam satu kolom, cocok untuk jendela yang sempit.

## Makalah hasil pindaian {#ocr}

Saat Anda membuka hasil pindaian, Lanti mengenali teksnya secara otomatis, sehingga Anda dapat memilih, mencari, dan menyorotnya. Semua ini berlangsung di komputer Anda. Di Windows dan Linux, model berukuran 31 MB diunduh saat pertama kali digunakan.

Untuk makalah di pustaka, teksnya disimpan di folder makalah itu, jadi tidak perlu dikenali lagi, baik di komputer ini maupun di komputer lain yang disinkronkan.

Jika ingin menentukan sendiri kapan teks dikenali, matikan “Pengenalan teks otomatis” di Pengaturan dan gunakan “Alat › Kenali semua halaman”. “File › Simpan PDF yang dapat dicari…” menyimpan salinan yang memuat teksnya, sehingga aplikasi lain juga dapat mencari di dalamnya.

## Mengedit PDF {#edit}

Lanti juga merupakan editor PDF lengkap: ubah teks dan tabel, tambahkan gambar, tanda tangani, isi formulir, sensor bagian tertentu, pangkas, serta tambah dan hapus halaman.

- **Makalah di pustaka:** klik “Edit” di bilah alat. Perubahan Anda disimpan sebagai salinan, di folder `assets/` milik makalah itu kecuali Anda memilih tempat lain. PDF aslinya tidak berubah.
- **PDF lain:** edit dan simpan langsung.
- **Versi PDF yang lebih baru:** “Halaman › Ganti halaman…” menempatkan halamannya di posisi halaman lama dan mempertahankan anotasi Anda di sana.
- **Membandingkan dua versi:** “Tampilan › Bandingkan › Tumpang tindih dengan…” menumpuk keduanya. Yang hanya ada di versi lama berwarna merah, yang hanya ada di versi baru berwarna biru.
- **Teks yang tidak terlihat:** “Alat › Periksa › Tampilkan teks tersembunyi” mendaftar kata-kata yang ada di file tetapi tidak tampak di halamannya.
