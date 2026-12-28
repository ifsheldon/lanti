# Mulai menggunakan Lanti

Lanti membantu Anda mengumpulkan, membaca, dan mengutip makalah. Di halaman ini Anda akan menginstal Lanti, menambahkan makalah pertama, menyorot satu kalimat, lalu mengutip makalah itu di tulisan Anda sendiri.

## Instal {#install}

Unduh Lanti dari [halaman unduhan](/id/download/).

- **macOS:** buka file `.dmg`, lalu seret Lanti ke folder Aplikasi. Anda memerlukan Mac dengan Apple silicon dan macOS 13 atau yang lebih baru.
- **Windows:** jalankan penginstalnya. Penginstal ini belum ditandatangani, jadi Windows menampilkan peringatan: klik “Info selengkapnya”, lalu “Tetap jalankan”. Setelah terinstal, File Explorer menampilkan halaman pertama PDF beserta pratinjaunya.
- **Linux:** jalankan perintah di bawah ini, atau unduh paketnya dan instal dengan `sudo apt install ./FILE.deb` atau `sudo dnf install ./FILE.rpm`. Anda memerlukan Ubuntu 22.04, Debian 12, Fedora 35, atau yang lebih baru.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

Di macOS, di Windows, dan jika diinstal dengan perintah ini, Lanti memperbarui dirinya sendiri. Jika Anda memakai paket Linux, Lanti memberi tahu saat ada versi baru dan Anda mengunduhnya sendiri.

Di Windows, Anda juga dapat menginstalnya dengan menjalankan ini di PowerShell:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Ingin melihat-lihat dulu? [Coba di browser](/try/), tanpa menginstal apa pun. Versi percobaan ini berisi satu cerita pendek dan satu makalah, Anda tidak dapat menambahkan makalah sendiri, dan browser Anda harus mendukung WebGPU.

## Baris perintah saja {#cli-only}

Aplikasi Lanti sudah dilengkapi perintah `lanti`. Jika Anda tidak memerlukan aplikasinya, misalnya di server, Anda dapat menginstal perintahnya saja.

Di macOS dan Linux, jalankan ini di terminal:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Di Windows, jalankan ini di PowerShell:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

Hak administrator tidak diperlukan. Untuk Mac, diperlukan Apple silicon; untuk Linux, distribusi apa pun bisa. Untuk memperbaruinya nanti, jalankan `lanti update`.

Di macOS dan Linux, perintah ini disimpan di `~/.local/bin`. Jika terminal tidak menemukan `lanti`, tambahkan folder itu ke `PATH`.

## Membangun sendiri dari kode sumber {#build}

Instal Rust dengan [rustup](https://rustup.rs), dan di Linux instal juga `libxkbcommon-dev`. Lalu jalankan:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

Baris terakhir membuka aplikasinya. Perintahnya adalah `lanti` di folder yang sama.

## Saat pertama kali dibuka {#first-launch}

Lanti menanyakan beberapa hal. Anda dapat terus menekan Return sampai selesai dan mengubah semuanya nanti di Pengaturan:

1. **Nama panggilan Anda.** Nama ini ditulis pada anotasi yang Anda tambahkan, untuk membedakannya dari anotasi agen AI. Boleh dikosongkan.
2. **Tampilan.** Bahasa, terang atau gelap, dan warna.
3. **Lokasi pustaka.** Folder `Lanti` di Dokumen, kecuali Anda memilih folder lain. Jika folder yang Anda pilih sudah berisi pustaka, Lanti memakai pustaka itu. Lanti juga menanyakan apakah PDF perlu dikenali secara otomatis; untuk itu, [halaman-halaman pertamanya dikirim ke layanan Zotero](/id/docs/privacy/).
4. **Pustaka Zotero Anda**, jika ada di komputer ini: [salin ke Lanti](/id/docs/zotero/) sekarang, atau lewati dan lakukan nanti dari menu File.
5. **Hubungan dengan komputer Anda.** Apakah PDF serta file `.bib` dan `.ris` dibuka dengan Lanti, apakah perintah `lanti` dan petunjuk untuk agen AI diinstal, dan, di macOS, apakah Lanti tetap berjalan di latar belakang.

## Tambahkan makalah pertama {#first-paper}

Pilih salah satu cara:

- Seret PDF ke jendela Lanti.
- Salin DOI, ID arXiv, atau alamat web makalah, lalu tempelkan di pustaka.
- Klik “Tambah…” di bilah alat, lalu ketikkan.

Judul, penulis, tahun, dan detail lainnya dicarikan untuk Anda. Makalah yang ditambahkan dari arXiv disertai PDF-nya.

Belum punya makalah? Di pustaka yang masih kosong ada pilihan “Coba dengan makalah contoh”.

![Pustaka: koleksi dan tag di kiri, makalah di tengah, detail makalah yang dipilih di kanan](/pics/en-lib-light.webp)

## Baca dan sorot {#read}

Klik dua kali sebuah makalah untuk membukanya. Pilih satu kalimat, lalu klik “Sorot” di bilah alat. Sorotan langsung tersimpan, dan PDF-nya sendiri tidak berubah.

Saat dibuka lagi, makalah itu kembali ke tempat terakhir Anda membaca. Makalah yang sedang Anda baca ada di [rak baca](/id/docs/read/#shelf).

## Kutip {#cite}

Kembali ke pustaka, pilih makalahnya, klik “Salin BibTeX” atau “Salin kunci sitasi” di bagian detail di kanan, lalu tempelkan di tulisan Anda. Untuk Word, klik kanan makalahnya dan pilih “Salin sebagai › Daftar pustaka”: yang ditempelkan adalah rujukan yang sudah jadi. Untuk mengambil seluruh proyek sekaligus, pilih “File › Ekspor BibTeX…”. Selengkapnya ada di [Mengutip](/id/docs/cite/) dan [Gaya sitasi](/id/docs/styles/).

## Langkah berikutnya {#next}

- Sebelumnya memakai Zotero: [Pindah dari Zotero](/id/docs/zotero/)
- Menyimpan makalah dengan satu klik: [Menyimpan dari browser](/id/docs/browser/)
- Meminta bantuan Codex atau Claude: [Bekerja dengan agen AI](/id/docs/agents/)
- Memakai beberapa komputer: [Sinkronisasi dan cadangan](/id/docs/sync/)
