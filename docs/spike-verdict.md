# Spike Verdict — SuratEntrier

Date: 2026-12-08. Verified directly on the ThinkPad against the real fixture files:
- `crates/surat-core/tests/fixtures/Undangan_UM_BBM.pdf`
- `crates/surat-core/tests/fixtures/Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx`

## Task 1: PDF, Excel Dates, DOCX Read, and DOCX Merge

### 1. PDF Text Extraction — Chosen: `pdf-extract = "0.12"`
- **`pdf-extract 0.12.1`:** Preserves visual line grouping on `Undangan_UM_BBM.pdf`:
  - `Nomor : 13.5.8/UN32.1.1/KM/2026 13 Mei 2026`
  - `Hal : Undangan UM BBM`
  - `Yth. Daftar Terlampir`
  - `hari, tanggal : Rabu, 13 Mei 2026`
  - `acara : Koordinasi UM BBM untuk ORMAWA angkatan 2024`
- **`lopdf 0.35.0` (rejected for direct text extraction):** Splits every PDF text operator onto separate lines (`Nomor\n\n:\n\n13.5.8/...`, `Hal\n\n:\n\nUndangan UM BBM`), breaking key-value line parsing. Removed as a direct dependency.

### 2. Excel Reading & Date Trap — Chosen: `calamine = "0.40"` + XLSX `styles.xml` cell format lookup
- `calamine 0.40.0` reads `SURAT MASUK` cell `B8` (Pelantikan) as `Data::DateTime(ExcelDateTime { value: 46144.0, datetime_type: DateTime, is_1904: false })`, whose `as_datetime()` is `2026-05-02 00:00:00` and `Display` is `"46144"`. `calamine` does not expose per-cell `numFmt` codes.
- Inspecting `xl/styles.xml` + `xl/worksheets/sheet2.xml` & `sheet3.xml` revealed the root cause of the MM/DD trap:
  - Custom `numFmts`: `164 => "mm/dd/yyyy"`, `165 => "d mmmm yyyy"`, `166 => "m/d/yyyy"`.
  - Every numeric date cell in Column B of `SURAT MASUK` and `SURAT KELUAR` uses `numFmtId="164"` (`mm/dd/yyyy`). Thus Excel stores `2026-05-02` (serial 46144) and renders `05/02/2026` on screen.
- **Rule implemented in Task 2:**
  - `Data::String(s)` (e.g. `B6 = "24/01/2026"`): preserve text verbatim, `tanggal_ambiguous = false`.
  - `Data::DateTime(dt)` in `.xlsx`: look up the cell's `s` (xf index) -> `numFmtId` -> format code via `zip` + `quick-xml`. Format month-first formats (`mm/dd/yyyy`, `m/d/yyyy`, built-in id 14) as `%m/%d/%Y` (surfacing `05/02/2026` for B8, never `02/05/2026`), and day-first formats (`dd/mm/yyyy`, `d/m/yyyy`) as `%d/%m/%Y`.
  - Set `tanggal_ambiguous = true` whenever a stored Excel `DateTime` has `day <= 12` (so all swapped dates like `2026-05-02` are surfaced as `05/02/2026` AND flagged for user confirmation).
- **`.xls` decision:** Supported for **read-only** loading via `calamine::open_workbook_auto` (zero extra deps/risk; `.xls` `Data::DateTime` falls back to `%d/%m/%Y` with `tanggal_ambiguous = true` when `day <= 12`). Write-back (Task 5b) is `.xlsx` only.

### 3. DOCX Letter Reading — Chosen: `zip` + `quick-xml`
- Standard OOXML unzip of `word/document.xml`, streaming `<w:p>` elements and concatenating `<w:t>` / `<w:tab/>` / `<w:br/>` in document order (naturally covering paragraphs and table cells in layout order).

### 4. DOCX Recap Table Merge — Chosen: `docx-rs = "0.4"` (`0.4.22`)
- `TableCell::new().grid_span(8)` emits `<w:gridSpan w:val="8" />` cleanly in `word/document.xml`. No hand-written XML fallback needed for month banners.

## Task 5b: Excel Write-Back (`.xlsx`)

### Chosen: Surgical OOXML ZIP Patcher (`zip` + `quick-xml`, zero new crates)
- `umya-spreadsheet` could not be fetched while crates.io DNS was offline, and re-serializing an entire workbook risks dropping `xl/drawings/*`, custom `mm/dd/yyyy` `numFmt`s, or altering untouched sheets.
- Our surgical patcher in `crates/surat-core/src/excel_write.rs`:
  1. Copies the original workbook to `<stem>.bak-<timestamp>.xlsx` in the same directory first.
  2. Uses `zip::ZipWriter::raw_copy_file` to copy every untouched entry (`HALAMAN UTAMA`, `SURAT KELUAR`, `REKAP NOTULENSI`, `xl/styles.xml`, `xl/sharedStrings.xml`, `xl/drawings/*`, `xl/theme/*`) **byte-for-byte identically**.
  3. Edits only the target worksheet XML: fills the next pre-formatted empty row inside an existing merged month block (e.g. `MEI` `A34:A40`), or shifts rows + updates `<mergeCells>` when a month block is full (e.g. `APRIL` `A26:A33` -> `A26:A34`), or appends a new month group (e.g. `JUNI`, `No = 1`). Cells stay in strict ascending column order (`A..G` before `H..M`) using `t="inlineStr"` so `sharedStrings.xml` is never mutated.
  4. Writes to a hidden sibling temp file and atomically renames over the destination.
- Verified with `calamine::read_sheet` (100% row-for-row identity on `SURAT KELUAR` and untouched `SURAT MASUK` rows including the `05/02/2026` date trap) and LibreOffice headless conversion (`libreoffice --headless --convert-to pdf`, exit 0).

## Task 6b: In-App PDF Renderer

### Chosen: `hayro = "0.10"` (100% Pure Rust, UI-free in `crates/surat-core/src/pdf_render.rs`)
- **Result: PASS.** Rendered `Undangan_UM_BBM.pdf` page 1 (`892x1262` at `1.5x` scale in `<1s` debug build) cleanly with full legibility: UM logo, Kop Surat, `Nomor`, `Hal`, `Yth. Daftar Terlampir`, `hari, tanggal`, `acara`, QR code, purple stamp, and signature all rendered accurately.
- **Why `hayro` beats `pdfium-render`:**
  - `#![forbid(unsafe_code)]`, pure Rust with embedded standard fonts & CMaps (`default = ["embed-fonts", "embed-cmaps"]`).
  - **Zero native helper libraries** (no `libpdfium.so` / `pdfium.dll` / `libpdfium.dylib` to bundle alongside the binary on Linux/Windows/macOS).
  - Keeps SuratEntrier a true single-binary executable on every OS with zero install step.
- **Module placement:** Lives UI-free in `crates/surat-core/src/pdf_render.rs` (`pdf_page_count`, `render_pdf_page -> RenderedPage { width, height, rgba }`); `src/ui/pdf_viewer.rs` in Task 6b will only upload the current page's RGBA buffer to an `egui::TextureHandle` (caching one page at a time) plus page nav & zoom controls.
