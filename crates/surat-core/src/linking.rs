use std::collections::HashSet;

use chrono::NaiveDate;

use crate::model::{ExportRow, Jenis, Letter, Link, LinkConfidence, NewRow, Row};

/// Minimum normalized character length for substring containment fuzzy matching.
pub const FUZZY_MIN_SUBSTRING_LEN: usize = 6;
/// Minimum overlap ratio (shared distinctive tokens / min token count) for fuzzy matching.
pub const FUZZY_TOKEN_OVERLAP_THRESHOLD: f32 = 0.65;
/// Minimum shared distinctive tokens required for token-based fuzzy matching.
pub const FUZZY_MIN_SHARED_TOKENS: usize = 2;

const STOP_WORDS: &[&str] = &[
    "surat",
    "undangan",
    "pemberitahuan",
    "dispensasi",
    "permohonan",
    "kegiatan",
    "acara",
    "hmd",
    "tep",
    "fip",
    "um",
    "tahun",
    "periode",
    "ormawa",
    "dan",
    "untuk",
    "yang",
    "di",
    "ke",
    "dari",
    "pdf",
    "docx",
];

pub fn link_letters(rows: &[Row], letters: &[Letter]) -> Vec<Link> {
    let mut links = Vec::new();
    let mut used_rows = HashSet::new();
    let mut used_letters = HashSet::new();

    // Pass 1a: exact filename match (trimmed, case-insensitive).
    for (l_idx, letter) in letters.iter().enumerate() {
        let Some(fname) = letter.source_filename.as_deref() else {
            continue;
        };
        let target = fname.trim().to_lowercase();
        if target.is_empty() {
            continue;
        }
        if let Some(r_idx) = rows.iter().enumerate().find_map(|(i, row)| {
            if !used_rows.contains(&i) && row.file_surat.trim().to_lowercase() == target {
                Some(i)
            } else {
                None
            }
        }) {
            used_rows.insert(r_idx);
            used_letters.insert(l_idx);
            links.push(Link {
                row_index: r_idx,
                letter_index: l_idx,
                confidence: LinkConfidence::Filename,
            });
        }
    }

    // Pass 1b: normalized filename match (strips leading "<digits>. " register prefixes and `_`).
    for (l_idx, letter) in letters.iter().enumerate() {
        if used_letters.contains(&l_idx) {
            continue;
        }
        let Some(fname) = letter.source_filename.as_deref() else {
            continue;
        };
        let norm_letter = normalize_filename(fname);
        if norm_letter.is_empty() {
            continue;
        }
        if let Some(r_idx) = rows.iter().enumerate().find_map(|(i, row)| {
            if !used_rows.contains(&i) {
                let norm_row = normalize_filename(&row.file_surat);
                if !norm_row.is_empty() && norm_row == norm_letter {
                    return Some(i);
                }
            }
            None
        }) {
            used_rows.insert(r_idx);
            used_letters.insert(l_idx);
            links.push(Link {
                row_index: r_idx,
                letter_index: l_idx,
                confidence: LinkConfidence::Filename,
            });
        }
    }

    // Pass 2: fuzzy match on Nama Kegiatan vs letter Hal / Acara.
    let mut candidates: Vec<(f32, usize, usize)> = Vec::new();
    for (l_idx, letter) in letters.iter().enumerate() {
        if used_letters.contains(&l_idx) {
            continue;
        }
        for (r_idx, row) in rows.iter().enumerate() {
            if used_rows.contains(&r_idx) {
                continue;
            }
            if let Some(score) = fuzzy_kegiatan_score(row, letter) {
                candidates.push((score, r_idx, l_idx));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));

    for (_score, r_idx, l_idx) in candidates {
        if used_rows.contains(&r_idx) || used_letters.contains(&l_idx) {
            continue;
        }
        used_rows.insert(r_idx);
        used_letters.insert(l_idx);
        links.push(Link {
            row_index: r_idx,
            letter_index: l_idx,
            confidence: LinkConfidence::Fuzzy,
        });
    }

    links
}

pub fn unlinked_letters(rows: &[Row], letters: &[Letter]) -> Vec<usize> {
    let linked: HashSet<usize> = link_letters(rows, letters)
        .into_iter()
        .map(|l| l.letter_index)
        .collect();
    (0..letters.len())
        .filter(|i| !linked.contains(i))
        .collect()
}

pub fn new_row_from_letter(letter: &Letter) -> ExportRow {
    let tanggal_masuk = letter
        .tanggal_surat
        .as_deref()
        .and_then(format_as_ddmmyyyy)
        .unwrap_or_default();
    let bulan = month_banner_from_date_str(&tanggal_masuk)
        .or_else(|| {
            letter
                .tanggal_surat
                .as_deref()
                .and_then(month_banner_from_date_str)
        })
        .unwrap_or_default();
    let hal = match &letter.jenis {
        Jenis::Known(k) => k.clone(),
        Jenis::Unknown(u) => u.clone(),
    };
    let acara = letter
        .acara
        .clone()
        .or_else(|| letter.hal.clone())
        .unwrap_or_default();

    ExportRow {
        no: None,
        instansi: String::new(),
        no_surat: letter.nomor.clone().unwrap_or_default(),
        hal,
        tanggal_masuk,
        tanggal_kegiatan: letter.tanggal_kegiatan.clone().unwrap_or_default(),
        acara,
        kepada: letter.kepada.clone().unwrap_or_default(),
        bulan,
    }
}

pub fn excel_new_row_from_letter(letter: &Letter, pengirim: &str) -> NewRow {
    let tanggal_masuk_text = letter
        .tanggal_surat
        .as_deref()
        .and_then(format_as_ddmmyyyy)
        .unwrap_or_default();
    let bulan = excel_month_label_from_date_str(&tanggal_masuk_text)
        .or_else(|| {
            letter
                .tanggal_surat
                .as_deref()
                .and_then(excel_month_label_from_date_str)
        })
        .unwrap_or_default();
    let jenis = match &letter.jenis {
        Jenis::Known(k) => k.clone(),
        Jenis::Unknown(_) => String::new(),
    };
    let nama_kegiatan = letter
        .hal
        .clone()
        .or_else(|| letter.acara.clone())
        .unwrap_or_default();

    NewRow {
        bulan,
        tanggal_masuk_text,
        jenis,
        nama_kegiatan,
        pengirim: pengirim.trim().to_string(),
        file_surat: letter.source_filename.clone().unwrap_or_default(),
    }
}

/// Combines a confirmed Excel row with an optional linked letter into a Word `ExportRow`.
/// Month grouping follows the month of `tanggal_masuk` (never the Excel `Bulan` column).
pub fn merge_row_and_letter(row: &Row, letter: Option<&Letter>) -> ExportRow {
    let hal = letter
        .and_then(|l| match &l.jenis {
            Jenis::Known(k) if !k.is_empty() => Some(k.clone()),
            _ => None,
        })
        .unwrap_or_else(|| row.jenis.clone());

    let acara = letter
        .and_then(|l| l.acara.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| row.nama_kegiatan.clone());

    let bulan = month_banner_from_date_str(&row.tanggal_masuk_text).unwrap_or_default();

    ExportRow {
        no: row.no,
        instansi: row.pengirim.clone(),
        no_surat: letter.and_then(|l| l.nomor.clone()).unwrap_or_default(),
        hal,
        tanggal_masuk: row.tanggal_masuk_text.clone(),
        tanggal_kegiatan: letter
            .and_then(|l| l.tanggal_kegiatan.clone())
            .unwrap_or_default(),
        acara,
        kepada: letter.and_then(|l| l.kepada.clone()).unwrap_or_default(),
        bulan,
    }
}

/// Parses a `DD/MM/YYYY` or Indonesian long date (`13 Mei 2026`) into a `NaiveDate`.
pub fn parse_date_str(input: &str) -> Option<NaiveDate> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    // YYYY-MM-DD / YYYY/MM/DD (ISO) or DD/MM/YYYY / DD-MM-YYYY
    for sep in ['/', '-'] {
        let parts: Vec<&str> = s.split(sep).collect();
        if parts.len() == 3 {
            let p0 = parts[0].trim();
            let p1 = parts[1].trim();
            let p2 = parts[2].trim();
            if p0.len() == 4 {
                if let (Ok(y), Ok(m), Ok(d)) = (
                    p0.parse::<i32>(),
                    p1.parse::<u32>(),
                    p2.parse::<u32>(),
                ) {
                    if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                        return Some(date);
                    }
                }
            } else if let (Ok(d), Ok(m), Ok(y)) = (
                p0.parse::<u32>(),
                p1.parse::<u32>(),
                p2.parse::<i32>(),
            ) {
                if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                    return Some(date);
                }
            }
        }
    }

    // Indonesian long format: "<dd> <Bulan> <yyyy>"
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.len() >= 3 {
        if let (Ok(d), Some(m), Ok(y)) = (
            tokens[0].parse::<u32>(),
            parse_indonesian_month(tokens[1]),
            tokens[2].parse::<i32>(),
        ) {
            return NaiveDate::from_ymd_opt(y, m, d);
        }
    }
    None
}

pub fn format_as_ddmmyyyy(input: &str) -> Option<String> {
    parse_date_str(input).map(|d| d.format("%d/%m/%Y").to_string())
}

pub fn indonesian_month_banner(month: u32) -> Option<&'static str> {
    match month {
        1 => Some("JANUARI"),
        2 => Some("FEBRUARI"),
        3 => Some("MARET"),
        4 => Some("APRIL"),
        5 => Some("MEI"),
        6 => Some("JUNI"),
        7 => Some("JULI"),
        8 => Some("AGUSTUS"),
        9 => Some("SEPTEMBER"),
        10 => Some("OKTOBER"),
        11 => Some("NOVEMBER"),
        12 => Some("DESEMBER"),
        _ => None,
    }
}

pub fn excel_month_label(month: u32) -> Option<&'static str> {
    match month {
        1 => Some("JAN"),
        2 => Some("FEB"),
        3 => Some("MARET"),
        4 => Some("APRIL"),
        5 => Some("MEI"),
        6 => Some("JUNI"),
        7 => Some("JULY"),
        8 => Some("AUGUST"),
        9 => Some("SEPT"),
        10 => Some("OKT"),
        11 => Some("NOV"),
        12 => Some("DEC"),
        _ => None,
    }
}

pub fn month_banner_from_date_str(input: &str) -> Option<String> {
    use chrono::Datelike;
    parse_date_str(input)
        .and_then(|d| indonesian_month_banner(d.month()))
        .map(ToOwned::to_owned)
}

pub fn excel_month_label_from_date_str(input: &str) -> Option<String> {
    use chrono::Datelike;
    parse_date_str(input)
        .and_then(|d| excel_month_label(d.month()))
        .map(ToOwned::to_owned)
}

pub fn parse_indonesian_month(name: &str) -> Option<u32> {
    match name.trim().to_lowercase().as_str() {
        "jan" | "januari" | "january" => Some(1),
        "feb" | "februari" | "pebruari" | "february" => Some(2),
        "mar" | "maret" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "mei" | "may" => Some(5),
        "jun" | "juni" | "june" => Some(6),
        "jul" | "juli" | "july" => Some(7),
        "agu" | "ags" | "agustus" | "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "okt" | "oktober" | "oct" | "october" => Some(10),
        "nov" | "november" | "nopember" => Some(11),
        "des" | "desember" | "dec" | "december" => Some(12),
        _ => None,
    }
}

fn normalize_filename(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Strip optional leading register index like "2. " or "03. " or "10. "
    let stripped = strip_leading_index_prefix(trimmed);
    stripped
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn strip_leading_index_prefix(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i < bytes.len() && bytes[i] == b'.' {
        let rest = &s[i + 1..];
        if rest.starts_with(' ') || rest.starts_with('_') {
            return rest.trim_start_matches([' ', '_']);
        }
    }
    s
}

fn normalize_phrase(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn distinctive_tokens(s: &str) -> HashSet<String> {
    normalize_phrase(s)
        .split_whitespace()
        .filter(|t| t.len() >= 2 && !STOP_WORDS.contains(t))
        .map(ToOwned::to_owned)
        .collect()
}

fn fuzzy_kegiatan_score(row: &Row, letter: &Letter) -> Option<f32> {
    let row_norm = normalize_phrase(&row.nama_kegiatan);
    if row_norm.len() < FUZZY_MIN_SUBSTRING_LEN {
        return None;
    }

    let letter_texts: Vec<&str> = [letter.hal.as_deref(), letter.acara.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .collect();

    if letter_texts.is_empty() {
        return None;
    }

    let mut best: Option<f32> = None;
    for text in letter_texts {
        let norm = normalize_phrase(text);
        if norm.len() >= FUZZY_MIN_SUBSTRING_LEN
            && (row_norm.contains(&norm) || norm.contains(&row_norm))
        {
            let ratio = (row_norm.len().min(norm.len()) as f32)
                / (row_norm.len().max(norm.len()) as f32);
            let score = 0.8 + 0.2 * ratio;
            best = Some(best.map_or(score, |b| b.max(score)));
            continue;
        }

        let row_toks = distinctive_tokens(&row.nama_kegiatan);
        let let_toks = distinctive_tokens(text);
        let min_len = row_toks.len().min(let_toks.len());
        if min_len >= FUZZY_MIN_SHARED_TOKENS {
            let shared = row_toks.intersection(&let_toks).count();
            if shared >= FUZZY_MIN_SHARED_TOKENS {
                let overlap = shared as f32 / min_len as f32;
                if overlap >= FUZZY_TOKEN_OVERLAP_THRESHOLD {
                    best = Some(best.map_or(overlap, |b| b.max(overlap)));
                }
            }
        }
    }

    best
}
