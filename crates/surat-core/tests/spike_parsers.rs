use std::io::{Cursor, Read};
use std::path::PathBuf;

use calamine::{open_workbook_auto, Data, Reader};
use docx_rs::{Docx, Paragraph, Run, Table, TableCell, TableRow};
use zip::ZipArchive;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn pdf_um_bbm_extracts_nomor_hal_acara() {
    let pdf_path = fixture("Undangan_UM_BBM.pdf");
    let text = pdf_extract::extract_text(&pdf_path).expect("pdf-extract failed");

    assert!(
        text.contains("13.5.8/UN32.1.1/KM/2026"),
        "expected Nomor 13.5.8/UN32.1.1/KM/2026"
    );
    assert!(
        text.contains("Hal : Undangan UM BBM"),
        "expected Hal line preserved intact"
    );
    assert!(
        text.contains("Koordinasi UM BBM"),
        "expected acara containing Koordinasi UM BBM"
    );
    assert!(
        text.contains("Yth. Daftar Terlampir"),
        "expected Yth. Daftar Terlampir"
    );
}

#[test]
fn excel_masuk_row8_tanggal_displays_05_02_2026() {
    let xlsx_path = fixture("Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx");
    let mut wb = open_workbook_auto(&xlsx_path).expect("open xlsx failed");
    let range = wb
        .worksheet_range("SURAT MASUK")
        .expect("SURAT MASUK missing");

    // 1-based Excel row 8 -> 0-based index 7, column B -> index 1.
    let cell = range.get_value((7, 1)).expect("cell B8 missing");
    let Data::DateTime(dt) = cell else {
        panic!("expected DateTime in B8, got {cell:?}");
    };
    let naive = dt.as_datetime().expect("valid excel date").date();
    // Raw serial 46144 is 2026-05-02, styled with custom numFmt `mm/dd/yyyy`, so Excel displays 05/02/2026.
    assert_eq!(naive.to_string(), "2026-05-02");

    let file = std::fs::File::open(&xlsx_path).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let mut styles_xml = String::new();
    zip.by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles_xml)
        .unwrap();
    assert!(styles_xml.contains("mm/dd/yyyy"));

    let displayed = naive.format("%m/%d/%Y").to_string();
    assert_eq!(displayed, "05/02/2026");
}

#[test]
fn docx_rs_can_merge_month_banner_cells() {
    let table = Table::new(vec![TableRow::new(vec![TableCell::new()
        .grid_span(8)
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("JANUARI").bold()))])]);

    let mut buf = Cursor::new(Vec::new());
    Docx::new()
        .add_table(table)
        .build()
        .pack(&mut buf)
        .expect("pack docx failed");

    let mut zip = ZipArchive::new(Cursor::new(buf.into_inner())).expect("unzip docx failed");
    let mut doc_xml = String::new();
    zip.by_name("word/document.xml")
        .expect("word/document.xml missing")
        .read_to_string(&mut doc_xml)
        .unwrap();

    assert!(
        doc_xml.contains(r#"<w:gridSpan w:val="8""#),
        "expected gridSpan=8 in word/document.xml"
    );
}
