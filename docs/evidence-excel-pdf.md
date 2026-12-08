# Bukti sumber — SuratEntrier (diperiksa 2026-12-08)

Sumber yang dibaca langsung, bukan dari ingatan: `Undangan_UM_BBM.pdf`,
`Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx`, dan screenshot tabel Word
(`image-6adbce47.png`). Semua angka di bawah berasal dari file-file itu.

## 1. PDF contoh: Undangan UM BBM

- Nomor: `13.5.8/UN32.1.1/KM/2026`
- Tanggal surat: 13 Mei 2026
- Hal: `Undangan UM BBM` → jenis yang diambil: **Undangan**
- Yth: `Daftar Terlampir` (29 penerima di lampiran)
- Acara: `Koordinasi UM BBM untuk ORMAWA angkatan 2024`
- Hari/tanggal kegiatan: Rabu, 13 Mei 2026, pukul 11:00 s.d. 12:00, online via Zoom
- Dibuat dengan TCPDF → ada text layer, bisa diekstrak teksnya (bukan scan).

Baris padanannya di Excel ada di sheet SURAT MASUK, grup MEI, No 2:
Tanggal `13/05/2026`, Jenis `Undangan`, Nama Kegiatan `Undangan UM BBM`,
Pengirim `Fakultas`, File Surat `2. Undangan UM BBM.pdf`.

## 2. Excel — struktur

Sheet: `HALAMAN UTAMA`, `SURAT MASUK`, `SURAT KELUAR`, `REKAP NOTULENSI`.

SURAT MASUK (baris data 6–37, 32 baris berisi Jenis Surat):

| Kolom | Isi |
|---|---|
| A Bulan | label grup bulan, hanya di baris pertama tiap grup (JAN, FEB, MARET, APRIL, MEI, JULY, AUGUST, SEPT, OKT, NOV, DEC) |
| B Tanggal | Tanggal Masuk — campuran teks `24/01/2026` dan tanggal Excel asli |
| C No | nomor urut, restart tiap bulan |
| D Jenis Surat | Undangan (28), Pemberitahuan (3), Dispensasi (1) |
| E Nama Kegiatan | nama kegiatan versi pendek |
| F Pengirim | instansi pengirim |
| G File Surat | nama file suratnya |

SURAT KELUAR (baris data 6–134, 129 baris berisi Jenis Surat):

| Kolom | Isi |
|---|---|
| A Bulan, B Tanggal, C No | sama seperti di atas |
| D Jenis surat | 13 nilai berbeda (lihat §3) |
| E Tujuan, F Pengaju, G Nama kegiatan, H Pembuat, I Status | — |
| J Draft-File Surat (Word), K Resmi-File Surat | nama file |

Baris 36–37 SURAT MASUK tidak lengkap (Pengirim/File kosong, satu baris
hanya tanggal+nomor). Aplikasi tidak boleh crash pada baris seperti ini.

## 3. Kosakata Jenis Surat (dari Excel, apa adanya)

SURAT MASUK: `Undangan`, `Pemberitahuan`, `Dispensasi`.

SURAT KELUAR (13 nilai, jumlah kemunculan):
`Permohonan Delegasi Lomba` 85, `Undangan` 14,
`Peminjaman Sarana dan Prasarana` 12, `Dispensasi Kuliah` 5,
`Surat Izin Kegiatan` 2, `Surat Izin Survei` 2, `Surat Permohonan Juri` 2,
`Surat Permohonan Lapangan Voli` 2, `Surat Kunjungan Industri` 1,
`Proposal FESKREF#10` 1, `Peminjaman Gedung RCE Center Malang` 1,
`SURAT MOU` 1, `Permohononan Peminjaman Lapangan` 1 (ejaan asli di file,
dengan dobel "no" — jangan diam-diam dibetulkan, tampilkan apa adanya).

Aturan klasifikasi yang diusulkan: cocokkan **awalan terpanjang** dari isi
`Hal:` dengan kosakata di atas (case-insensitive, spasi dinormalisasi).
Contoh: `Undangan UM BBM` → `Undangan`; `Surat Izin Kegiatan First
Gathering ACE` → `Surat Izin Kegiatan`. Kalau tidak ada yang cocok, jenis
dikasih label "tidak dikenali" dan pengguna memilih manual di UI — jangan
menebak diam-diam. Aturan "ambil kata pertama" SALAH untuk nilai seperti
`Permohonan Delegasi Lomba` atau `Peminjaman Sarana dan Prasarana`.

## 4. Tabel Word target (dari screenshot, bukan dari file .docx)

File .docx aslinya TIDAK dilampirkan — hanya screenshot. Yang terlihat:

- 8 kolom: NO | INSTANSI | NO SURAT | HAL | TANGGAL MASUK | TANGGAL KEGIATAN | ACARA | KEPADA
- Baris header tebal, rata tengah.
- Baris spanduk bulan (JANUARI, FEBRUARI, ...) digabung 8 kolom, tebal,
  rata tengah, huruf kapital.
- Nomor urut restart tiap bulan (JANUARI 1–2, FEBRUARI 1–10).
- TANGGAL MASUK format `DD/MM/YYYY` (`24/01/2026`, `05/02/2026`).
- TANGGAL KEGIATAN format panjang Indonesia (`29 Januari s.d 1 Februari 2026`,
  `6 Februari 2026`).
- Yang TIDAK bisa dipastikan dari screenshot: jenis/huruf dan ukuran font,
  margin dan orientasi halaman (kemungkinan landscape), lebar tiap kolom,
  warna/shading header. Ini harus dikonfirmasi dari file .docx asli atau
  dari contoh output yang sudah benar.

## 5. Pemetaan Excel + surat → kolom Word (SURAT MASUK)

| Kolom Word | Sumber | Catatan |
|---|---|---|
| NO | Excel C, per grup bulan | restart tiap bulan |
| INSTANSI | Excel F Pengirim | |
| NO SURAT | **Surat (PDF/DOCX) Nomor** | TIDAK ada di Excel |
| HAL | Jenis Surat — dari `Hal:` surat atau Excel D | keduanya harus cocok; kalau beda, tampilkan dan minta pengguna memilih |
| TANGGAL MASUK | Excel B | lihat §6 soal jebakan tanggal |
| TANGGAL KEGIATAN | **Surat: hari/tanggal acara** | TIDAK ada di Excel |
| ACARA | **Surat: baris `acara:`** (versi panjang) | Excel E hanya versi pendek; bukti: baris Pelantikan di screenshot ACARA-nya jauh lebih panjang dari Excel E |
| KEPADA | **Surat: baris `Yth.`** | `Daftar Terlampir` dipertahankan apa adanya |

Jadi: Excel saja TIDAK cukup untuk mengisi tabel Word. Tiga kolom
(NO SURAT, TANGGAL KEGIATAN, ACARA, KEPADA) hanya ada di isi surat.
Alur "upload surat lalu pilih Excel" harus mempertemukan keduanya:
cocokkan surat ke baris Excel (nama file di kolom G, atau Nama Kegiatan),
atau buat baris baru dari surat.

## 6. Jebakan tanggal — WAJIB dibaca sebelum coding

Tanggal di Excel ini tidak konsisten, dan ini bukan asumsi:

- Sebagian sel berupa **teks** (`24/01/2026`, `13/05/2026`) — artinya jelas DD/MM/YYYY.
- Sebagian berupa **tanggal Excel asli**, dan nilainya menyimpan bulan/hari
  terbalik dari yang dimaksud. Contoh: baris Pelantikan (grup FEB) tersimpan
  sebagai 2026-05-02, padahal tabel Word menampilkan `05/02/2026`.
  Baris Opium tersimpan 2026-06-02, Word menampilkan `06/02/2026`.
  Baris Open House tersimpan 2026-10-02, Word menampilkan `10/02/2026`.
  Polanya konsisten: yang diketik `05/02/2026` (maksud 5 Februari) tersimpan
  sebagai 2 Mei. Kemungkinan file ini diisi dengan locale MM/DD/YYYY.
- Ada juga salah ketik tahun: SURAT KELUAR baris 16–17 tertulis `26/02/2006`.

Konsekuensi: aplikasi TIDAK BOLEH memformat ulang tanggal Excel asli
secara buta menjadi DD/MM/YYYY — hasilnya akan membalik hari dan bulan
untuk semua tanggal yang harinya ≤ 12. Aturan yang diusulkan: pakai teks
tampilan sel bila ada; bila hanya ada nilai tanggal, tampilkan apa adanya
dan tandai baris yang ambigu (hari ≤ 12) agar pengguna memeriksa.
Ini jadi golden test di plan (Task 1).

## 7. Inkonsistensi lain yang ditemukan (jangan diperbaiki diam-diam)

- Kolom Bulan Excel vs pengelompokan di Word: baris KKM III berlabel Bulan
  `FEB` di Excel tapi tanggalnya 29/01 dan di Word masuk grup JANUARI.
  Jadi pengelompokan bulan di Word mengikuti **bulan Tanggal Masuk**,
  bukan kolom Bulan Excel. Itu yang dipakai di plan, untuk dikonfirmasi.
- SURAT KELUAR grup bulan juga tidak rapi (grup FEB berisi tanggal 17/01;
  grup NOV berisi tanggal 22/04–30/04). Sama: jangan percaya kolom Bulan.
- Ejaan `Permohononan` (dobel "no") dan `SURAT MOU` (kapital semua) di
  SURAT KELUAR dipertahankan apa adanya di kosakata.
