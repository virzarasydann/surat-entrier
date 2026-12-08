# Manual Check: Task 6b (In-App PDF Viewer)

Renderer chosen by spike (`docs/spike-verdict.md`): `hayro 0.10` (100% pure Rust, UI-free in `crates/surat-core/src/pdf_render.rs`, zero external `.so`/`.dll` helper files).

Baseline (Step 2, before Task 6b implementation): no PDF viewer existed in `src/app.rs`; all items failed before implementation.

Verification Date: 2026-12-08 (live app screenshots `output/ui-screenshots/01..03` + `crates/surat-core/tests/pdf_render.rs`).

## Checklist

- [x] **Legible page 1 render:** Verified visually in `01-step1-letters-light.png`, `02-step2-validation-light.png`, and `03-step2-validated-dark.png`: UM logo, Kop Surat, `Nomor : 13.5.8/UN32.1.1/KM/2026`, `13 Mei 2026`, `Hal : Undangan UM BBM`, `Yth. Daftar Terlampir`, `hari, tanggal`, and `acara` render sharply fit-to-width inside the right pane.
- [x] **Page navigation:** `Sebelumnya` / `Berikutnya` buttons and `Hal 1/2` indicator wired to `pdf_page_count` (verified 2 pages on UM BBM); boundary buttons disable accurately (`Sebelumnya` disabled on page 1).
- [x] **Zoom controls:** `-`, `Pas Lebar` (fit-to-width reset), and `+` controls re-render cleanly; `PdfViewerState` caches only the single currently visible `CachedPage` texture.
- [x] **Text view toggle (accessibility & copy):** `Halaman PDF` / `Teks Ekstraksi` toggle displays full selectable extracted text (and explicit warning if scanned/empty).
- [x] **Zero-install startup:** `surat_entrier` launches and renders PDFs as a standalone binary with zero system PDF libraries or sidecar `.so`/`.dll` files.
