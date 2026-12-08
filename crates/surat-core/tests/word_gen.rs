use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use surat_core::docx_read::extract_docx_text;
use surat_core::model::ExportRow;
use surat_core::word::build_recap_docx;
use zip::ZipArchive;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_out_docx(tag: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join("surat_entrier_word_gen");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(format!("{tag}_{}_{id}.docx", std::process::id()))
}

fn read_document_xml(path: &Path) -> String {
    let file = File::open(path).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn count_month_banner(path: &Path) -> usize {
    let xml = read_document_xml(path);
    xml.matches(r#"<w:gridSpan w:val="8""#).count()
}

fn jan_feb_fixture_rows() -> Vec<ExportRow> {
    // Deliberately pass out-of-order and give KKM III Excel's stale "FEB" bulan label
    // to prove grouping follows TANGGAL MASUK (29/01/2026 -> JANUARI), not Excel Bulan.
    vec![
        ExportRow {
            no: Some(2),
            instansi: "Opium".into(),
            no_surat: "02/OPIUM/II/2026".into(),
            hal: "Undangan".into(),
            tanggal_masuk: "06/02/2026".into(),
            tanggal_kegiatan: "6 Februari 2026".into(),
            acara: "Rapat Kerja OPIUM FIP Periode 2026".into(),
            kepada: "Ketua HMD TEP".into(),
            bulan: "FEB".into(),
        },
        ExportRow {
            no: Some(1),
            instansi: "HIMAFO".into(),
            no_surat: "01/HIMAFO/I/2026".into(),
            hal: "Undangan".into(),
            tanggal_masuk: "24/01/2026".into(),
            tanggal_kegiatan: "29 Januari s.d 1 Februari 2026".into(),
            acara: "Pameran Pascadiklat Himafo 42".into(),
            kepada: "Ketua HMD TEP".into(),
            bulan: "JAN".into(),
        },
        ExportRow {
            no: Some(1),
            instansi: "FIP".into(),
            no_surat: "01/FIP/II/2026".into(),
            hal: "Undangan".into(),
            tanggal_masuk: "05/02/2026".into(),
            tanggal_kegiatan: "5 Februari 2026".into(),
            acara: "Pelantikan dan Serah Terima Jabatan Pengurus Organisasi Mahasiswa Fakultas Ilmu Pendidikan Periode 2026".into(),
            kepada: "Daftar Terlampir".into(),
            bulan: "FEB".into(),
        },
        ExportRow {
            no: Some(2),
            instansi: "KKM III".into(),
            no_surat: "02/KKM/I/2026".into(),
            hal: "Undangan".into(),
            tanggal_masuk: "29/01/2026".into(),
            tanggal_kegiatan: "30 Januari 2026".into(),
            acara: "Rapat Kerja KKM III Periode 2026".into(),
            kepada: "Ketua HMD TEP".into(),
            bulan: "FEB".into(),
        },
    ]
}

#[test]
fn word_table_matches_screenshot_structure() {
    let out = temp_out_docx("jan_feb");
    let rows = jan_feb_fixture_rows();
    build_recap_docx(&rows, &out).unwrap();

    let text = extract_docx_text(&out).unwrap();
    assert!(text.contains("NO INSTANSI NO SURAT HAL TANGGAL MASUK TANGGAL KEGIATAN ACARA KEPADA"));
    assert!(text.contains("JANUARI"));
    assert!(text.contains("FEBRUARI"));
    assert_eq!(count_month_banner(&out), 2);
    assert!(!text.contains("13.5.8/UN32.1.1/KM/2026"));

    // Verify chronological order and per-month restarting numbering:
    // JANUARI -> 1 HIMAFO, 2 KKM III; FEBRUARI -> 1 FIP, 2 Opium.
    let lines: Vec<&str> = text.lines().collect();
    let jan_pos = lines.iter().position(|l| *l == "JANUARI").unwrap();
    let feb_pos = lines.iter().position(|l| *l == "FEBRUARI").unwrap();
    assert!(jan_pos < feb_pos);
    assert!(lines[jan_pos + 1].starts_with("1 HIMAFO "));
    assert!(lines[jan_pos + 2].starts_with("2 KKM III "));
    assert!(lines[feb_pos + 1].starts_with("1 FIP "));
    assert!(lines[feb_pos + 2].starts_with("2 Opium "));

    let _ = std::fs::remove_file(&out);
}

#[test]
fn word_table_handles_100_plus_rows_and_long_acara_without_dropping_rows() {
    let out = temp_out_docx("many_rows");
    let long_acara = "Koordinasi Pelaksanaan Program Kerja Tahunan dan Evaluasi Kegiatan Kemahasiswaan Himpunan Mahasiswa Departemen Teknologi Pendidikan Fakultas Ilmu Pendidikan Universitas Negeri Malang Tahun 2026 Bersama Seluruh Perwakilan Organisasi Mahasiswa Tingkat Fakultas dan Universitas";
    let mut rows = Vec::new();
    for i in 1..=105u32 {
        let month = ((i - 1) / 35) + 1; // months 1, 2, 3 (35 rows each)
        let idx_in_month = (i - 1) % 35;
        let day = (idx_in_month * 27 / 34) + 1; // monotonic 1..=28 within each month
        rows.push(ExportRow {
            no: Some(i),
            instansi: format!("Instansi {i}"),
            no_surat: format!("{i:03}/UN32.1.1/KM/2026"),
            hal: "Undangan".into(),
            tanggal_masuk: format!("{day:02}/{month:02}/2026"),
            tanggal_kegiatan: format!("{day} Bulan {month} 2026"),
            acara: format!("Acara #{i}: {long_acara}"),
            kepada: "Ketua HMD TEP".into(),
            bulan: String::new(),
        });
    }

    build_recap_docx(&rows, &out).unwrap();
    let text = extract_docx_text(&out).unwrap();
    assert_eq!(count_month_banner(&out), 3);
    assert!(text.contains("Acara #1: Koordinasi Pelaksanaan"));
    assert!(text.contains("Acara #105: Koordinasi Pelaksanaan"));
    assert!(text.contains(long_acara));
    // Verify 35th row in MARET is numbered 35 (not 105).
    let lines: Vec<&str> = text.lines().collect();
    let mar_pos = lines.iter().position(|l| *l == "MARET").unwrap();
    assert!(lines[mar_pos + 35].starts_with("35 Instansi 105 "));

    let _ = std::fs::remove_file(&out);
}

#[test]
fn word_preserves_multiline_acara_without_concatenating_words() {
    let out = temp_out_docx("multiline_acara");
    let rows = vec![ExportRow {
        no: Some(1),
        instansi: "Fakultas".into(),
        no_surat: "01/FIP/V/2026".into(),
        hal: "Undangan".into(),
        tanggal_masuk: "2026-05-14".into(),
        tanggal_kegiatan: "15 Mei 2026".into(),
        acara: "Rapat Koordinasi\nOrmawa Angkatan 2024".into(),
        kepada: "Ketua HMD TEP".into(),
        bulan: String::new(),
    }];
    build_recap_docx(&rows, &out).unwrap();
    let text = extract_docx_text(&out).unwrap();
    assert!(
        !text.contains("KoordinasiOrmawa"),
        "multiline Acara must not glue words together: {text}"
    );
    assert!(text.contains("Rapat Koordinasi"));
    assert!(text.contains("Ormawa Angkatan 2024"));
    assert!(text.contains("MEI"), "ISO date 2026-05-14 must group under MEI");
    assert!(text.contains("14/05/2026"));

    let _ = std::fs::remove_file(&out);
}
