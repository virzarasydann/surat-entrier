use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use surat_core::excel::{read_sheet, sheet_names};
use surat_core::excel_write::{append_row, create_new_register, next_no};
use surat_core::model::NewRow;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn fixture_xlsx() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx")
}

fn temp_test_dir(tag: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir()
        .join("surat_entrier_excel_write")
        .join(format!("{tag}_{}_{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_fixture_xlsx(tag: &str) -> PathBuf {
    let dir = temp_test_dir(tag);
    let dst = dir.join("register_copy.xlsx");
    std::fs::copy(fixture_xlsx(), &dst).unwrap();
    dst
}

fn um_bbm_new_row() -> NewRow {
    NewRow {
        bulan: "MEI".to_string(),
        tanggal_masuk_text: "22/05/2026".to_string(),
        jenis: "Undangan".to_string(),
        nama_kegiatan: "Koordinasi Tambahan UM BBM".to_string(),
        pengirim: "Fakultas".to_string(),
        file_surat: "5. Koordinasi Tambahan UM BBM.pdf".to_string(),
    }
}

fn second_new_row() -> NewRow {
    NewRow {
        bulan: "MEI".to_string(),
        tanggal_masuk_text: "25/05/2026".to_string(),
        jenis: "Pemberitahuan".to_string(),
        nama_kegiatan: "Pemberitahuan Jadwal UAS".to_string(),
        pengirim: "Departemen TEP".to_string(),
        file_surat: "6. Pemberitahuan Jadwal UAS.pdf".to_string(),
    }
}

fn backup_exists_next_to(path: &Path) -> bool {
    let parent = path.parent().unwrap();
    let stem = path.file_stem().unwrap().to_string_lossy();
    let prefix = format!("{stem}.bak-");
    std::fs::read_dir(parent)
        .unwrap()
        .flatten()
        .any(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with(&prefix) && name.ends_with(".xlsx")
        })
}

#[test]
fn append_um_bbm_to_copy_of_workbook() {
    // On the full fixture, MEI already has rows 34..=37 with No 1, 2, 3, 4,
    // so appending a new MEI row must receive next_no == 5.
    let copy = copy_fixture_xlsx("append_mei");
    let row = um_bbm_new_row();
    append_row(&copy, "SURAT MASUK", &row).unwrap();

    let s = read_sheet(&copy, "SURAT MASUK").unwrap();
    let found = s
        .rows
        .iter()
        .find(|r| r.file_surat == row.file_surat && r.pengirim == "Fakultas")
        .expect("appended row not found after reloading workbook");
    assert_eq!(found.no, Some(5));
    assert_eq!(found.tanggal_masuk_text, "22/05/2026");
    assert_eq!(found.jenis, "Undangan");
    assert_eq!(found.nama_kegiatan, "Koordinasi Tambahan UM BBM");

    // Existing row 8 date trap must remain intact (05/02/2026, ambiguous).
    assert_eq!(s.rows[2].tanggal_masuk_text, "05/02/2026");
    assert!(s.rows[2].tanggal_ambiguous);
}

#[test]
fn write_back_keeps_other_sheets_and_merged_cells() {
    let orig_keluar = read_sheet(&fixture_xlsx(), "SURAT KELUAR").unwrap();
    let copy = copy_fixture_xlsx("preserve_sheets");
    append_row(&copy, "SURAT MASUK", &um_bbm_new_row()).unwrap();

    let names = sheet_names(&copy).unwrap();
    assert_eq!(
        names,
        vec![
            "HALAMAN UTAMA",
            "SURAT MASUK",
            "SURAT KELUAR",
            "REKAP NOTULENSI"
        ]
    );

    let after_keluar = read_sheet(&copy, "SURAT KELUAR").unwrap();
    assert_eq!(
        after_keluar
            .rows
            .iter()
            .filter(|r| !r.jenis.is_empty())
            .count(),
        129
    );
    assert_eq!(
        after_keluar.rows, orig_keluar.rows,
        "untouched SURAT KELUAR rows must remain identical after write-back"
    );

    // Verify merged month cells in SURAT MASUK XML are still present.
    let file = std::fs::File::open(&copy).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let mut sheet2_xml = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("xl/worksheets/sheet2.xml").unwrap(),
        &mut sheet2_xml,
    )
    .unwrap();
    assert!(
        sheet2_xml.contains("mergeCell"),
        "merged cells in SURAT MASUK must be preserved"
    );
    assert!(
        sheet2_xml.contains("A7:A20"),
        "FEB month merge A7:A20 must be preserved"
    );
}

#[test]
fn new_file_register_has_same_headers_and_rows() {
    let dir = temp_test_dir("new_register");
    let path = dir.join("register_baru.xlsx");
    create_new_register(&path, "SURAT MASUK", &[um_bbm_new_row(), second_new_row()]).unwrap();

    let names = sheet_names(&path).unwrap();
    assert_eq!(names, vec!["SURAT MASUK"]);

    let s = read_sheet(&path, "SURAT MASUK").unwrap();
    assert_eq!(s.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 2);
    assert_eq!(s.rows[0].pengirim, "Fakultas");
    assert_eq!(s.rows[0].no, Some(1));
    assert_eq!(s.rows[1].pengirim, "Departemen TEP");
    assert_eq!(s.rows[1].no, Some(2));
}

#[test]
fn write_back_creates_backup_first() {
    let copy = copy_fixture_xlsx("backup_check");
    assert!(!backup_exists_next_to(&copy));
    append_row(&copy, "SURAT MASUK", &um_bbm_new_row()).unwrap();
    assert!(backup_exists_next_to(&copy));
}

#[test]
fn next_no_starts_at_one_for_empty_month_and_increments_max() {
    assert_eq!(next_no(&[]), 1);
    let s = read_sheet(&fixture_xlsx(), "SURAT MASUK").unwrap();
    let mei_rows: Vec<_> = s
        .rows
        .iter()
        .filter(|r| r.tanggal_masuk_text.ends_with("/05/2026"))
        .cloned()
        .collect();
    assert_eq!(next_no(&mei_rows), 5);
}

#[test]
fn append_to_full_month_group_shifts_rows_and_expands_merges() {
    // APRIL spans A26:A33 and all 8 rows (No 1..8) are occupied, so appending to APRIL
    // must insert row 34, expand A26:A33 -> A26:A34, and shift MEI (A34:A40 -> A35:A41).
    let copy = copy_fixture_xlsx("append_april_full");
    let april_row = NewRow {
        bulan: "APRIL".to_string(),
        tanggal_masuk_text: "30/04/2026".to_string(),
        jenis: "Undangan".to_string(),
        nama_kegiatan: "Rapat Evaluasi Akhir April".to_string(),
        pengirim: "Fakultas".to_string(),
        file_surat: "9. Rapat Evaluasi Akhir April.pdf".to_string(),
    };
    append_row(&copy, "SURAT MASUK", &april_row).unwrap();

    let s = read_sheet(&copy, "SURAT MASUK").unwrap();
    assert_eq!(s.rows.iter().filter(|r| !r.jenis.is_empty()).count(), 33);
    let added = s
        .rows
        .iter()
        .find(|r| r.file_surat == april_row.file_surat)
        .expect("new APRIL row missing");
    assert_eq!(added.no, Some(9));

    // UM BBM (originally row 35) must still read identically after shifting down 1 row.
    let um_bbm = s
        .rows
        .iter()
        .find(|r| r.file_surat == "2. Undangan UM BBM.pdf")
        .expect("UM BBM row missing after shift");
    assert_eq!(um_bbm.no, Some(2));
    assert_eq!(um_bbm.tanggal_masuk_text, "13/05/2026");

    let file = std::fs::File::open(&copy).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let mut sheet2_xml = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("xl/worksheets/sheet2.xml").unwrap(),
        &mut sheet2_xml,
    )
    .unwrap();
    assert!(sheet2_xml.contains(r#"ref="A26:A34""#));
    assert!(sheet2_xml.contains(r#"ref="A35:A41""#));
}

#[test]
fn append_to_missing_month_creates_new_group_with_no_1() {
    // SURAT MASUK has no JUNI group, so appending JUNI creates one at the bottom with No = 1.
    let copy = copy_fixture_xlsx("append_juni_new");
    let juni_row = NewRow {
        bulan: "JUNI".to_string(),
        tanggal_masuk_text: "05/06/2026".to_string(),
        jenis: "Pemberitahuan".to_string(),
        nama_kegiatan: "Pemberitahuan Libur Semester".to_string(),
        pengirim: "Universitas".to_string(),
        file_surat: "1. Pemberitahuan Libur Semester.pdf".to_string(),
    };
    append_row(&copy, "SURAT MASUK", &juni_row).unwrap();

    let s = read_sheet(&copy, "SURAT MASUK").unwrap();
    let added = s
        .rows
        .iter()
        .find(|r| r.file_surat == juni_row.file_surat)
        .expect("JUNI row missing");
    assert_eq!(added.month_label.as_deref(), Some("JUNI"));
    assert_eq!(added.no, Some(1));
}
