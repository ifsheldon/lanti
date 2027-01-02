# Folder proyek

Proyek adalah folder biasa, dan file di dalamnya adalah pustaka itu sendiri. Tidak ada basis data yang tersembunyi di tempat lain. Edit dengan editor, olah dengan skrip, atau biarkan agen AI mengubahnya, dan Lanti langsung menampilkan hasilnya.

## Susunannya {#layout}

```
my-research/
  lanti.toml                      penanda proyek, berisi pengaturannya
  refs/                           semua makalah ada di sini
    transformers/                 sebuah koleksi
      vaswani2017attention/       sebuah makalah, dinamai dengan kunci sitasinya
        vaswani2017attention.pdf
        ref.bib                   detailnya
        metadata.toml             tag dan waktu ditambahkan
        lock.toml                 asal PDF dan checksum-nya
        annotation.jsonc          anotasi
        assets/                   catatan, salindia, video
    course/week1/                 koleksi lain
      vaswani2017attention/
        link.toml                 tautan ke makalah di atas
```

Naskah dan kode Anda juga boleh disimpan di folder proyek. Lanti hanya mengurus `refs/`.

## Setiap file {#each}

| File | Isinya | Boleh saya edit? |
|---|---|---|
| `lanti.toml` | Nama proyek, gaya sitasi, dan pengaturan lainnya | Ya |
| `KEY.pdf`, `KEY.epub` | Makalahnya | Sebaiknya jangan: letak anotasi jadi tidak tepat lagi |
| `ref.bib` | Satu entri BibTeX | Ya |
| `metadata.toml` | Tag dan waktu ditambahkan | Ya |
| `annotation.jsonc` | Anotasi | Ya |
| `KEY.pdf.ocr.json` | Teks yang dikenali dari hasil pindaian | Ditulis oleh Lanti |
| `assets/` | Hal lain tentang makalah ini | Ya, isi sesuka Anda |
| `lock.toml` | Alamat unduhan dan checksum setiap PDF | Ditulis oleh Lanti |
| `link.toml` | Mengarah ke item di koleksi lain | Ditulis oleh Lanti |

Setelah mengedit, periksa apakah semuanya masih dapat dibaca:

```sh
lanti lib check
```

Ubah kunci sitasi di aplikasi atau dengan `lanti lib rename`, bukan dengan mengganti nama foldernya: kunci itu tertulis di beberapa file.

## Pengaturan proyek {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

Ini file `lanti.toml`. Setiap barisnya opsional, dan file kosong pun cukup.

- `name` adalah nama proyek di aplikasi. Jika tidak ada, yang dipakai adalah nama foldernya.
- `refs` adalah folder-folder tempat makalah berada.
- `style` adalah [gaya sitasi](/id/docs/styles/#project), supaya semua orang yang punya proyek ini mendapat sitasi yang sama. Untuk gaya yang tidak dibawa Lanti, letakkan file `.csl`-nya di samping `lanti.toml` dan tulis nama filenya di sini.
- `locale` adalah bahasa sitasi, untuk gaya yang tidak menentukan bahasanya sendiri.
- `related` berisi [makalah yang saling terkait](/id/docs/library/#related), satu kelompok per baris.

Komentar yang Anda tulis di dalamnya dipertahankan.

## Detail {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Satu file berisi satu entri, dan kuncinya sama dengan nama foldernya. Tulis huruf beraksen dan aksara Tionghoa apa adanya. Yang tidak punya jenis di BibTeX, seperti film atau ceramah, ditulis sebagai `@misc`, dan `entrysubtype` menyebutkan jenisnya.

## Tag {#metadata}

```toml
tags = ["nlp", "baca saksama"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` boleh tidak ada. File di `assets/` yang dicantumkan di situ juga mendapat checksum di `lock.toml`.

## Anotasi {#annotations}

Setiap anotasi ditulis di barisnya sendiri, jadi Git menunjukkan mana yang ditambahkan atau diubah.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "gagasan utama", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` adalah teks yang ditandai, `comment` komentarnya, dan `by` siapa yang menambahkannya.
- Letak, seperti `quads`, memakai koordinat PDF itu sendiri. Untuk menambahkan anotasi, [`lanti annotate`](/id/docs/agents/#annotate) lebih mudah karena letaknya dihitungkan untuk Anda.
- Pada buku, `chapter` dan `at` menggantikan `page` dan `quads`: di bab mana anotasi itu berada, dan pada karakter yang mana.
- Anda dapat menulis komentar dengan `//`. Komentar yang berada di barisnya sendiri dipertahankan.

Untuk melihat format lengkap salah satu file ini, jalankan misalnya:

```sh
lanti schema annotation.jsonc
```

## Yang tidak ada di proyek {#outside}

Halaman terakhir yang Anda baca, apa yang sudah Anda baca, tata letak jendela dan daftar, serta pengaturan Anda hanya disimpan di komputer ini, di luar proyek. Jika semua itu hilang, makalah dan anotasi Anda tetap ada.

| Sistem | Pengaturan | Lainnya | Log |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | folder yang sama | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` di folder sebelumnya |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` di folder sebelumnya |

Untuk menampilkan lokasinya di komputer Anda, jalankan:

```sh
lanti paths
```

- **Pengaturan** ada di `settings.toml`. Semuanya tercantum di situ dengan nilai bawaan dan penjelasannya, termasuk beberapa yang tidak ada di jendela Pengaturan. Edit filenya, dan perubahannya terlihat saat Anda kembali ke jendela Lanti.
- **Log** menyimpan 3 hari terakhir. Anda dapat mengubahnya di “Pengaturan › Pemecahan masalah”.
