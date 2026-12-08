# Golden Output Check — SuratEntrier

Date: 2026-12-08.
Generated files inspected directly via LibreOffice Writer (`--headless --convert-to pdf`) + `pdftoppm -png -r 150`:
- `output/surat-masuk-2026.docx` (JAN + FEB + MEI No 1–2, 17 rows, 1 page)
- `output/surat-masuk-2026-all32.docx` (all 32 `SURAT MASUK` rows, 5 month banners, 2 pages)

## 1. Cell-by-Cell Verification vs Evidence (`docs/evidence-excel-pdf.md`)

| Month Banner | NO | INSTANSI | NO SURAT | HAL | TANGGAL MASUK | TANGGAL KEGIATAN | ACARA | KEPADA | Match |
|---|---:|---|---|---|---|---|---|---|---|
| `JANUARI` | 1 | HIMAFO | *(no PDF supplied)* | Undangan | 24/01/2026 | *(no PDF)* | Pameran Pascadiklat Himafo 42 | *(no PDF)* | PASS |
| `JANUARI` | 2 | KKM III | *(no PDF supplied)* | Undangan | 29/01/2026 | *(no PDF)* | Rapat Kerja KKM III Periode 2026 | *(no PDF)* | PASS (grouped under JANUARI by TANGGAL MASUK despite Excel Bulan=`FEB`) |
| `FEBRUARI` | 1 | FIP | *(no PDF supplied)* | Undangan | 05/02/2026 | *(no PDF)* | Pelantikan dan Serah Terima Jabatan Pengurus Periode 2026 | *(no PDF)* | PASS (`mm/dd/yyyy` cell B8 preserved as `05/02/2026`, not swapped) |
| `FEBRUARI` | 2 | Opium | *(no PDF supplied)* | Undangan | 06/02/2026 | *(no PDF)* | Rapat Kerja OPIUM FIP Periode 2026 | *(no PDF)* | PASS (`06/02/2026` not swapped) |
| `FEBRUARI` | 3 | HMD PKH FIP | *(no PDF supplied)* | Undangan | 10/02/2026 | *(no PDF)* | Open House Training Managerial Organization (TMO) | *(no PDF)* | PASS (`10/02/2026` not swapped) |
| `FEBRUARI` | 4–13 | HMD MP..UA SERUNI | *(no PDF supplied)* | Undangan / Dispensasi | 11/02..26/02/2026 | *(no PDF)* | Exact Excel Kegiatan values | *(no PDF)* | PASS |
| `MEI` | 1 | KKM III | *(no PDF supplied)* | Undangan | 01/05/2026 | *(no PDF)* | Surat Undangan OPM FIP UM - SEMNAS | *(no PDF)* | PASS (`01/05/2026` not swapped) |
| `MEI` | 2 | Fakultas | `13.5.8/UN32.1.1/KM/2026` | Undangan | `13/05/2026` | `13 Mei 2026` | `Koordinasi UM BBM untuk ORMAWA angkatan 2024` | `Daftar Terlampir` | PASS (auto-linked from `Undangan_UM_BBM.pdf`) |

## 2. Layout, Typography, and Pagination Observed in LibreOffice

- **Page:** A4 Landscape (`297mm x 210mm`), `0.5 in` (`720 dxa`) margins all sides.
- **Font:** Times New Roman 10 pt (headers and month banners bold, centered).
- **Columns:** Fixed grid summing to `15398 dxa`: `NO=650`, `INSTANSI=1850`, `NO SURAT=2550`, `HAL=1500`, `TANGGAL MASUK=1550`, `TANGGAL KEGIATAN=1700`, `ACARA=3648`, `KEPADA=1950`.
  - Visual check caught mid-word wrapping of `NO SURAT` (`13.5.8/UN32.1.1/KM/2026`) and `HAL` (`Pemberitahuan`); column widths were adjusted and re-rendered so both fit on a single line cleanly.
- **Pagination (32-row export `surat-masuk-2026-all32.docx`):** Renders across 2 landscape pages cleanly; all 5 month banners (`JANUARI`, `FEBRUARI`, `MARET`, `APRIL`, `MEI`) and all 32 rows (including incomplete rows 36–37) appear without clipped text or dropped rows.
- **Stress test (105 rows + 250-char ACARA in `word_gen.rs`):** All 105 rows present, numbering restarts cleanly per month (1..35), long ACARA preserved intact.

## 3. Open Items for User Confirmation

- Original `.docx` template not yet supplied: font (`Times New Roman` 10pt), margins (`0.5 in`), landscape orientation, and header/banner light grey shading (`#E6E6E6` / `#F2F2F2`) are assumed defaults; ready to adjust if user provides original `.docx` template or prefers repeated table headers on page 2+.
- For rows without an attached letter PDF/DOCX, `NO SURAT`, `TANGGAL KEGIATAN`, and `KEPADA` stay blank (never guessed), and `ACARA` falls back to Excel's `Nama Kegiatan`.
