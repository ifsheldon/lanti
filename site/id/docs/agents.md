# Bekerja dengan agen AI

Lanti dilengkapi perintah `lanti`, yang dipakai agen AI seperti Codex dan Claude Code untuk mencari makalah, membacanya, dan menyorot bagian teks. Yang mereka tambahkan langsung muncul di makalah yang sedang Anda buka, lengkap dengan nama mereka.

Lanti sendiri tidak berisi AI dan tidak pernah mengirim makalah Anda ke model apa pun. Apakah agen AI mengirim yang dibacanya ke penyedianya, itu bergantung pada agen yang Anda pakai.

## Penyiapan {#setup}

Di “Pengaturan › Umum”, bagian “Baris perintah dan agen AI” menginstal dua hal:

- **Perintah `lanti`.** Di macOS, Anda menginstal dan menghapusnya di sini. Di Linux dan Windows, perintah ini diinstal bersama aplikasinya.
- **Skill untuk agen AI.** Petunjuk yang memberi tahu agen AI cara memakai Lanti. Disimpan di `~/.claude/skills` (Claude Code) dan `~/.agents/skills` (Codex dan lainnya), dan diperbarui bersama aplikasi.

Lanti juga menanyakan keduanya saat pertama kali dibuka. Untuk menginstal skill dari baris perintah:

```sh
lanti skill install
```

Jika agen AI Anda tidak mendukung skill, minta agen itu menjalankan `lanti --help`.

## Coba {#try}

Buka agen AI Anda di folder proyek, lalu minta dengan kata-kata biasa:

- “Tambahkan 1706.03762 dari arXiv ke koleksi transformers.”
- “Makalah apa saja tentang reinforcement learning sejak 2020 yang saya punya?”
- “Baca @vaswani2017attention, sorot bagian yang membahas biaya pelatihan, dan tambahkan komentar.”
- “Periksa setiap sitasi di draf.tex. Apakah makalahnya memang menyatakan itu?”
- “Kelompokkan makalah yang belum saya baca ke dalam koleksi menurut topik.”
- “Buatkan daftar pustaka APA untuk makalah yang disitasi di draf.md.”

## Menyorot kalimat {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "gagasan utama" --by Claude
```

- Setelah `@` tulis kunci sitasinya.
- `--quote` adalah teks dari makalah. Lanti mencari letaknya. Jika teks itu tidak ada, atau muncul lebih dari sekali, Anda mendapat pesan kesalahan dan tidak ada yang ditulis.
- `--page` boleh tidak diisi. Tanpa itu, seluruh makalah dicari.
- `--by` adalah nama agen AI, supaya Anda dapat membedakan anotasinya dari anotasi Anda.
- `--kind` juga dapat diisi `underline`, `squiggly`, `strikeout`, atau `note` (yang memerlukan `--comment`), dan `--color` mengubah warnanya.

Menampilkan semua anotasi di sebuah makalah:

```sh
lanti annotations @vaswani2017attention
```

Setiap anotasi memiliki ID di daftar itu. Gunakan ID tersebut untuk mengubah atau menghapusnya:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "mendukung bagian 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Membuat daftar pustaka {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

Perintah pertama menulis daftar pustaka dari makalah yang Anda sebutkan, atau dari seluruh proyek jika tidak ada yang disebutkan. Tanpa `--style`, yang dipakai adalah gaya proyek, atau APA jika proyek tidak menentukannya. Perintah kedua mencari [gaya](/id/docs/styles/) menurut namanya.

## Membaca dan menulis file {#files}

`lanti lib tag` memberi tag pada makalah, melepasnya, dan mengganti namanya, sedangkan `lanti lib file edit` mengubah detail di `ref.bib`. Tidak ada perintah untuk menulis catatan. Agen AI langsung mengedit file di [folder proyek](/id/docs/files/), lalu menjalankan `lanti lib check` untuk memastikan semuanya beres.

## Yang tidak dapat dirusak agen AI {#safety}

- Perintah `lanti` tidak pernah mengubah PDF makalah. Hasil edit masuk ke salinan, dan keluaran perintah tidak dapat menggantikan file yang disimpan Lanti bersama makalah.
- Perintah yang mengubah pustaka menerima `--dry-run`, yang hanya memberi tahu apa yang akan terjadi.
- Jika proyeknya ada di Git, Anda dapat melihat semua yang diubah agen AI, dan mengembalikannya.
