# SuratEntrier

Aplikasi desktop Rust (satu binary, tinggal pakai — tanpa installer,
tanpa WebView, tanpa Node) untuk HMD TEP FIP UM 2026: upload surat
PDF/DOCX, pilih Excel + sheet, lihat barisnya, lalu export tabel rekap
ke Word dengan format yang sama seperti contoh.

## Keputusan

- **Pendekatan: B — eframe / egui, Rust murni.** Diputuskan 2026-12-08
  karena client harus tinggal pakai tanpa install runtime apa pun.
  Tauri dipertimbangkan dan ditolak untuk kriteria ini (butuh WebView2
  di Windows, WebKitGTK di Linux).
- Preseden: `camera-desktop` di ThinkPad sudah memakai `eframe` 0.31 +
  `rfd` 0.15.

## Isi folder ini

- `docs/superpowers/specs/2026-12-08-surat-entrier-design.md` — design
  (intent, goals, non-goals, pendekatan, alur, keputusan).
- `docs/superpowers/plans/2026-12-08-surat-entrier.md` — implementation
  plan, 10 task (Task 0–9), TDD. **Baca ini dulu sebelum coding.**
- `docs/evidence-excel-pdf.md` — bukti dari file asli: isi PDF UM BBM,
  struktur Excel, kosakata Jenis Surat, pemetaan ke tabel Word,
  jebakan tanggal MM/DD, dan inkonsistensi file.

## Alur (diputuskan 2026-12-08)

- **Step 1:** upload PDF sebanyak mungkin (batch), periksa/koreksi hasil
  ekstraksi.
- **Step 2:** upload Excel existing atau file baru. Masuk mode Excel,
  baris otomatis sudah terisi dari PDF. File baru dibuat dengan struktur
  yang sama seperti register yang ada (sheet default SURAT MASUK).
- **Step 3:** centang baris, lalu Catat ke Excel (backup dulu), lalu
  Export Word tabel rekap.

## Validasi (diputuskan 2026-12-08)

Dua panel dalam satu aplikasi: kiri daftar baris Excel, kanan daftar
PDF + penampil PDF. Klik baris Excel (mis. `Undangan UM BBM`) → PDF
pasangannya otomatis terbuka di panel kanan. Jenis Surat, Nama
Kegiatan, dan Pengirim ditandai kuning ("belum divalidasi") di kedua
panel; konfirmasi per field menghilangkan kuningnya, dan baris yang
masih kuning tidak bisa dicatat/diekspor. Penampil PDF di dalam
aplikasi adalah bagian tersulit dari pilihan eframe — plan Task 6b
menjadikannya spike: kalau tidak ada cara render yang portabel,
fallback-nya tampilan teks hasil ekstraksi, dan keputusannya kembali
ke kamu.

## Yang masih butuh jawaban kamu sebelum build

1. Review plan ini — apakah menangkap maumu? (Terutama Task 5–7 yang
   sekarang surat-dulu.)
2. Aplikasi menulis baris baru ke dalam file Excel — diputuskan
   2026-12-08 (ya, tulis). Aturannya di plan Task 5b.
3. ACARA di Word: dari baris `acara:` di surat (versi panjang) atau dari
   Nama Kegiatan Excel (versi pendek)? (Di plan diasumsikan dari surat,
   fallback Excel.)
4. Soal .docx "untuk pembuatan surat resmi": yang saya tulis di design
   adalah .docx upload = draft surat resmi, .docx hasil = tabel rekap.
   Betulkan saya kalau maksudmu aplikasi juga harus membuat surat
   resminya dari template — itu pekerjaan terpisah.
4. File .docx asli yang berisi tabel contoh itu, kalau ada — supaya font,
   ukuran, margin, dan orientasi halaman tidak ditebak dari screenshot.
5. Satu contoh surat .docx HMD (untuk Task 4) — formatnya beda dari
   surat UM, parser harus dites ke keduanya.
6. Format Word untuk SURAT KELUAR — di luar v1 sampai contohnya ada.

## Cara eksekusi (pilih satu setelah review plan)

- **Subagent-driven** — subagent baru mengerjakan tiap task, reviewer
  baru memeriksa sebelum task berikutnya. Paling teliti.
- **Native** — saya kerjakan semua task di sesi ini, lalu satu reviewer
  memeriksa seluruh hasil di akhir. Paling cepat/murah.

## Lokasi

Folder ini disalin ke ThinkPad: `~/Project/SuratEntrier/surat-entrier/`,
di samping file sumber yang sudah ada di sana
(`Undangan_UM_BBM.pdf`, `Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx`).
Build dan test jalan di ThinkPad (`~/.cargo/bin`); Rust tidak ada di VM ini.
