use std::fs::File;
use std::path::PathBuf;

use docx_rs::{Docx, Paragraph, Run, Table, TableCell, TableRow};
use surat_core::docx_read::{extract_docx_text, parse_docx_letter};
use surat_core::model::Jenis;

fn temp_docx_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("surat_entrier_test_docx");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn kv_row(k: &str, v: &str) -> TableRow {
    TableRow::new(vec![
        TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(k))),
        TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(":"))),
        TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(v))),
    ])
}

#[test]
fn docx_letter_parses_like_pdf() {
    // Note: no real HMD sample .docx has been supplied yet; this exercises both
    // plain paragraphs and 3-column OOXML key/value tables common in UM/HMD letters.
    let path = temp_docx_path("sample_hmd_letter.docx");
    let header_tbl = Table::new(vec![
        kv_row("Nomor", "13.5.8/UN32.1.1/KM/2026 13 Mei 2026"),
        kv_row("Hal", "Surat Izin Kegiatan First Gathering ACE"),
    ]);
    let detail_tbl = Table::new(vec![
        kv_row("hari, tanggal", "Rabu, 13 Mei 2026"),
        kv_row("acara", "First Gathering ACE & Koordinasi HMD TEP 2026"),
    ]);

    let file = File::create(&path).unwrap();
    Docx::new()
        .add_table(header_tbl)
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("Yth. Dekan FIP UM")))
        .add_table(detail_tbl)
        .build()
        .pack(file)
        .unwrap();

    let l = parse_docx_letter(&path).unwrap();
    assert_eq!(l.source_filename.as_deref(), Some("sample_hmd_letter.docx"));
    assert_eq!(l.nomor.as_deref(), Some("13.5.8/UN32.1.1/KM/2026"));
    assert_eq!(l.tanggal_surat.as_deref(), Some("13 Mei 2026"));
    assert_eq!(
        l.hal.as_deref(),
        Some("Surat Izin Kegiatan First Gathering ACE")
    );
    assert_eq!(l.jenis, Jenis::Known("Surat Izin Kegiatan".into()));
    assert_eq!(l.tanggal_kegiatan.as_deref(), Some("13 Mei 2026"));
    assert_eq!(
        l.acara.as_deref(),
        Some("First Gathering ACE & Koordinasi HMD TEP 2026")
    );
    assert_eq!(l.kepada.as_deref(), Some("Dekan FIP UM"));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn docx_with_no_hal_leaves_jenis_unknown() {
    let path = temp_docx_path("Undangan_No_Hal.docx");
    let file = File::create(&path).unwrap();
    Docx::new()
        .add_paragraph(
            Paragraph::new().add_run(Run::new().add_text("Nomor : 05/HMD-TEP/II/2026")),
        )
        .add_paragraph(
            Paragraph::new().add_run(Run::new().add_text("Yth. Ketua Departemen TEP")),
        )
        .add_paragraph(
            Paragraph::new().add_run(Run::new().add_text("Dengan hormat, kami informasikan rapat.")),
        )
        .build()
        .pack(file)
        .unwrap();

    let l = parse_docx_letter(&path).unwrap();
    assert_eq!(l.nomor.as_deref(), Some("05/HMD-TEP/II/2026"));
    assert!(l.hal.is_none());
    assert!(matches!(l.jenis, Jenis::Unknown(_)));
    assert!(l.acara.is_none(), "must not pull acara from wrong paragraph");
    assert!(
        l.tanggal_kegiatan.is_none(),
        "must not invent tanggal_kegiatan"
    );

    let text = extract_docx_text(&path).unwrap();
    assert!(text.contains("05/HMD-TEP/II/2026"));

    let _ = std::fs::remove_file(&path);
}
