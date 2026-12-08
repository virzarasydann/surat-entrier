# SuratEntrier — Design

Tanggal: 2026-12-08. Status: **draft, menunggu persetujuan pengguna
sebelum ada code yang ditulis.**
Bukti sumber: `docs/evidence-excel-pdf.md` (angka-angka di bawah berasal
dari file PDF/Excel/screenshot yang dilampirkan, bukan dari ingatan).

## Intent dan kenapa

HMD TEP FIP UM 2026 mencatat surat masuk/keluar di Excel
(`Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx`, sheet SURAT MASUK 32
baris, SURAT KELUAR 129 baris), lalu menyusun ulang isinya secara manual
menjadi tabel Word rekap surat — 8 kolom, dikelompokkan per bulan, nomor
urut restart tiap bulan. Pekerjaan manual itu lambat dan rawan salah ketik,
apalagi tiga kolom Word (NO SURAT, TANGGAL KEGIATAN, ACARA, KEPADA) tidak
ada di Excel dan hanya ada di isi suratnya.

SuratEntrier adalah aplikasi desktop yang melakukan pekerjaan itu:
pengguna upload surat (PDF/DOCX), pilih file Excel + sheet, lihat baris
Excel di layar, periksa hasil ekstraksi dari surat, lalu aplikasi
menghasilkan file Word dengan tabel yang sama formatnya dengan contoh.

Pengguna: pengurus HMD TEP (admin surat), satu orang di satu komputer,
offline, file milik sendiri. Bukan aplikasi web, bukan multi-user.

## Goals

1. Upload satu atau banyak surat PDF/DOCX; aplikasi mengekstrak Nomor,
   Hal, tanggal surat, tanggal kegiatan, acara, dan Yth/Kepada.
2. Jenis Surat diambil dari `Hal:` dengan aturan yang benar untuk semua
   jenis yang ada di Excel (bukan sekadar kata pertama): `Undangan UM BBM`
   → `Undangan`; `Surat Izin Kegiatan ...` → `Surat Izin Kegiatan`.
   Kalau tidak dikenali, pengguna memilih manual — tidak ada tebakan diam-diam.
3. Pilih file Excel dan sheet-nya (SURAT MASUK / SURAT KELUAR / lainnya);
   tampilkan baris-barisnya di tabel layar dengan kolom aslinya.
4. Pertemukan surat dengan baris Excel (cocokkan nama file / nama kegiatan,
   atau buat baris baru), dan biarkan pengguna mengoreksi tiap field hasil
   ekstraksi sebelum export.
5. Generate file .docx berisi tabel rekap yang sama formatnya dengan contoh
   di screenshot: 8 kolom, spanduk bulan, nomor restart per bulan,
   TANGGAL MASUK `DD/MM/YYYY`, TANGGAL KEGIATAN format panjang Indonesia.
6. Jalan di Windows, macOS, dan Linux dari satu codebase Rust.

## Non-goals (v1)

- Tidak menulis balik ke file Excel. Excel hanya dibaca.
- Tidak memindai surat hasil scan/foto (tanpa text layer) — beri peringatan,
  jangan OCR diam-diam.
- Tidak mengelola arsip surat (folder, pencarian arsip) dan tidak ada
  sinkronisasi/cloud.
- Tidak ada format Word untuk SURAT KELUAR di v1, karena contoh yang
  diberikan hanya format SURAT MASUK. Sheet SURAT KELUAR tetap bisa
  dilihat di layar; export Word-nya diputuskan di D5 di bawah.

## Anti-goals

- Aplikasi yang "kelihatan berhasil" padahal salah mengisi: tanggal
  terbalik hari/bulan, jenis surat terpotong, atau kolom terisi dari surat
  yang salah. Setiap keraguan harus terlihat di layar, bukan disembunyikan.
- Format Word yang "kira-kira mirip" tapi tidak dicek terhadap contoh.
  Output pertama harus dibandingkan sel lawan sel dengan screenshot.

## Constraints

- Bahasa: Rust, desktop, Windows + macOS + Linux. Satu codebase.
- Offline penuh. Tidak ada data yang keluar dari komputer.
- Input: `.pdf`, `.docx`, `.xlsx` (juga `.xls` kalau memungkinkan tanpa
  menambah risiko; diputuskan di spike Task 1).
- Output: `.docx` yang bisa dibuka di Word/LibreOffice tanpa perbaikan.
- Toolchain di ThinkPad sudah ada: Rust di `~/.cargo/bin` (rustc/cargo),
  dan ada preseden aplikasi desktop Rust di `~/Project/camera-rust`
  (workspace, `camera-desktop` memakai `eframe` 0.31 + `rfd` 0.15).
  Rust TIDAK ada di VM ini; build dan test jalan di ThinkPad.
- File sumber sudah ada di ThinkPad di `~/Project/SuratEntrier/`
  (PDF + XLSX). Folder ini (design + plan + bukti) disalin ke sana.

## Approaches

### A. Tauri 2 — Rust core + UI web (direkomendasikan)

Backend Rust (parsing PDF/DOCX/XLSX, generate DOCX) lewat Tauri commands;
frontend HTML/CSS/JS (Vite + TypeScript polos, tanpa framework) untuk tabel
baris, pilih sheet, dan koreksi field. Installer per OS dari Tauri bundler
(MSI, DMG, AppImage/deb).

- Plus: tabel layar (pilih baris, edit sel, filter, tab sheet) paling mudah
  dan paling rapi di UI web; preview tabel Word gampang dibuat; bundling
  per OS sudah jadi.
- Minus: dua bahasa (Rust + TS), butuh Node saat build, butuh WebView di
  tiap OS (WebView2 di Windows, WebKit di macOS/Linux). Build Linux butuh
  paket webkitgtk.
- Cocok karena produk ini intinya adalah "tabel + koreksi data + export
  dokumen", bukan rendering real-time.

### B. eframe / egui — Rust murni, satu bahasa

Sama seperti `camera-desktop` yang sudah dimiliki pengguna
(`eframe` 0.31, `rfd` 0.15 untuk file dialog). Satu binary, tanpa WebView,
tanpa Node, build hanya dengan cargo.

- Plus: satu bahasa, sudah ada pola yang pengguna kenal, binary kecil,
  jalan di ThinkPad Linux tanpa dependensi sistem tambahan.
- Minus: tabel dengan banyak baris + edit sel + teks panjang yang wrap
  harus dibuat manual di egui (lebih banyak code, UX lebih kasar);
  installer per OS harus diurus sendiri.
- Cocok kalau pengguna mengutamakan satu bahasa dan tidak mau Node/WebView.

### C. iced / Slint — tidak dipilih

UI native Rust yang lebih rapi dari egui, tapi tidak ada preseden di
proyek pengguna, ekosistem file dialog dan tabelnya lebih tipis, dan
keuntungannya atas B tidak sebanding dengan risiko belajarnya untuk v1.
Dibuang.

**Rekomendasi: B (eframe / egui) — diputuskan 2026-12-08.** Alasan: client
harus "tinggal pakai" tanpa install ini-itu. B menghasilkan satu binary
yang bisa langsung dijalankan (copy-paste, double-click), tanpa WebView,
tanpa Node, tanpa runtime tambahan. A (Tauri) kalah di kriteria ini:
di Windows butuh WebView2, di Linux butuh WebKitGTK dari sistem.
Trade-off yang diterima: tabel layar + edit sel di egui harus dibuat
manual dan UX-nya lebih kasar daripada UI web — itu harga dari
satu-binary. Task 1–5 dan 7–8 (parsing, model, generate DOCX) sama saja
di kedua pendekatan; yang berubah hanya Task 0, 6, dan 9.

## Keputusan yang dibuat pengguna (dicatat di sini saat dijawab)

- Pendekatan: **B (eframe / egui)** — diputuskan 2026-12-08, karena client
  harus tinggal pakai tanpa install runtime apa pun.
- Alur: **surat dulu, baru Excel** — diputuskan 2026-12-08. Step 1
  upload PDF sebanyak mungkin (batch); Step 2 upload Excel existing
  atau file baru. Excel hanya sebagai pencatatan; sumber field
  NO SURAT / TANGGAL KEGIATAN / ACARA / KEPADA adalah suratnya, bukan
  Excel. Saat masuk mode Excel, baris otomatis sudah terisi dari PDF.
- ACARA: dari baris `acara:` di surat (versi panjang), fallback ke
  Nama Kegiatan Excel — perlu konfirmasi.
- Template Word: file .docx asli belum ada; v1 dibangun dari screenshot
  dan dikonfirmasi lewat contoh output — perlu file .docx asli kalau ada.

## Alur yang diusulkan (untuk dikonfirmasi)

Diputuskan 2026-12-08 oleh pengguna: **surat dulu, baru Excel.**
Excel hanya sebagai pencatatan.

**Step 1 — Upload PDF sebanyak mungkin.** Multi-select, batch.
   Tiap surat diparsing; hasilnya tampil dengan status per field:
   OK / tidak ditemukan / tidak dikenali. Pengguna memeriksa dan
   mengoreksi hasil ekstraksi (terutama Jenis Surat, TANGGAL KEGIATAN,
   KEPADA) sebelum lanjut.
**Step 2 — Upload Excel, existing atau file baru.**
   - File existing: pilih file Excel dan sheet-nya (SURAT MASUK /
     SURAT KELUAR / lainnya) sebagai tempat pencatatan.
   - File baru: pengguna tentukan lokasi/nama file; aplikasi membuatkan
     workbook baru dengan struktur yang sama seperti file register yang
     ada (header baris 4–5, kolom yang sama, sheet default SURAT MASUK).
   - Saat masuk mode Excel, baris-baris **otomatis sudah terisi sesuai
     PDF yang di-upload** — tiap surat menjadi satu baris baru, tanpa
     perlu menautkan satu per satu. Baris Excel yang sudah ada tetap
     tampil. Kalau sebuah surat ternyata sudah tercatat (cocok nama file
     / nama kegiatan), aplikasi menandainya sebagai duplikat dan tidak
     membuat baris ganda — pengguna yang memutuskan.
   - File Excel belum diubah pada titik ini; penulisan terjadi di Step 4.
**Step 3 — Periksa, koreksi, centang.** Pengguna mencentang baris yang
   mau masuk ke Word (baris baru dari surat, dan/atau baris Excel yang
   sudah ada) dan mengoreksi field yang ditandai meragukan.
**Step 4 — Catat ke Excel.** Pengguna tekan Catat: aplikasi menulis
   baris baru ke file Excel (diputuskan 2026-12-08: ya, tulis).
   Aturannya ada di plan Task 5b: backup dulu, tulis lewat file
   sementara, sisipkan baris setelah baris terakhir grup bulannya,
   No = nomor terakhir di bulan itu + 1. Untuk file baru, file dibuat
   di lokasi yang dipilih.
**Step 5 — Export Word.** Pengguna tekan Export Word, pilih lokasi
   simpan. Aplikasi menulis .docx: satu tabel rekap, spanduk bulan dari
   bulan TANGGAL MASUK, nomor restart per bulan, baris terpilih saja,
   urut tanggal.

Catatan soal .docx (perlu dikonfirmasi): yang dimaksud pengguna
"docx itu untuk pembuatan surat resmi" dicatat sebagai: file .docx
yang di-upload adalah draft surat resmi, dan file .docx yang
dihasilkan aplikasi adalah tabel rekap (dokumen rekap, bukan suratnya
sendiri). Kalau yang dimaksud adalah aplikasi juga harus membuat surat
resminya dari template, itu pekerjaan terpisah dan belum masuk plan ini.

## Validasi (diputuskan 2026-12-08)

Layar validasi adalah dua panel berdampingan dalam satu aplikasi:
panel kiri daftar baris Excel, panel kanan daftar PDF yang di-upload
plus penampil PDF-nya.

- Klik satu baris di Excel (mis. Nama Kegiatan `Undangan UM BBM`)
  → aplikasi otomatis mendeteksi PDF pasangannya dan membukanya di
  panel kanan, masih di dalam aplikasi yang sama. Pencocokan pertama
  lewat kolom File Surat (nama file), kalau tidak cocok lewat Nama
  Kegiatan (fuzzy). Kalau tidak ada pasangan, panel PDF menampilkan
  "PDF tidak ditemukan" — jangan buka file yang salah.
- Sebaliknya, klik satu PDF di daftar kanan → baris Excel pasangannya
  ikut tersorot.
- Tiga field ditandai **kuning** di kedua panel sebagai "perlu dicek
  kecocokannya": Jenis Surat, Nama Kegiatan, Pengirim. Kuning artinya
  belum divalidasi. Pengguna membandingkan isinya antara Excel dan
  surat, lalu mengonfirmasi per field: cocok → tanda kuning hilang
  (terkonfirmasi); tidak cocok → pengguna koreksi nilainya di panel
  edit, dan field itu ditandai merah sampai diperbaiki. Arti warna ini
  usulan — pengguna boleh mengubahnya.
- Validasi ini terjadi sebelum Catat ke Excel dan Export Word: baris
  yang masih kuning tidak ikut tercatat/diekspor sampai dikonfirmasi.

Ketegangan yang dicatat jujur di sini: penampil PDF di dalam aplikasi
adalah bagian tersulit dari pilihan eframe. eframe tidak punya penampil
PDF bawaan; merender halaman PDF butuh library tambahan (lihat plan
Task 6b: spike `pdfium-render` dengan library Pdfium yang ikut
dibawa di folder aplikasi, atau alternatif lain). Kalau spike itu
gagal, fallback-nya adalah tampilan teks hasil ekstraksi di panel
kanan (bukan halaman PDF visual) — tetap di dalam aplikasi, tapi
bukan PDF-nya yang terlihat. Keputusan fallback ini dikembalikan ke
pengguna saat spike selesai, bukan diputuskan diam-diam.

## Keputusan desain yang sudah diambil (alasan di bukti)

- Jenis Surat: pencocokan awalan terpanjang terhadap kosakata dari Excel
  (MASUK 3 nilai, KELUAR 13 nilai), case-insensitive. Bukan kata pertama.
  Tidak cocok → "tidak dikenali" + pilih manual.
- Pengelompokan bulan Word: dari bulan TANGGAL MASUK, bukan kolom Bulan
  Excel (kolom itu terbukti tidak konsisten — baris KKM III berlabel FEB
  tapi masuk JANUARI di Word).
- Tanggal Masuk: tampilkan teks sel bila ada; nilai tanggal asli yang
  harinya ≤ 12 ditandai ambigu karena jebakan locale MM/DD di file ini
  (lihat bukti §6). Jangan pernah membalik diam-diam.
- KEPADA: ambil dari `Yth.`; `Daftar Terlampir` dipertahankan apa adanya.
- Nilai Excel yang aneh (mis. tahun 2006, ejaan `Permohononan`) ditampilkan
  apa adanya dan ditandai, bukan diperbaiki diam-diam.
- Semua field hasil ekstraksi bisa dikoreksi pengguna sebelum export.
  Export tidak pernah memakai nilai yang ditandai meragukan tanpa
  konfirmasi pengguna.

## Yang diserahkan ke builder (tidak diputuskan di sini)

- Nama binary dan nama aplikasi final, ikon.
- Pilihan persis crate PDF (hasil spike Task 1 yang memutuskan:
  `pdf-extract` vs `lopdf` vs lainnya, berdasarkan PDF contoh).
- Apakah `.xls` lama didukung.
- Detail lebar kolom dan font tabel Word final (menunggu file .docx asli
  atau persetujuan atas contoh output pertama).
- Format Word SURAT KELUAR (D5) — di luar v1 sampai contohnya ada.
