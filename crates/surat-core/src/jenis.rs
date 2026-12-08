use crate::model::Jenis;

/// SURAT MASUK vocabulary from `docs/evidence-excel-pdf.md` §3.
pub const JENIS_MASUK_VOCABULARY: &[&str] = &["Undangan", "Pemberitahuan", "Dispensasi"];

/// SURAT KELUAR vocabulary from `docs/evidence-excel-pdf.md` §3 (exact spellings preserved).
pub const JENIS_KELUAR_VOCABULARY: &[&str] = &[
    "Permohonan Delegasi Lomba",
    "Undangan",
    "Peminjaman Sarana dan Prasarana",
    "Dispensasi Kuliah",
    "Surat Izin Kegiatan",
    "Surat Izin Survei",
    "Surat Permohonan Juri",
    "Surat Permohonan Lapangan Voli",
    "Surat Kunjungan Industri",
    "Proposal FESKREF#10",
    "Peminjaman Gedung RCE Center Malang",
    "SURAT MOU",
    "Permohononan Peminjaman Lapangan",
];

/// Combined vocabulary (MASUK 3 + KELUAR 13, deduplicated; exact spellings preserved).
pub const JENIS_VOCABULARY: &[&str] = &[
    "Undangan",
    "Pemberitahuan",
    "Dispensasi",
    "Permohonan Delegasi Lomba",
    "Peminjaman Sarana dan Prasarana",
    "Dispensasi Kuliah",
    "Surat Izin Kegiatan",
    "Surat Izin Survei",
    "Surat Permohonan Juri",
    "Surat Permohonan Lapangan Voli",
    "Surat Kunjungan Industri",
    "Proposal FESKREF#10",
    "Peminjaman Gedung RCE Center Malang",
    "SURAT MOU",
    "Permohononan Peminjaman Lapangan",
];

fn normalize_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Classifies `hal` using case-insensitive longest-prefix matching against `vocabulary`.
/// Never falls back to first-word extraction; unrecognized text returns `Jenis::Unknown`.
pub fn classify_jenis(hal: &str, vocabulary: &[&str]) -> Jenis {
    let normalized = normalize_ws(hal);
    if normalized.is_empty() {
        return Jenis::Unknown(String::new());
    }
    let lower_hal = normalized.to_lowercase();

    let mut best: Option<(&str, usize)> = None;
    for &entry in vocabulary {
        let norm_entry = normalize_ws(entry);
        if norm_entry.is_empty() {
            continue;
        }
        let lower_entry = norm_entry.to_lowercase();
        if let Some(rest) = lower_hal.strip_prefix(&lower_entry) {
            let valid_boundary = rest
                .chars()
                .next()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
            if valid_boundary {
                let len = lower_entry.len();
                if best.map(|(_, best_len)| len > best_len).unwrap_or(true) {
                    best = Some((entry, len));
                }
            }
        }
    }

    match best {
        Some((matched, _)) => Jenis::Known(matched.to_string()),
        None => Jenis::Unknown(normalized),
    }
}
