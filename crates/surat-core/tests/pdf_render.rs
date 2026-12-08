use std::path::PathBuf;

use surat_core::pdf_render::{pdf_page_count, render_pdf_page};

fn fixture_pdf() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("Undangan_UM_BBM.pdf")
}

#[test]
fn um_bbm_pdf_renders_page_1_with_non_blank_pixels() {
    let pdf = fixture_pdf();
    let pages = pdf_page_count(&pdf).unwrap();
    assert_eq!(pages, 2, "Undangan_UM_BBM.pdf has 2 pages (letter + lampiran)");

    let img = render_pdf_page(&pdf, 0, 1.5).unwrap();
    assert!(img.width > 500 && img.height > 700, "unexpected size {}x{}", img.width, img.height);
    assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);

    // Must contain dark ink pixels (not a blank white image)
    let dark_pixels = img
        .rgba
        .chunks_exact(4)
        .filter(|px| px[0] < 100 && px[1] < 100 && px[2] < 100 && px[3] > 200)
        .count();
    assert!(
        dark_pixels > 5_000,
        "rendered page looks blank (dark_pixels={dark_pixels})"
    );
}

#[test]
fn out_of_range_page_returns_error() {
    let pdf = fixture_pdf();
    assert!(render_pdf_page(&pdf, 99, 1.0).is_err());
}
