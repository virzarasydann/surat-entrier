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

#[test]
fn generic_row1_header_excel_without_bulan_loads_all_rows_and_reordered_columns() {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let path = std::env::temp_dir().join("surat_entrier_generic_row1.xlsx");
    let sheet_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1">
      <c r="A1" t="inlineStr"><is><t>Tanggal</t></is></c>
      <c r="B1" t="inlineStr"><is><t>Pengirim</t></is></c>
      <c r="C1" t="inlineStr"><is><t>Nama Kegiatan</t></is></c>
      <c r="D1" t="inlineStr"><is><t>Jenis Surat</t></is></c>
      <c r="E1" t="inlineStr"><is><t>File Surat</t></is></c>
    </row>
    <row r="2">
      <c r="A2" t="inlineStr"><is><t>14/06/2026</t></is></c>
      <c r="B2" t="inlineStr"><is><t>BEM UM</t></is></c>
      <c r="C2" t="inlineStr"><is><t>Seminar Nasional 2026</t></is></c>
      <c r="D2" t="inlineStr"><is><t>Undangan</t></is></c>
      <c r="E2" t="inlineStr"><is><t>semnas.pdf</t></is></c>
    </row>
    <row r="3">
      <c r="A3" t="inlineStr"><is><t>2026-06-18</t></is></c>
      <c r="B3" t="inlineStr"><is><t>Rektorat</t></is></c>
      <c r="C3" t="inlineStr"><is><t>Rapat Koordinasi</t></is></c>
      <c r="D3" t="inlineStr"><is><t>Pemberitahuan</t></is></c>
      <c r="E3" t="inlineStr"><is><t>rakor.pdf</t></is></c>
    </row>
  </sheetData>
</worksheet>"#;

    let file = std::fs::File::create(&path).unwrap();
    let mut w = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
        ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="DataSurat" sheetId="1" r:id="rId1"/></sheets></workbook>"#),
        ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#),
        ("xl/worksheets/sheet1.xml", sheet_xml),
    ] {
        w.start_file(name, opts).unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap();

    let s = read_sheet(&path, "DataSurat").unwrap();
    assert_eq!(s.columns, vec!["Tanggal", "Pengirim", "Nama Kegiatan", "Jenis Surat", "File Surat"]);
    assert_eq!(s.rows.len(), 2, "row 2 and row 3 must both load when header is on row 1");
    assert_eq!(s.rows[0].tanggal_masuk_text, "14/06/2026");
    assert_eq!(s.rows[0].pengirim, "BEM UM");
    assert_eq!(s.rows[0].nama_kegiatan, "Seminar Nasional 2026");
    assert_eq!(s.rows[0].jenis, "Undangan");
    assert_eq!(s.rows[0].file_surat, "semnas.pdf");
    assert_eq!(s.rows[1].tanggal_masuk_text, "2026-06-18");
    assert_eq!(s.rows[1].pengirim, "Rektorat");

    let _ = std::fs::remove_file(&path);
}
