# Manual Check: Task 6 (UI Shell, Validation View, Record & Export)

Design Read: Offline desktop letter-reconciliation utility for HMD TEP FIP UM 2026 administrative staff, in a warm paper-and-ink register ledger style (light default + working light/dark toggle), dial ENERGY 1 / RHYTHM 1 / MOTION 1.

Baseline (Step 2, before Task 6 implementation): app opened blank window titled `SuratEntrier`; all items failed before implementation.

Verification Date: 2026-12-08 (live app run on ThinkPad `:0.0`, screenshots captured in `output/ui-screenshots/`, plus unit tests in `src/state.rs`).

## Checklist

- [x] **Step 1 (Batch upload letters):** Verified via `WorkspaceState::upload_letters` + live capture `01-step1-letters-light.png`: extracts Nomor, Hal, Jenis, Tanggal Masuk, Tanggal Kegiatan, Kepada, Acara with per-field `OK` / `Belum ditemukan` / `Tidak dikenali` badges; empty-text/scanned PDF emits red warning banner and leaves fields empty.
- [x] **Step 1 (Field editing):** All extracted fields editable in `src/ui/letter_panel.rs`; Jenis Surat uses `ComboBox` with all 15 vocabulary entries + explicit `"Tidak dikenali (pilih manual)"`.
- [x] **Step 2 (Existing Excel):** Verified via `uploaded_um_bbm_links_without_doubling_and_auto_opens_on_row_click` + `02-step2-validation-light.png`: loads `SURAT MASUK` (32 rows), links `Undangan_UM_BBM.pdf` to MEI row 2 marked `[Duplikat]` without doubling, auto-fills `NO SURAT`, `TANGGAL KEGIATAN`, `ACARA`, `KEPADA`; unlinked letters appear at the top marked `[Baru]`.
- [x] **Step 2 (New Excel file):** Verified via `new_file_mode_creates_register_after_validation` and UI toggle `"File Excel Baru"` with save picker + sheet name field.
- [x] **Step 2 (Split validation view):** Verified via `02-step2-validation-light.png`, `03-step2-validated-dark.png`, `04-step2-pdf-missing-light.png`: clicking UM BBM opens paired PDF on right and scrolls row into view; clicking unpaired `HIMAFO` shows `"PDF tidak ditemukan"` (never wrong PDF); clicking PDF highlights paired Excel row.
- [x] **Yellow / Red / OK validation gating:** Verified via `yellow_red_and_ambiguous_date_block_export_until_confirmed` + `02`/`03` screenshots: `Jenis Surat`, `Nama Kegiatan`, `Pengirim` start yellow `[Belum valid]` in both panes; confirming turns green `[OK]`; marking `"Tidak cocok"` flags red `[Perlu koreksi]`; any yellow/red blocks both `Catat ke Excel` and `Export Word`.
- [x] **Ambiguous date gating:** Verified via `02`/`04` (`05/02/2026 [Ambigu]`, `01/05/2026 [Ambigu]`) and unit test: ambiguous Excel date blocks export until `"Konfirmasi Tanggal Masuk"` is pressed.
- [x] **Catat ke Excel (write-back):** Wired directly to `surat_core::excel_write::append_row` (backup + atomic rename) and `create_new_register`, disabled until confirmed.
- [x] **Export Word:** Wired directly to `surat_core::word::build_recap_docx`, enabled only when >= 1 checked row and zero unconfirmed yellow/red/ambiguous fields (`02` disabled vs `03` enabled).
- [x] **Theme toggle & accessibility:** Both Light (`01`, `02`, `04`) and Dark (`03`) verified visually and mathematically >= 4.5:1 text / >= 3.0:1 borders; long `ACARA` wraps cleanly; empty/loading/error states visible; keyboard navigation (`Tab`, `Up`/`Down`, `Escape`) wired.
