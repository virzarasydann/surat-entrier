use std::path::PathBuf;

use surat_core::jenis::{classify_jenis, JENIS_VOCABULARY};
use surat_core::letter::{parse_letter_file, parse_letter_text};
use surat_core::model::Jenis;

fn fixture_pdf() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("Undangan_UM_BBM.pdf")
}

#[test]
fn um_bbm_pdf_parses_all_fields() {
    let l = parse_letter_file(&fixture_pdf()).unwrap();
    assert_eq!(l.source_filename.as_deref(), Some("Undangan_UM_BBM.pdf"));
    assert_eq!(l.nomor.as_deref(), Some("13.5.8/UN32.1.1/KM/2026"));
    assert_eq!(l.hal.as_deref(), Some("Undangan UM BBM"));
    assert_eq!(l.jenis, Jenis::Known("Undangan".into()));
    assert_eq!(l.tanggal_surat.as_deref(), Some("13 Mei 2026"));
    assert_eq!(l.tanggal_kegiatan.as_deref(), Some("13 Mei 2026"));
    assert!(
        l.acara
            .as_deref()
            .unwrap_or("")
            .contains("Koordinasi UM BBM"),
        "unexpected acara: {:?}",
        l.acara
    );
    assert_eq!(l.kepada.as_deref(), Some("Daftar Terlampir"));
}

#[test]
fn empty_text_pdf_leaves_all_fields_empty() {
    let l = parse_letter_text("");
    assert!(
        l.nomor.is_none()
            && l.hal.is_none()
            && l.tanggal_surat.is_none()
            && l.tanggal_kegiatan.is_none()
            && l.acara.is_none()
            && l.kepada.is_none()
    );
    assert!(matches!(l.jenis, Jenis::Unknown(_)));
}

#[test]
fn classify_uses_longest_prefix_not_first_word() {
    assert_eq!(
        classify_jenis("Surat Izin Kegiatan First Gathering ACE", JENIS_VOCABULARY),
        Jenis::Known("Surat Izin Kegiatan".into())
    );
    assert_eq!(
        classify_jenis("Peminjaman Sarana dan Prasarana Aula", JENIS_VOCABULARY),
        Jenis::Known("Peminjaman Sarana dan Prasarana".into())
    );
    assert_eq!(
        classify_jenis("Dispensasi Kuliah Mahasiswa TEP", JENIS_VOCABULARY),
        Jenis::Known("Dispensasi Kuliah".into())
    );
    assert_eq!(
        classify_jenis("Dispensasi Rapat Kerja Fakultas", JENIS_VOCABULARY),
        Jenis::Known("Dispensasi".into())
    );
    assert_eq!(
        classify_jenis("  surat   mou   kerjasama ", JENIS_VOCABULARY),
        Jenis::Known("SURAT MOU".into())
    );
    assert_eq!(
        classify_jenis("Permohononan Peminjaman Lapangan Basket", JENIS_VOCABULARY),
        Jenis::Known("Permohononan Peminjaman Lapangan".into())
    );
    assert_eq!(
        classify_jenis("Hal Aneh Sekali", JENIS_VOCABULARY),
        Jenis::Unknown("Hal Aneh Sekali".into())
    );
}

#[test]
fn parses_date_range_and_multiline_yth() {
    let sample = "\
Nomor : 01/HMD-TEP/I/2026
Malang, 24 Januari 2026
Hal : Undangan Pameran Pascadiklat
Yth.
Ketua HMD TEP FIP UM
di tempat

hari/tanggal : Kamis - Minggu, 29 Januari s.d 1 Februari 2026
acara : Pameran Pascadiklat Himafo 42
";
    let l = parse_letter_text(sample);
    assert_eq!(l.nomor.as_deref(), Some("01/HMD-TEP/I/2026"));
    assert_eq!(l.tanggal_surat.as_deref(), Some("24 Januari 2026"));
    assert_eq!(l.jenis, Jenis::Known("Undangan".into()));
    assert_eq!(l.kepada.as_deref(), Some("Ketua HMD TEP FIP UM"));
    assert_eq!(
        l.tanggal_kegiatan.as_deref(),
        Some("29 Januari s.d 1 Februari 2026")
    );
    assert_eq!(l.acara.as_deref(), Some("Pameran Pascadiklat Himafo 42"));
}

#[test]
fn blank_yth_and_body_tanggal_do_not_capture_wrong_lines() {
    let sample = "\
Nomor : 09/HMD-TEP/III/2026
Yth.
Hal : Pemberitahuan Jadwal

Dengan hormat,
Sehubungan dengan kegiatan yang dilaksanakan pada:
Tanggal : 20 Maret 2026
";
    let l = parse_letter_text(sample);
    assert_eq!(l.nomor.as_deref(), Some("09/HMD-TEP/III/2026"));
    assert_eq!(l.hal.as_deref(), Some("Pemberitahuan Jadwal"));
    assert!(
        l.kepada.is_none(),
        "blank Yth. must not steal Hal line, got: {:?}",
        l.kepada
    );
    assert!(
        l.tanggal_surat.is_none(),
        "body event Tanggal: must not populate tanggal_surat, got: {:?}",
        l.tanggal_surat
    );
}
