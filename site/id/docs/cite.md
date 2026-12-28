# Mengutip

Setiap makalah punya kunci sitasi, misalnya `vaswani2017attention`. Dengan kunci itu Anda merujuk ke makalahnya saat menulis, dan BibTeX yang mengurus daftar pustakanya. Lanti juga dapat [membuat daftar pustakanya sendiri](#styles), dengan gaya yang Anda perlukan.

## Salin {#copy}

Pilih sebuah makalah, lalu klik “Salin kunci sitasi” atau “Salin BibTeX” di bagian detail. Keduanya juga ada di menu klik kanan. Jika beberapa makalah dipilih, semuanya disalin; kuncinya dipisahkan dengan koma, siap dipakai di `\cite{}`.

## Ekspor seluruh proyek {#export}

“File › Ekspor BibTeX…” menulis seluruh proyek ke satu file `.bib`. Isinya selalu semua makalah, koleksi mana pun yang sedang Anda lihat.

Baris perintah dapat melakukan hal yang sama, jadi Anda dapat memasukkannya ke skrip yang membangun artikel Anda:

```sh
lanti lib bib -o references.bib
```

## Ekspor sebagian makalah {#export-some}

Klik kanan sebuah makalah, beberapa makalah yang dipilih, atau sebuah koleksi, lalu pilih “Ekspor”: BibTeX, RIS, CSL JSON, atau EndNote XML. Ekspor koleksi mencakup koleksi di dalamnya.

## Hilangkan bidang {#fields}

BibTeX yang Anda salin tidak memuat abstrak maupun lokasi file di komputer Anda. Pilih bidangnya di “Pengaturan › Umum”, pada “Bidang yang dihilangkan”. Di pustaka Anda semuanya tetap ada.

Saat mengekspor, Anda lebih dulu melihat bidang apa saja yang ada pada makalah. Yang Anda centang tidak ditulis ke file; bidang dari pengaturan sudah dicentang.

Di baris perintah, sebutkan bidangnya:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## Di tulisan Anda {#write}

**LaTeX**

```tex
The Transformer relies on attention alone~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
The Transformer relies on attention alone @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
The Transformer relies on attention alone [@vaswani2017attention].
```

Tampilan sitasi ditentukan oleh alat-alat ini.

## Daftar pustaka dan gaya sitasi {#styles}

Lanti juga dapat menulis sitasi dan daftar pustaka sendiri, dalam [lebih dari 11.000 gaya](/id/docs/styles/). Salin, lalu tempelkan di Word, LibreOffice, Google Docs, atau email.

Tidak ada plugin untuk program-program ini, jadi teks yang sudah ditempel tidak berubah sendiri. Jika Anda menulis dengan Markdown, Pandoc dapat membuat file Word dengan gaya `.csl` yang sama:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Melompat antara TeX dan PDF {#synctex}

Jika Anda menulis dengan LaTeX, Lanti dapat menampilkan artikel yang sedang Anda tulis dan menyelaraskannya dengan editor Anda. Bangun artikelnya dengan `-synctex=1`; `latexmk -synctex=1` juga bisa.

- **Dari PDF ke sumbernya:** tahan ⇧⌘ (Ctrl+Shift) lalu klik, atau klik kanan dan pilih “Lompat ke sumber TeX”. Pilih dulu editor Anda di “Pengaturan › Pembaca”: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX, atau program lain.
- **Dari sumber ke PDF:** atur editor Anda agar menjalankan perintah ini, dengan variabel editor itu sendiri untuk nama file dan nomor baris:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Kunci sitasi {#keys}

Kunci dibuat saat Anda menambahkan makalah: nama belakang penulis pertama, tahun, dan kata bermakna pertama dari judulnya. Nama dan judul berbahasa Tionghoa memakai pinyin. Jika kunci itu sudah dipakai, `a` atau `b` ditambahkan.

Setelah itu, kunci tidak pernah berubah sendiri, karena mungkin sudah Anda pakai di tulisan.

Untuk mengubahnya, klik kunci sitasi di bagian detail, ketik kunci baru, lalu tekan Return. Folder, nama PDF, dan kunci di BibTeX berubah bersamaan. Naskah Anda perlu Anda perbarui sendiri.

Kunci boleh berisi huruf, angka, `_`, `-`, dan `.`, serta harus diawali huruf atau angka.

## Mengubah detail {#edit}

Edit di bagian detail, atau buka `ref.bib` di folder item dengan editor apa pun. Lanti tidak menimpa perubahan Anda dengan data yang ditemukannya di internet.

Di bagian detail, Anda mengetik teks biasa, persis seperti yang terlihat. Lanti menambahkan yang diperlukan BibTeX: kurung kurawal pada kata yang huruf besarnya harus dipertahankan, seperti `{BERT}`, dan garis miring terbalik sebelum tanda seperti `&` dan `%`. Yang tidak Anda ubah tetap tertulis seperti semula.
