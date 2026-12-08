# SuratEntrier Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a single-binary Rust desktop app (eframe/egui) that reads surat PDF/DOCX + an Excel register, links them, and exports a .docx recap table identical in structure to the screenshot example — with nothing for the end user to install.

**Architecture:** Pure-Rust desktop, one binary per OS. A `core` library does all parsing/generation with no UI dependency (Excel read, letter parse, jenis classification, Word build); a thin `eframe` app owns file dialogs, the row table, field correction, and the export button. No network, no WebView, no Node.

**Tech Stack:** Rust edition 2021, `eframe` 0.31 / `egui`, `rfd` 0.15 (file dialogs — same as `camera-desktop`), `calamine` (xlsx read), `pdf-extract` (PDF text, to be confirmed by spike; fallback `lopdf`), `docx-rs` (Word write), `zip` + `quick-xml` (DOCX read), `serde`, `chrono`, `regex`.

**Spec:** `docs/superpowers/specs/2026-12-08-surat-entrier-design.md` and `docs/evidence-excel-pdf.md` in this folder. The plan argues from the spec; executors read both.

## Global Constraints

- One binary per OS, runnable by double-click / copy-paste. No installer, no WebView, no Node, no runtime download at first run.
- Offline only. No data leaves the machine. No telemetry.
- Validation view: two panes in one app (Excel rows left, PDF list + viewer right). Clicking an Excel row auto-opens its paired PDF (filename match first, then fuzzy Nama Kegiatan); clicking a PDF highlights its Excel row. No pair → "PDF tidak ditemukan", never the wrong file.
- Yellow highlighting: Jenis Surat, Nama Kegiatan, and Pengirim start yellow ("belum divalidasi") in both panes. Confirming a match clears the yellow; a mismatch is corrected in the edit panel and flagged red until fixed. A row with any yellow field cannot be recorded to Excel or exported to Word until confirmed.
- In-app PDF rendering is the hardest part of the eframe choice and is spike-gated (Task 6b). If the spike fails, the fallback is an extracted-text view in the right pane, and the user decides — never silently substituted.
- Step 2 Excel may be an existing file or a new file. A new file is created with the same register structure as the existing file (header rows 4–5, same columns, default sheet SURAT MASUK); the user picks its location/name.
- Excel is pencatatan only: the letter is the source of truth for NO SURAT, TANGGAL KEGIATAN, ACARA, and KEPADA. The app appends the new row to the .xlsx (decided 2026-12-08: yes, write back) — see Task 5b for the safety rules (backup first, atomic write via temp file, insert after the last row of its month group). The file is not modified until the user presses Catat.
- Never silently guess: an unrecognised Jenis Surat, an ambiguous date (day ≤ 12), or a missing letter field must be shown flagged in the UI and confirmed by the user before export.
- Word output must open in Word/LibreOffice with no repair prompt.
- Dates: display the Excel cell's text when available; a stored Excel date with day ≤ 12 is ambiguous (MM/DD locale trap, see evidence §6) and must be flagged, not reformatted blindly.
- Jenis Surat uses longest-prefix match against the vocabulary in evidence §3, case-insensitive. First-word extraction is wrong and forbidden.
- Month grouping in Word output comes from the month of TANGGAL MASUK, not the Excel Bulan column.
- Build/test machine is the ThinkPad (`~/.cargo/bin` on PATH there); Rust is not installed on this VM.

## Review Focus

- Excel dates stored as MM/DD (e.g. stored 2026-05-02 means intended 05/02/2026): the app must show `05/02/2026` and flag it, never output `02/05/2026`.
- A `Hal:` with no vocabulary match (e.g. a new jenis): the app must show "tidak dikenali" and force a manual pick, never invent a jenis.
- A scanned/image-only PDF with no text layer: the app must warn per file and leave its fields empty, never fill them from the filename alone.
- A .docx letter in a different template (HMD vs UM layout): a field the parser cannot find must be empty + flagged, never filled from the wrong paragraph.
- A long ACARA or 100+ selected rows: the Word table must paginate and wrap, never clip text or drop rows after the first page.

---

### Task 0: Repo scaffold — eframe app, single binary

**Files:**
- Create: `Cargo.toml`, `src/main.rs`, `src/app.rs`, `crates/surat-core/Cargo.toml` (or `src/core/mod.rs` if single crate is chosen — decide in this task and record it; default: workspace with `surat-core` lib + `surat-entrier` bin, mirroring `camera-rust` layout)
- Create: `README.md`

**Interfaces:**
- Consumes: nothing.
- Produces: `surat_entrier` binary that opens an empty window titled `SuratEntrier`; `surat-core` lib crate with no UI dependency.

- [ ] **Step 1: Write the failing test**
  `cargo test` in the workspace runs and reports 0 tests (scaffold exists, no test yet) — record the exact command and output.
- [ ] **Step 2: Scaffold the workspace**
  Create `Cargo.toml` (workspace, resolver 2, edition 2021), bin crate depending on `eframe = "0.31"`, `rfd = "0.15"`, lib crate `surat-core` with no UI deps. `src/main.rs` opens an eframe window titled `SuratEntrier`; `src/app.rs` holds an empty `App` struct implementing `eframe::App`.
- [ ] **Step 3: Run and verify it builds and runs**
  Run: `~/.cargo/bin/cargo run` on the ThinkPad. Expected: window opens, no panic, title `SuratEntrier`.
- [ ] **Step 4: Commit**
  ```bash
  git add Cargo.toml src README.md
  git commit -m "chore: scaffold eframe workspace"
  ```

### Task 1: Spike — prove the three risky parsers on the real files

**Files:**
- Create: `crates/surat-core/tests/spike_parsers.rs` (throwaway-verification tests; keep the passing ones as golden tests, delete the rest in this task and say which)
- Test: `crates/surat-core/tests/spike_parsers.rs`

**Interfaces:**
- Consumes: `Undangan_UM_BBM.pdf`, `Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx` (fixtures under `crates/surat-core/tests/fixtures/`, copied from `~/Project/SuratEntrier/`).
- Produces: a written spike verdict in `docs/spike-verdict.md`: chosen PDF crate, chosen DOCX-read approach, calamine date behaviour on this file, and whether `docx-rs` can merge cells for month banners.

- [ ] **Step 1: Write the failing tests**
  ```rust
  #[test]
  fn pdf_um_bbm_extracts_nomor_hal_acara() { /* expects Nomor "13.5.8/UN32.1.1/KM/2026", Hal "Undangan UM BBM", acara containing "Koordinasi UM BBM" */ }
  #[test]
  fn excel_masuk_row8_tanggal_displays_05_02_2026() { /* SURAT MASUK row 8 must surface as "05/02/2026", not "02/05/2026" */ }
  #[test]
  fn docx_rs_can_merge_month_banner_cells() { /* build a 1-row table with an 8-column merged cell, assert the docx contains gridSpan */ }
  ```
- [ ] **Step 2: Run tests to verify they fail**
  Run: `~/.cargo/bin/cargo test -p surat-core --test spike_parsers`. Expected: FAIL — functions/crates not wired yet.
- [ ] **Step 3: Run the spike**
  Try `pdf-extract` on the UM BBM PDF; if its text order breaks the `Hal:` line, try `lopdf` and record which one preserves `Nomor`, `Hal`, `acara`, `Yth`. Try `calamine` raw vs formatted values for row 8 and record which call returns `05/02/2026`. Try `docx-rs` merged cell; if it cannot merge, record the fallback (build the table XML for the banner row by hand). Write the verdict to `docs/spike-verdict.md`, including the `.xls` decision (support only if calamine handles it with no extra risk).
- [ ] **Step 4: Run tests to verify they pass**
  Run: `~/.cargo/bin/cargo test -p surat-core --test spike_parsers`. Expected: PASS. Golden tests that pass stay; exploratory asserts are deleted, not left commented.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/tests docs/spike-verdict.md
  git commit -m "spike: verify pdf, excel dates, docx merge on real files"
  ```

### Task 2: Domain model + Excel reader

**Files:**
- Create: `crates/surat-core/src/model.rs`, `crates/surat-core/src/excel.rs`
- Test: `crates/surat-core/tests/excel_reader.rs`

**Interfaces:**
- Consumes: `.xlsx` path, sheet name.
- Produces: `Sheet { name: String, columns: Vec<String>, rows: Vec<Row> }`; `Row { month_label: Option<String>, tanggal_masuk_text: String, tanggal_ambiguous: bool, no: Option<u32>, jenis: String, nama_kegiatan: String, pengirim: String, file_surat: String, raw: Vec<String> }`; `read_sheet(path, sheet_name) -> Result<Sheet>`; `sheet_names(path) -> Result<Vec<String>>`.

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn masuk_sheet_has_32_typed_rows_and_4_sheets() {
      let names = sheet_names(fixture_xlsx()).unwrap();
      assert_eq!(names, vec!["HALAMAN UTAMA", "SURAT MASUK", "SURAT KELUAR", "REKAP NOTULENSI"]);
      let s = read_sheet(fixture_xlsx(), "SURAT MASUK").unwrap();
      assert_eq!(s.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 32);
      assert_eq!(s.rows[0].pengirim, "HIMAFO");
  }
  #[test]
  fn row8_date_is_flagged_ambiguous_not_swapped() {
      let s = read_sheet(fixture_xlsx(), "SURAT MASUK").unwrap();
      let r = &s.rows[2]; // Pelantikan, stored 2026-05-02
      assert_eq!(r.tanggal_masuk_text, "05/02/2026");
      assert!(r.tanggal_ambiguous);
  }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test excel_reader`. Expected: FAIL — `read_sheet` not defined.
- [ ] **Step 3: Implement `read_sheet` / `sheet_names` in `crates/surat-core/src/excel.rs`**
  Header is rows 4–5 (Bulan/DAFTAR SURAT, then Tanggal/No/Jenis Surat/Nama Kegiatan/Pengirim/File Surat); data starts row 6. Skip fully-empty rows and month-label-only rows (JULY/AUGUST/etc. with no data). Keep the cell's displayed text for Tanggal; set `tanggal_ambiguous = true` when the stored value is a real date with day ≤ 12. Keep other sheets generic: columns from row 5, rows as raw strings — SURAT KELUAR must load (129 typed rows) with the same code path.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test excel_reader`. Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/src/model.rs crates/surat-core/src/excel.rs crates/surat-core/tests/excel_reader.rs
  git commit -m "feat: excel sheet reader with date-ambiguity flag"
  ```

### Task 3: PDF letter parser + Jenis classification

**Files:**
- Create: `crates/surat-core/src/letter.rs`, `crates/surat-core/src/jenis.rs`
- Test: `crates/surat-core/tests/letter_pdf.rs`

**Interfaces:**
- Consumes: PDF text (from the Task 1 verdict crate).
- Produces: `Letter { nomor: Option<String>, hal: Option<String>, jenis: Jenis, tanggal_surat: Option<String>, tanggal_kegiatan: Option<String>, acara: Option<String>, kepada: Option<String> }`; `parse_letter_text(text: &str) -> Letter`; `classify_jenis(hal: &str, vocabulary: &[&str]) -> Jenis` where `Jenis::Known(String)` or `Jenis::Unknown(String)`; `JENIS_VOCABULARY` built from evidence §3 (MASUK 3 + KELUAR 13 values, exact spellings kept).

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn um_bbm_pdf_parses_all_fields() {
      let l = parse_letter_file(fixture_pdf()).unwrap();
      assert_eq!(l.nomor.as_deref(), Some("13.5.8/UN32.1.1/KM/2026"));
      assert_eq!(l.jenis, Jenis::Known("Undangan".into()));
      assert_eq!(l.tanggal_kegiatan.as_deref(), Some("13 Mei 2026"));
      assert!(l.acara.unwrap().contains("Koordinasi UM BBM"));
      assert_eq!(l.kepada.as_deref(), Some("Daftar Terlampir"));
  }
  #[test]
  fn empty_text_pdf_leaves_all_fields_empty() {
      let l = parse_letter_text("");
      assert!(l.nomor.is_none() && l.hal.is_none() && l.acara.is_none() && l.kepada.is_none());
      assert!(matches!(l.jenis, Jenis::Unknown(_)));
  }
  #[test]
  fn classify_uses_longest_prefix_not_first_word() {
      assert_eq!(classify_jenis("Surat Izin Kegiatan First Gathering ACE", VOCAB), Jenis::Known("Surat Izin Kegiatan".into()));
      assert_eq!(classify_jenis("Peminjaman Sarana dan Prasarana Aula", VOCAB), Jenis::Known("Peminjaman Sarana dan Prasarana".into()));
      assert!(matches!(classify_jenis("Hal Aneh Sekali", VOCAB), Jenis::Unknown(_)));
  }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test letter_pdf`. Expected: FAIL.
- [ ] **Step 3: Implement `parse_letter_text` and `classify_jenis`**
  Extract `Nomor:` (up to end of line / date), `Hal:` (full line), tanggal surat (date on the Nomor line), `acara:` line, the `hari, tanggal` row, and the `Yth.` line. `classify_jenis` tries vocabulary entries longest-first as a case-insensitive prefix of the Hal text (whitespace normalised); no match → `Unknown` with the full Hal kept for manual pick. A field not found stays `None` — never fill it from the filename.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test letter_pdf`. Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/src/letter.rs crates/surat-core/src/jenis.rs crates/surat-core/tests/letter_pdf.rs
  git commit -m "feat: pdf letter parser and jenis classification"
  ```

### Task 4: DOCX letter parser (same fields, same tests)

**Files:**
- Create: `crates/surat-core/src/docx_read.rs`
- Test: `crates/surat-core/tests/letter_docx.rs`

**Interfaces:**
- Consumes: `.docx` path.
- Produces: `parse_docx_letter(path) -> Result<Letter>` reusing `parse_letter_text` from Task 3 on the document's paragraph text joined in order.

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn docx_letter_parses_like_pdf() { /* fixture .docx supplied by the user; expects nomor/hal/jenis/acara/kepada per its own content — fill exact values in when the fixture lands, do not invent them here */ }
  #[test]
  fn docx_with_no_hal_leaves_jenis_unknown() { /* a docx without a Hal line yields Jenis::Unknown, not a guessed jenis */ }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test letter_docx`. Expected: FAIL (no fixture yet counts as fail — the task is blocked until the user supplies one sample HMD .docx; record that in the commit message if the fixture is still missing).
- [ ] **Step 3: Implement `parse_docx_letter`**
  Unzip the .docx, read `word/document.xml`, extract paragraph texts in document order (tables included, in order), join with newlines, call `parse_letter_text`. No template assumptions: if the UM and HMD layouts differ, the shared regexes from Task 3 must still find the fields or leave them empty.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test letter_docx`. Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/src/docx_read.rs crates/surat-core/tests/letter_docx.rs
  git commit -m "feat: docx letter parser"
  ```

### Task 5: New rows from letters, link to Excel rows if already recorded

**Files:**
- Create: `crates/surat-core/src/linking.rs`
- Test: `crates/surat-core/tests/linking.rs`

**Interfaces:**
- Consumes: `Vec<Row>` (Task 2), `Vec<Letter>` with source filenames (Tasks 3–4).
- Produces: `Link { row_index: usize, letter_index: usize, confidence: LinkConfidence }`, `LinkConfidence::{Filename, Fuzzy, Manual, NewRow}`; `link_letters(rows, letters) -> Vec<Link>`; `unlinked_letters(...) -> Vec<usize>`; `new_row_from_letter(letter) -> ExportRow` (month = month of tanggal surat / tanggal masuk, no = next number in that month — computed by the caller, who knows the existing rows).

Letter-first: the primary outcome is a NEW row built from the letter. Linking to an existing Excel row is secondary — it only applies when the letter was already recorded (matched by filename / fuzzy Nama Kegiatan). An unmatched letter is never forced onto a wrong row; it stays a new row.

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn um_bbm_links_by_filename_to_mei_row_2() {
      let links = link_letters(&masuk_rows(), &[um_bbm_letter()]);
      assert!(links.iter().any(|l| l.row_index == mei_row_2_index() && l.confidence == LinkConfidence::Filename));
  }
  #[test]
  fn unmatched_letter_becomes_new_row_not_a_wrong_row() {
      let links = link_letters(&masuk_rows(), &[letter_named("Surat Asing 2099.pdf")]);
      assert!(links.iter().all(|l| l.confidence != LinkConfidence::Filename));
      assert!(unlinked_letters(&masuk_rows(), &[letter_named("Surat Asing 2099.pdf")]).len() == 1);
  }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test linking`. Expected: FAIL.
- [ ] **Step 3: Implement `link_letters`**
  First pass: exact match of the letter filename against `Row.file_surat` (trimmed, case-insensitive). Second pass: fuzzy match on `nama_kegiatan` (normalised contains, threshold recorded in code). Anything left is unlinked — the UI offers manual link or "buat baris baru" (month = month of tanggal surat, no = next in that month). Never auto-link on fuzzy alone without showing the confidence in the UI.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test linking`. Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/src/linking.rs crates/surat-core/tests/linking.rs
  git commit -m "feat: link letters to excel rows"
  ```

### Task 5b: Append the new row to the Excel file (write-back)

**Files:**
- Create: `crates/surat-core/src/excel_write.rs`
- Test: `crates/surat-core/tests/excel_write.rs`

**Interfaces:**
- Consumes: `.xlsx` path (existing) or a new path chosen by the user, sheet name, a `NewRow` (`bulan: String, tanggal_masuk_text: String, jenis: String, nama_kegiatan: String, pengirim: String, file_surat: String` — all already user-confirmed in the UI; `tanggal_masuk_text` defaults to the letter's tanggal surat and is editable before saving).
- Produces: `append_row(path, sheet_name, row: &NewRow) -> Result<()>` (existing file); `create_new_register(path, sheet_name, rows: &[NewRow]) -> Result<()>` (new file — creates a workbook with the same register structure as the existing file: title row, header rows 4–5, same columns, default sheet SURAT MASUK); `next_no(rows_in_month: &[Row]) -> u32` (= max No in that month + 1, or 1 for a new month).

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn append_um_bbm_to_copy_of_workbook() {
      let copy = copy_fixture_xlsx(); // never write to the real fixture
      append_row(&copy, "SURAT MASUK", &um_bbm_new_row()).unwrap();
      let s = read_sheet(&copy, "SURAT MASUK").unwrap();
      let found = s.rows.iter().find(|r| r.file_surat == "2. Undangan UM BBM.pdf" && r.pengirim == "Fakultas");
      assert!(found.is_some());
      assert_eq!(found.unwrap().no, Some(2)); // MEI group already has No 1; UM BBM is No 2 — use a fixture copy WITHOUT row 35 for this assert, or assert next_no == 3 on the full fixture; pick one and write it down in the test
  }
  #[test]
  fn write_back_keeps_other_sheets_and_merged_cells() {
      let copy = copy_fixture_xlsx();
      append_row(&copy, "SURAT MASUK", &um_bbm_new_row()).unwrap();
      let names = sheet_names(&copy).unwrap();
      assert_eq!(names.len(), 4);
      let keluar = read_sheet(&copy, "SURAT KELUAR").unwrap();
      assert_eq!(keluar.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 129);
  }
  #[test]
  fn new_file_register_has_same_headers_and_rows() {
      let path = temp_new_xlsx();
      create_new_register(&path, "SURAT MASUK", &[um_bbm_new_row(), second_new_row()]).unwrap();
      let s = read_sheet(&path, "SURAT MASUK").unwrap();
      assert_eq!(s.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 2);
      assert_eq!(s.rows[0].pengirim, "Fakultas");
  }
  #[test]
  fn write_back_creates_backup_first() {
      let copy = copy_fixture_xlsx();
      append_row(&copy, "SURAT MASUK", &um_bbm_new_row()).unwrap();
      assert!(backup_exists_next_to(&copy)); // e.g. `<name>.bak-<timestamp>.xlsx` in the same folder
  }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test excel_write`. Expected: FAIL — `append_row` not defined.
- [ ] **Step 3: Spike first, then implement `append_row` in `crates/surat-core/src/excel_write.rs`**
  Spike (inside this task, before the implementation): `calamine` is read-only, so a write crate is needed. Try `umya-spreadsheet` (load, insert row, save) on a copy of the fixture and record in `docs/spike-verdict.md` whether it preserves the other sheets, the merged month cells, and the existing date/text cells byte-for-byte enough that `read_sheet` still returns identical rows for untouched sheets. If it does not preserve them, stop and report to the user instead of writing a lossy saver. Implementation, once the spike passes: backup the original to `<name>.bak-<timestamp>.xlsx` in the same folder; insert the new row directly after the last data row of its month group (if the month group does not exist yet, append after the last data row and write the month label in column A); set No via `next_no`; write the modified workbook to a temp file in the same folder, then rename it over the original. Never write in place without a backup, never touch a sheet other than the target one.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test excel_write`. Expected: PASS. Open the resulting copy in LibreOffice/Excel once and confirm the new row sits in the right month group.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/src/excel_write.rs crates/surat-core/tests/excel_write.rs docs/spike-verdict.md
  git commit -m "feat: append new row to excel with backup"
  ```

### Task 6: UI shell — sheet picker, row table, correction, export button

**Files:**
- Create/Modify: `src/app.rs`, `src/ui/table.rs`, `src/ui/letter_panel.rs`
- Test: manual checklist in `docs/manual-check-task6.md` (egui UI is verified by running, not unit-tested; list each check with its expected screen result)

**Interfaces:**
- Consumes: `Sheet`, `Vec<Link>`, `Vec<Letter>` (Tasks 2–5).
- Produces: a window with: file pickers (surat PDF/DOCX multi-select, Excel file via `rfd`), a sheet dropdown, a scrollable row table (checkbox per row, all 8 Word columns shown, flagged cells highlighted), an edit panel for the selected row/letter (every extracted field editable, Jenis as dropdown incl. "tidak dikenali"), and an Export button disabled until at least one row is checked and no checked row has an unconfirmed flagged field.

- [ ] **Step 1: Write the failing checklist**
  Create `docs/manual-check-task6.md` with checks: Step 1 — select 3 PDFs at once, all 3 parse and appear; Step 2 — pick the existing Excel → the 3 letters are already rows in the table (no manual linking), and a letter already recorded is flagged duplicate, not doubled; Step 2 with a new file → the app asks for a save location and the created file opens with the same headers and the 3 rows; pick SURAT MASUK → 32 typed rows shown; pick UM BBM PDF → MEI row 2 shows No Surat + 13 Mei 2026 + Kepada "Daftar Terlampir"; validation view — click the Excel row with Nama Kegiatan "Undangan UM BBM" → its PDF opens in the right pane, and Jenis Surat, Nama Kegiatan, Pengirim are yellow in both panes; confirm all three → yellow clears and the row becomes recordable; a row with any yellow field cannot be recorded or exported; check a row with an ambiguous date → its date cell is highlighted and Export stays disabled until confirmed; press "Catat ke Excel" on a copy of the workbook → a `.bak-<timestamp>.xlsx` appears next to it and reopening the file shows the new row in the right month group.
- [ ] **Step 2: Run the checklist to verify it fails**
  Run the app; every check fails (no pickers, no table). Record that.
- [ ] **Step 3: Implement the UI in `src/app.rs` / `src/ui/`**
  Step-based UI, letter-first: Step 1 is the upload-letters panel (multi-select PDFs, each with parsed fields and per-field status); Step 2 is Excel mode (toggle: existing file + sheet dropdown, or new file with a save-location picker). Entering Step 2 auto-fills one new row per parsed letter — no manual linking; duplicates are flagged, not doubled. Below, the existing-rows table; new rows from letters appear at the top of the table marked as new. Validation view (same Step 2 screen): a split view — Excel rows on the left, PDF list + viewer on the right (viewer from Task 6b). Clicking an Excel row opens its paired PDF (filename match first, then fuzzy Nama Kegiatan; no pair → "PDF tidak ditemukan"); clicking a PDF highlights its Excel row. Jenis Surat, Nama Kegiatan, and Pengirim render yellow in both panes until the user confirms each one; a confirm control per field clears its yellow, and a corrected mismatch shows red until fixed. The Catat and Export buttons stay disabled for any row with a yellow field. Keep it plain: top bar with the two pickers + sheet dropdown; centre `egui::ScrollArea` with a table (use `egui_extras::TableBuilder` if it is already a dependency — if not, a scrollable grid of rows is acceptable, say which in the commit); right/below panel edits the selected row. All state lives in `App`; `surat-core` stays UI-free. Text wraps; long ACARA is shown in full, not truncated.
- [ ] **Step 4: Run the checklist to verify it passes**
  Run the app on the ThinkPad and tick every item in `docs/manual-check-task6.md`. Expected: all pass.
- [ ] **Step 5: Commit**
  ```bash
  git add src/app.rs src/ui docs/manual-check-task6.md
  git commit -m "feat: ui shell with sheet picker and row table"
  ```

### Task 6b: In-app PDF viewer (spike-gated)

**Files:**
- Create: `src/ui/pdf_viewer.rs` (or `crates/surat-core/src/pdf_render.rs` if the render code is UI-free — decide in the spike and record it)
- Test: manual checklist in `docs/manual-check-task6b.md` + a render test if the chosen crate supports one

**Interfaces:**
- Consumes: a PDF path + page number.
- Produces: `render_page(path, page: usize, scale: f32) -> Result<egui::TextureHandle>` (or the chosen crate's equivalent) that the validation view in Task 6 displays in the right pane; `pdf_page_count(path) -> Result<usize>`.

- [ ] **Step 1: Write the failing checklist**
  Create `docs/manual-check-task6b.md`: open the UM BBM PDF in the app → page 1 renders legibly (Nomor, Hal, and the `acara` line readable at 100% zoom); next/prev page works; zoom in/out works; the app still starts by double-click with no install step (any helper library ships in the app folder, not installed to the system).
- [ ] **Step 2: Run the checklist to verify it fails**
  Run the app; there is no viewer yet. Record that.
- [ ] **Step 3: Spike, then implement**
  Spike first: try `pdfium-render` with the Pdfium library shipped beside the binary (record binary size and per-OS library filenames in `docs/spike-verdict.md`); if that cannot run portably, try the next candidate and record why the first failed. Do NOT write the viewer until the spike shows a legible page render on the ThinkPad (Linux) with no system install. If no candidate renders acceptably, stop and report to the user with the fallback: an extracted-text view in the right pane (Task 3's parsed text, scrollable) — the user decides whether to accept the fallback or revisit the Tauri choice. Implementation, once the spike passes: render the current page to an `egui` texture, cache the current page only (not the whole document), add page navigation and zoom controls.
- [ ] **Step 4: Run the checklist to verify it passes**
  Follow `docs/manual-check-task6b.md` on the ThinkPad. Expected: all pass.
- [ ] **Step 5: Commit**
  ```bash
  git add src/ui/pdf_viewer.rs docs/manual-check-task6b.md docs/spike-verdict.md
  git commit -m "feat: in-app pdf viewer"
  ```

### Task 7: Word generation — the recap table

**Files:**
- Create: `crates/surat-core/src/word.rs`
- Test: `crates/surat-core/tests/word_gen.rs`

**Interfaces:**
- Consumes: checked `Vec<ExportRow>` (merged Excel row + letter fields + user corrections), where `ExportRow { no, instansi, no_surat, hal, tanggal_masuk, tanggal_kegiatan, acara, kepada, bulan }`.
- Produces: `build_recap_docx(rows: &[ExportRow], out_path: &Path) -> Result<()>` writing a .docx with one table: header row (NO, INSTANSI, NO SURAT, HAL, TANGGAL MASUK, TANGGAL KEGIATAN, ACARA, KEPADA), a merged month-banner row per month group (uppercase Indonesian month), rows numbered from 1 within each month, TANGGAL MASUK as `DD/MM/YYYY`, TANGGAL KEGIATAN as long Indonesian date.

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn word_table_matches_screenshot_structure() {
      let rows = jan_feb_fixture_rows(); // HIMAFO + KKM III + Pelantikan + Opium, exact values from evidence
      build_recap_docx(&rows, &out).unwrap();
      let text = read_docx_text(&out);
      assert!(text.contains("JANUARI") && text.contains("FEBRUARI"));
      // numbering restarts: JANUARI has 1,2 and FEBRUARI has 1,2 in order
      assert_eq!(count_month_banner(&out), 2);
      assert!(text.contains("13.5.8/UN32.1.1/KM/2026") == false); // UM BBM is MEI, not in this fixture
  }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test word_gen`. Expected: FAIL.
- [ ] **Step 3: Implement `build_recap_docx` in `crates/surat-core/src/word.rs`**
  Build with `docx-rs`; month banner is one merged cell across 8 columns (per Task 1 verdict — if `docx-rs` cannot merge, use the verdict's fallback and say so in the commit). Sort selected rows by TANGGAL MASUK, group by its month, number from 1 per group. If the user later supplies the real .docx template, this task's follow-up is to clone its table styles instead of hard-coding them — do not invent font/size values beyond the screenshot; record the assumed values at the top of `word.rs`.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test word_gen`. Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/src/word.rs crates/surat-core/tests/word_gen.rs
  git commit -m "feat: word recap table generation"
  ```

### Task 8: Golden end-to-end + sample-output review

**Files:**
- Create: `docs/golden-output-check.md`
- Test: manual + `crates/surat-core/tests/golden_e2e.rs`

**Interfaces:**
- Consumes: the real PDF + XLSX, the app from Task 6, the generator from Task 7.
- Produces: `output/surat-masuk-2026.docx` generated from the checked JAN/FEB/MEI rows, and a written cell-by-cell comparison against the screenshot in `docs/golden-output-check.md`.

- [ ] **Step 1: Write the failing test**
  ```rust
  #[test]
  fn golden_um_bbm_row_is_mei_no_2() {
      // end-to-end through read_sheet + parse + link + build: MEI group, No 2,
      // INSTANSI "Fakultas", NO SURAT "13.5.8/UN32.1.1/KM/2026", HAL "Undangan",
      // TANGGAL MASUK "13/05/2026", TANGGAL KEGIATAN "13 Mei 2026",
      // ACARA contains "Koordinasi UM BBM", KEPADA "Daftar Terlampir"
  }
  ```
- [ ] **Step 2: Run test to verify it fails**
  Run: `~/.cargo/bin/cargo test -p surat-core --test golden_e2e`. Expected: FAIL.
- [ ] **Step 3: Generate the sample and compare it cell-by-cell with the screenshot**
  Export JAN+FEB rows and the MEI UM BBM row, open the .docx in Word/LibreOffice, and fill `docs/golden-output-check.md`: every cell vs the screenshot (values, month banners, numbering), plus font/size/margins as observed, plus a check that a long ACARA wraps and a 30-row export paginates without clipping text or dropping rows. Any mismatch is a bug filed in that doc, not silently accepted. Show the sample to the user before calling this task done.
- [ ] **Step 4: Run test to verify it passes**
  Run: `~/.cargo/bin/cargo test -p surat-core --test golden_e2e`. Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add crates/surat-core/tests/golden_e2e.rs docs/golden-output-check.md
  git commit -m "test: golden end-to-end for UM BBM row"
  ```

### Task 9: Packaging — single binary the client just runs

**Files:**
- Create: `docs/release.md`, packaging scripts if any (`scripts/package-linux.sh`, `scripts/package-windows.ps1` — only if a script is actually needed; otherwise the doc alone)
- Test: manual checklist in `docs/release.md`

**Interfaces:**
- Consumes: release binary from `cargo build --release`.
- Produces: per-OS distributables: Windows `SuratEntrier.exe` (zip), macOS `SuratEntrier` (zip/dmg only if it needs no install step), Linux `surat-entrier` binary (zip/tar.gz). No installer, no admin rights, no runtime download.

- [ ] **Step 1: Write the failing checklist**
  In `docs/release.md`: on a clean machine/VM per OS (no Rust, no Node), unzip, double-click, app opens; pick the real Excel + PDF; export a .docx; the .docx opens cleanly.
- [ ] **Step 2: Run the checklist to verify it fails**
  No release binary exists yet. Record that.
- [ ] **Step 3: Build release binaries and package them**
  Run: `~/.cargo/bin/cargo build --release` (Linux on the ThinkPad). Windows/macOS binaries must be built on Windows/macOS (or CI) — cross-compiling a GUI app from Linux is out of scope for v1; record the exact build host per OS in `docs/release.md`. `strip` the binaries, zip each with the README, and name them `SuratEntrier-<os>-<arch>.zip`.
- [ ] **Step 4: Run the checklist to verify it passes**
  Follow `docs/release.md` on each OS available. Expected: all pass, no install step on any OS.
- [ ] **Step 5: Commit**
  ```bash
  git add docs/release.md scripts/
  git commit -m "docs: single-binary release packaging"
  ```
