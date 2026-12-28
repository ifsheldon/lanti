# Gaya sitasi

Gaya sitasi menentukan tampilan sitasi dan daftar pustaka: APA, IEEE, Nature, GB/T 7714, atau gaya yang diminta jurnal Anda. Lanti dilengkapi lebih dari 11.000 gaya. Tidak ada yang perlu diinstal, dan semuanya dapat dipakai tanpa internet.

## Mencari gaya {#find}

Di tempat memilih gaya, ketik sebagian namanya, misalnya `JAMA`, `7714`, atau `nature`. Makalah yang Anda pilih langsung tampil dalam gaya itu, baik di dalam teks maupun di daftar pustaka, sehingga Anda tahu apakah itu gaya yang dicari.

Daftarnya juga dapat disaring menurut cara mengutip (penulis dan tahun, nomor, catatan kaki) dan bidang ilmu. Banyak jurnal memakai gaya yang sama dengan jurnal lain, dan daftar itu menyebutkan yang mana. Bahasa dipilih di bagian bawah, kecuali jika gayanya punya bahasa sendiri.

Di baris perintah:

```sh
lanti lib style search jama
```

Setiap baris diawali dengan ID gaya. ID itulah yang ditulis setelah `--style`.

## Membuat daftar pustaka {#bibliography}

Klik kanan makalah yang dipilih, atau sebuah koleksi, lalu buat daftar pustaka. Anda juga dapat membuatnya untuk seluruh proyek. Anda melihat seluruh isinya sebelum menyalin, mencetak, atau menyimpannya sebagai RTF, HTML, atau Markdown. RTF dapat dibuka di Word dan LibreOffice. Makalah tanpa tahun diberi tanda, dan Anda dapat melengkapinya dengan sekali klik.

Untuk menyalin dengan cepat, pilih makalahnya, tekan ⇧⌘C (Ctrl+Shift+C) untuk daftar pustaka atau ⌥⌘C (Alt+Shift+C) untuk sitasi, lalu tempelkan di tulisan Anda. Huruf miringnya ikut terbawa. Gaya yang biasa Anda pakai dipilih di pengaturan.

Teks yang sudah ditempel tidak berubah sendiri. Jika nanti Anda mengutip makalah lain, salin lagi daftar pustakanya.

Baris perintah juga bisa melakukannya:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

Perintah pertama menulis daftar pustaka seluruh proyek ke sebuah file. Perintah kedua menampilkan `(Vaswani et al., 2017, p. 5)`. Selebihnya ada di [Baris perintah](/id/docs/cli/#cite).

## Satu gaya untuk satu proyek {#project}

Pilih gaya saat membuat daftar pustaka, lalu centang “Selalu pakai untuk proyek ini” di bawah pratinjau. Semua orang yang mengerjakan proyek itu akan mendapat sitasi yang sama. Di samping kotaknya ada baris yang ditulis ke `lanti.toml`, di folder proyek:

```toml
style = "ieee"
```

Anda dapat mengurungkannya, atau menghapus centangnya nanti.

Gaya yang Anda tambahkan sendiri ikut ditaruh di proyek sebagai file, karena orang lain tidak memilikinya. Untuk gaya bawaan Lanti ada kotak kedua, “Taruh juga file gayanya di proyek”. Jika dicentang, `lanti.toml` memuat nama filenya, misalnya `ieee.csl`, dan gayanya tetap seperti sekarang, meski versi baru Lanti membawa yang lebih baru.

Baris perintah juga bisa melakukannya:

```sh
lanti lib style set ieee
lanti lib style set apa --locale id-ID
lanti lib style unset
```

`--locale` adalah bahasanya. `--copy` menaruh juga file gayanya di proyek, dan `--dry-run` hanya menunjukkan apa yang akan berubah.

Anda juga dapat menulisnya sendiri di `lanti.toml`: `style` adalah ID gaya, atau file `.csl` di folder proyek, dan `locale` adalah bahasanya. `lanti lib check` memberi tahu jika gaya proyek tidak dapat dipakai, atau jika hanya Anda yang memilikinya.

## GB/T 7714 dalam bahasa Tionghoa dan Inggris {#gbt7714}

Cari `7714` dan pilih gaya yang namanya memuat “双语” (dua bahasa). Ada edisi 2025 dan 2015, masing-masing dengan nomor, penulis dan tahun, atau catatan. Karya berbahasa Tionghoa memakai “等”, dan yang berbahasa Inggris “et al.”:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti mengenali bahasanya dari judul.

## Menambahkan gaya sendiri {#own}

Jika jurnal atau universitas memberi Anda file `.csl`, seret file itu ke jendela tempat memilih gaya, atau tambahkan di bagian bawah daftar. Jika ada yang salah di dalamnya, Lanti memberi tahu apa yang salah dan di baris mana.

Baris perintah menerima file atau alamat web:

```sh
lanti lib style add my-journal.csl
```

Gaya dengan ID yang sama menggantikan yang Anda tambahkan sebelumnya. `lanti lib style list` menampilkan gaya yang Anda tambahkan. Gaya dalam format lama, dari sebelum 2010, tidak dapat dipakai.

## Mengubah gaya {#change}

File `.csl` adalah teks biasa, jadi Anda dapat mengubahnya di editor teks apa pun, atau meminta agen AI melakukannya. Mulailah dari gaya yang mirip dengan yang Anda perlukan: semuanya ada di GitHub, dari [proyek CSL](https://github.com/citation-style-language/styles) dan [komunitas Zotero berbahasa Tionghoa](https://github.com/zotero-chinese/styles). Simpan dengan nama lain, lalu ubah `<title>` dan `<id>` di dalamnya agar gaya aslinya tetap ada. [Dokumentasi CSL](https://docs.citationstyles.org) menjelaskan apa saja yang dapat ditulis di file itu.

Setiap kali selesai mengubah, periksa filenya dan lihat hasilnya:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` menyebutkan setiap kesalahan beserta barisnya:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

Setelah benar, tambahkan ke Lanti, atau simpan di folder proyek dan tulis namanya di `lanti.toml`.

## Siapa yang membuat gaya-gaya ini {#authors}

Gaya-gaya ini adalah karya [proyek Citation Style Language](https://citationstyles.org) dan komunitas Zotero berbahasa Tionghoa. Para penulisnya yang banyak itu membagikannya dengan lisensi [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). Terima kasih kepada mereka semua.

Singkatan nama jurnal berasal dari daftar jurnal MEDLINE dan dari List of Title Word Abbreviations yang dikelola [Pusat Internasional ISSN](https://www.issn.org). Terima kasih juga kepada mereka.
