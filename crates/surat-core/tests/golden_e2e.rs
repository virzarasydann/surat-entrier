use std::path::PathBuf;

use surat_core::docx_read::extract_docx_text;
use surat_core::excel::read_sheet;
use surat_core::letter::parse_letter_file;
use surat_core::pipeline::build_export_rows;
use surat_core::word::build_recap_docx;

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

fn workspace_output_docx() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("output")
        .join("surat-masuk-2026.docx")
}

#[test]
fn golden_um_bbm_row_is_mei_no_2() {
    let sheet = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    let letter = parse_letter_file(&fixture_pdf()).unwrap();

    // Select JAN (0..=1), FEB (2..=14), and MEI rows 1 & 2 (indices 28, 29).
    let mut selected: Vec<usize> = (0..=14).collect();
    selected.push(28); // MEI No 1 (SEMNAS, 01/05/2026)
    selected.push(29); // MEI No 2 (UM BBM, 13/05/2026)

    let export_rows = build_export_rows(&sheet.rows, &[letter], &selected);
    let out = workspace_output_docx();
    build_recap_docx(&export_rows, &out).unwrap();

    let text = extract_docx_text(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();

    let jan_pos = lines.iter().position(|l| *l == "JANUARI").expect("JANUARI banner missing");
    let feb_pos = lines.iter().position(|l| *l == "FEBRUARI").expect("FEBRUARI banner missing");
    let mei_pos = lines.iter().position(|l| *l == "MEI").expect("MEI banner missing");
    assert!(jan_pos < feb_pos && feb_pos < mei_pos);

    // JANUARI: HIMAFO (1) + KKM III (2, despite Excel Bulan="FEB")
    assert!(lines[jan_pos + 1].starts_with("1 HIMAFO "));
    assert!(lines[jan_pos + 1].contains("24/01/2026"));
    assert!(lines[jan_pos + 2].starts_with("2 KKM III "));
    assert!(lines[jan_pos + 2].contains("29/01/2026"));

    // FEBRUARI: Pelantikan (1, 05/02/2026), Opium (2, 06/02/2026), Open House (3, 10/02/2026)
    assert!(lines[feb_pos + 1].starts_with("1 FIP "));
    assert!(lines[feb_pos + 1].contains("05/02/2026"));
    assert!(lines[feb_pos + 2].starts_with("2 Opium "));
    assert!(lines[feb_pos + 2].contains("06/02/2026"));
    assert!(lines[feb_pos + 3].starts_with("3 HMD PKH FIP "));
    assert!(lines[feb_pos + 3].contains("10/02/2026"));

    // MEI No 2: UM BBM with full PDF fields
    let mei_no_2 = lines[mei_pos + 2];
    assert!(mei_no_2.starts_with("2 Fakultas "), "got: {mei_no_2}");
    assert!(mei_no_2.contains("13.5.8/UN32.1.1/KM/2026"));
    assert!(mei_no_2.contains("Undangan"));
    assert!(mei_no_2.contains("13/05/2026"));
    assert!(mei_no_2.contains("13 Mei 2026"));
    assert!(mei_no_2.contains("Koordinasi UM BBM untuk ORMAWA angkatan 2024"));
    assert!(mei_no_2.contains("Daftar Terlampir"));
}

#[test]
fn golden_all_32_rows_export_with_five_month_banners() {
    let sheet = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    let letter = parse_letter_file(&fixture_pdf()).unwrap();
    let all_indices: Vec<usize> = (0..sheet.rows.len()).collect();

    let export_rows = build_export_rows(&sheet.rows, &[letter], &all_indices);
    assert_eq!(export_rows.len(), 32);

    let out = workspace_output_docx()
        .parent()
        .unwrap()
        .join("surat-masuk-2026-all32.docx");
    build_recap_docx(&export_rows, &out).unwrap();
    let text = extract_docx_text(&out).unwrap();

    for month in ["JANUARI", "FEBRUARI", "MARET", "APRIL", "MEI"] {
        assert!(text.lines().any(|l| l == month), "missing banner {month}");
    }
    assert!(text.contains("13.5.8/UN32.1.1/KM/2026"));
}
