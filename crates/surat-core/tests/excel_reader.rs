use std::path::PathBuf;

use surat_core::excel::{read_sheet, sheet_names};

fn fixture_xlsx() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx")
}

#[test]
fn masuk_sheet_has_32_typed_rows_and_4_sheets() {
    let names = sheet_names(&fixture_xlsx()).unwrap();
    assert_eq!(
        names,
        vec![
            "HALAMAN UTAMA",
            "SURAT MASUK",
            "SURAT KELUAR",
            "REKAP NOTULENSI"
        ]
    );
    let s = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    assert_eq!(s.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 32);
    assert_eq!(s.rows[0].pengirim, "HIMAFO");
}

#[test]
fn row8_date_is_flagged_ambiguous_not_swapped() {
    let s = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    let r = &s.rows[2]; // Pelantikan, stored 2026-05-02
    assert_eq!(r.tanggal_masuk_text, "05/02/2026");
    assert!(r.tanggal_ambiguous);
}

#[test]
fn text_dates_are_not_ambiguous_and_mmdd_dates_stay_unswapped() {
    let s = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    // Row 6 (index 0): text "24/01/2026"
    assert_eq!(s.rows[0].tanggal_masuk_text, "24/01/2026");
    assert!(!s.rows[0].tanggal_ambiguous);

    // Row 9 (index 3): Opium, stored 2026-06-02 with mm/dd/yyyy -> "06/02/2026"
    assert_eq!(s.rows[3].tanggal_masuk_text, "06/02/2026");
    assert!(s.rows[3].tanggal_ambiguous);

    // Row 10 (index 4): Open House, stored 2026-10-02 -> "10/02/2026"
    assert_eq!(s.rows[4].tanggal_masuk_text, "10/02/2026");
    assert!(s.rows[4].tanggal_ambiguous);

    // Row 35 (index 29): UM BBM, text "13/05/2026"
    let um_bbm = s
        .rows
        .iter()
        .find(|r| r.file_surat == "2. Undangan UM BBM.pdf")
        .expect("UM BBM row missing");
    assert_eq!(um_bbm.tanggal_masuk_text, "13/05/2026");
    assert!(!um_bbm.tanggal_ambiguous);
    assert_eq!(um_bbm.no, Some(2));
    assert_eq!(um_bbm.pengirim, "Fakultas");
}

#[test]
fn incomplete_rows_load_and_empty_month_only_rows_are_skipped() {
    let s = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    // Rows 6..=37 are 32 rows; rows 38+ (including JULY/AUGUST/etc. month-only labels) must be skipped.
    assert_eq!(s.rows.len(), 32);
    // Row 37 (last typed row): only tanggal + no + jenis, empty nama_kegiatan/pengirim/file_surat
    let last = s.rows.last().unwrap();
    assert_eq!(last.tanggal_masuk_text, "21/05/2026");
    assert_eq!(last.no, Some(4));
    assert_eq!(last.jenis, "Undangan");
    assert!(last.nama_kegiatan.is_empty());
    assert!(last.pengirim.is_empty());
    assert!(last.file_surat.is_empty());
}

#[test]
fn keluar_sheet_loads_129_typed_rows_and_preserves_anomalies() {
    let s = read_sheet(&fixture_xlsx(), "SURAT KELUAR").unwrap();
    assert_eq!(s.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 129);
    assert!(
        s.rows.iter().any(|r| r.tanggal_masuk_text == "26/02/2006"),
        "typo year 26/02/2006 must be preserved verbatim"
    );
    assert!(
        s.rows
            .iter()
            .any(|r| r.jenis == "Permohononan Peminjaman Lapangan"),
        "original spelling Permohononan must be preserved verbatim"
    );
}

#[test]
fn all_four_sheets_read_without_error() {
    for name in sheet_names(&fixture_xlsx()).unwrap() {
        let s = read_sheet(&fixture_xlsx(), &name).unwrap();
        assert_eq!(s.name, name);
    }
}
