# Sinkronisasi dan cadangan

Pustaka Anda adalah sebuah folder, jadi sinkronkan dengan cara yang sama seperti file Anda yang lain. Lanti tidak punya sinkronisasi sendiri, dan tidak memakai akun.

## Dengan penyimpanan cloud {#cloud}

Letakkan folder proyek di iCloud Drive, OneDrive, Dropbox, atau layanan lain. Di komputer Anda yang lain, tunggu sampai semua filenya ada, lalu pilih “Tambahkan proyek…” di menu proyek dan pilih foldernya.

Jika Anda menganotasi makalah yang sama di dua komputer pada waktu yang sama, sebagian besar penyimpanan cloud menyimpan dua versi filenya. Tunggu sampai sinkronisasi selesai sebelum berpindah komputer.

## Dengan Git {#git}

Selain PDF dan file yang Anda tambahkan sendiri, semua yang ditulis Lanti berupa teks. Karena setiap anotasi dan setiap bidang BibTeX punya barisnya sendiri, Anda langsung melihat apa yang berubah, dan penggabungan jarang menimbulkan konflik.

Pada umumnya, PDF makalah tidak seharusnya ada di repositori publik. Minta Git mengabaikannya saat Anda membuat proyek:

```sh
lanti lib init --gitignore
```

Jika proyeknya sudah ada, tambahkan kedua baris ini ke `.gitignore`:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Siapa pun yang mendapat repositorinya kemudian dapat menjalankan perintah di bawah ini. PDF yang berasal dari web diunduh lagi dari alamat yang sama dan diperiksa apakah filenya memang sama:

```sh
lanti lib fetch
```

PDF yang Anda seret sendiri tidak punya alamat, jadi kirimkan dengan cara lain.

## Berbagi dengan orang lain {#share}

Bagikan foldernya atau repositori Git-nya. Setiap anotasi mencantumkan siapa yang menambahkannya, dengan nama di “Pengaturan › Umum”. Jika proyek punya [gaya sitasi](/id/docs/styles/#project), sitasi semua orang tampak sama. Lanti tidak punya fitur kerja sama lainnya.

## Yang tidak ikut {#local}

Halaman terakhir yang Anda baca dan apa yang sudah Anda baca diingat terpisah di setiap komputer.

## Cadangan {#backup}

Cukup cadangkan folder proyeknya. Lanti masih baru, jadi pastikan Anda punya cadangan.
