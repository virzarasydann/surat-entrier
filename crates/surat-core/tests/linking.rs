use std::path::PathBuf;

use surat_core::excel::read_sheet;
use surat_core::letter::parse_letter_file;
use surat_core::linking::{
    excel_new_row_from_letter, link_letters, new_row_from_letter, unlinked_letters,
};
use surat_core::model::{Jenis, Letter, LinkConfidence, Row};

fn fixture_xlsx() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx")
}

fn fixture_pdf() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("Undangan_UM_BBM.pdf")
}

fn masuk_rows() -> Vec<Row> {
    read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap().rows
}

fn mei_row_2_index(rows: &[Row]) -> usize {
    rows.iter()
        .position(|r| r.file_surat == "2. Undangan UM BBM.pdf")
        .expect("MEI row 2 missing")
}

fn letter_named(name: &str) -> Letter {
    Letter {
        source_filename: Some(name.to_string()),
        nomor: None,
        hal: None,
        jenis: Jenis::Unknown(String::new()),
        tanggal_surat: None,
        tanggal_kegiatan: None,
        acara: None,
        kepada: None,
    }
}

#[test]
fn um_bbm_links_by_filename_to_mei_row_2() {
    let rows = masuk_rows();
    let idx = mei_row_2_index(&rows);

    // Exact filename match ("2. Undangan UM BBM.pdf")
    let mut exact_letter = parse_letter_file(&fixture_pdf()).unwrap();
    exact_letter.source_filename = Some("2. Undangan UM BBM.pdf".to_string());
    let links = link_letters(&rows, &[exact_letter]);
    assert!(links
        .iter()
        .any(|l| l.row_index == idx && l.confidence == LinkConfidence::Filename));

    // Real source file ("Undangan_UM_BBM.pdf") without numeric prefix also matches Filename
    let raw_letter = parse_letter_file(&fixture_pdf()).unwrap();
    let links2 = link_letters(&rows, &[raw_letter]);
    assert!(links2
        .iter()
        .any(|l| l.row_index == idx && l.confidence == LinkConfidence::Filename));
}

#[test]
fn unmatched_letter_becomes_new_row_not_a_wrong_row() {
    let rows = masuk_rows();
    let foreign = letter_named("Surat Asing 2099.pdf");
    let links = link_letters(&rows, std::slice::from_ref(&foreign));
    assert!(links.is_empty());
    assert_eq!(unlinked_letters(&rows, &[foreign]), vec![0]);
}

#[test]
fn fuzzy_match_links_by_nama_kegiatan_when_filename_differs() {
    let rows = masuk_rows();
    let letter = Letter {
        source_filename: Some("scan_rapat_kerja_opium.pdf".to_string()),
        nomor: Some("02/OPIUM/II/2026".to_string()),
        hal: Some("Rapat Kerja OPIUM FIP Periode 2026".to_string()),
        jenis: Jenis::Known("Undangan".to_string()),
        tanggal_surat: Some("6 Februari 2026".to_string()),
        tanggal_kegiatan: Some("6 Februari 2026".to_string()),
        acara: Some("Rapat Kerja OPIUM FIP Periode 2026".to_string()),
        kepada: Some("Ketua HMD TEP".to_string()),
    };
    let opium_idx = rows
        .iter()
        .position(|r| r.pengirim == "Opium" && r.nama_kegiatan.contains("Rapat Kerja"))
        .unwrap();

    let links = link_letters(&rows, &[letter]);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].row_index, opium_idx);
    assert_eq!(links[0].confidence, LinkConfidence::Fuzzy);
}

#[test]
fn new_row_from_letter_builds_export_and_excel_rows() {
    let letter = parse_letter_file(&fixture_pdf()).unwrap();
    let export = new_row_from_letter(&letter);
    assert_eq!(export.no_surat, "13.5.8/UN32.1.1/KM/2026");
    assert_eq!(export.hal, "Undangan");
    assert_eq!(export.tanggal_masuk, "13/05/2026");
    assert_eq!(export.tanggal_kegiatan, "13 Mei 2026");
    assert!(export.acara.contains("Koordinasi UM BBM"));
    assert_eq!(export.kepada, "Daftar Terlampir");
    assert_eq!(export.bulan, "MEI");

    let excel_row = excel_new_row_from_letter(&letter, "Fakultas");
    assert_eq!(excel_row.bulan, "MEI");
    assert_eq!(excel_row.tanggal_masuk_text, "13/05/2026");
    assert_eq!(excel_row.jenis, "Undangan");
    assert_eq!(excel_row.nama_kegiatan, "Undangan UM BBM");
    assert_eq!(excel_row.pengirim, "Fakultas");
    assert_eq!(excel_row.file_surat, "Undangan_UM_BBM.pdf");
}
