use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use crate::jenis::{classify_jenis, JENIS_VOCABULARY};
use crate::model::{CoreError, Jenis, Letter, Result};

const INDONESIAN_MONTHS: &str =
    r"Januari|Februari|Pebruari|Maret|April|Mei|Juni|Juli|Agustus|September|Oktober|November|Nopember|Desember";

fn re_nomor() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^\s*nomor\s*:\s*(.+)$").unwrap())
}

fn re_hal() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^\s*(?:peri)?hal\s*:\s*(.+)$").unwrap())
}

fn re_trailing_id_date() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!(
            r"(?i)\s+(\d{{1,2}}\s+(?:{INDONESIAN_MONTHS})\s+\d{{4}})\s*$"
        ))
        .unwrap()
    })
}

fn re_id_date_line() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!(
            r"(?i)^\s*(?:tanggal\s*:\s*|[A-Za-z.\s]+,\s*)?(\d{{1,2}}\s+(?:{INDONESIAN_MONTHS})\s+\d{{4}})\s*$"
        ))
        .unwrap()
    })
}

fn re_hari_tanggal() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^\s*(?:hari\s*[,/&]\s*tanggal|tanggal\s+kegiatan)\s*:\s*(.+)$").unwrap()
    })
}

fn re_weekday_prefix() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let day = r"(?:Senin|Selasa|Rabu|Kamis|Jum'?at|Sabtu|Minggu|Ahad)";
        Regex::new(&format!(
            r"(?i)^{day}(?:\s*(?:-|–|—|s\.?d\.?|sampai(?:\s+dengan)?)\s*{day})?\s*,\s*"
        ))
        .unwrap()
    })
}

fn re_acara() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^\s*acara\s*:\s*(.+)$").unwrap())
}

fn re_yth() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^\s*(?:kepada\s+)?yth\.?\s*:?\s*(.*)$").unwrap())
}

fn re_lampiran_heading() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^\s*lampiran(?:\s+\d+|\s*:.*)?\s*$").unwrap())
}

pub fn extract_pdf_text(path: &Path) -> Result<String> {
    pdf_extract::extract_text(path).map_err(|e| CoreError::Pdf(e.to_string()))
}

pub fn parse_letter_file(path: &Path) -> Result<Letter> {
    let text = extract_pdf_text(path)?;
    let mut letter = parse_letter_text(&text);
    letter.source_filename = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned());
    Ok(letter)
}

pub fn parse_letter_text(text: &str) -> Letter {
    let all_lines: Vec<&str> = text.lines().collect();

    // Stop before a standalone attachment (`Lampiran`) section so attachment headers
    // do not populate missing main-letter fields.
    let body_end = all_lines
        .iter()
        .position(|line| {
            let trimmed = line.trim();
            // Avoid matching "Lampiran : 1 lembar" in the letter header block.
            !trimmed.contains(':') && re_lampiran_heading().is_match(trimmed)
        })
        .unwrap_or(all_lines.len());
    let lines = &all_lines[..body_end];

    let mut nomor: Option<String> = None;
    let mut tanggal_surat: Option<String> = None;
    let mut hal: Option<String> = None;
    let mut tanggal_kegiatan: Option<String> = None;
    let mut acara: Option<String> = None;
    let mut kepada: Option<String> = None;
    let mut in_body = false;

    for (idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower_line = line.to_lowercase();
        if is_body_marker(&lower_line) {
            in_body = true;
        }

        if nomor.is_none() {
            if let Some(cap) = re_nomor().captures(line) {
                let val = clean_spaces(&cap[1]);
                if let Some(dcap) = re_trailing_id_date().captures(&val) {
                    let date_match = dcap.get(0).unwrap();
                    let num_part = val[..date_match.start()].trim();
                    if !num_part.is_empty() {
                        nomor = Some(num_part.to_string());
                    }
                    if tanggal_surat.is_none() {
                        tanggal_surat = Some(clean_spaces(&dcap[1]));
                    }
                } else if !val.is_empty() {
                    nomor = Some(val);
                }
                continue;
            }
        }

        if hal.is_none() {
            if let Some(cap) = re_hal().captures(line) {
                let val = clean_spaces(&cap[1]);
                if !val.is_empty() {
                    hal = Some(val);
                }
                continue;
            }
        }

        if tanggal_kegiatan.is_none() {
            if let Some(cap) = re_hari_tanggal().captures(line) {
                in_body = true;
                let val = strip_weekday(&clean_spaces(&cap[1]));
                if !val.is_empty() {
                    tanggal_kegiatan = Some(val);
                }
                continue;
            }
        }

        if acara.is_none() {
            if let Some(cap) = re_acara().captures(line) {
                in_body = true;
                let val = clean_spaces(&cap[1]);
                if !val.is_empty() {
                    acara = Some(val);
                }
                continue;
            }
        }

        if kepada.is_none() {
            if let Some(cap) = re_yth().captures(line) {
                let inline = clean_spaces(&cap[1]);
                if !inline.is_empty() {
                    kepada = Some(inline);
                } else {
                    for next in lines.iter().skip(idx + 1) {
                        let next_trimmed = clean_spaces(next);
                        if next_trimmed.is_empty() {
                            continue;
                        }
                        let lower = next_trimmed.to_lowercase();
                        if is_yth_stop_line(&lower) {
                            break;
                        }
                        kepada = Some(next_trimmed);
                        break;
                    }
                }
                continue;
            }
        }

        if tanggal_surat.is_none() && !in_body {
            if let Some(cap) = re_id_date_line().captures(line) {
                tanggal_surat = Some(clean_spaces(&cap[1]));
            }
        }
    }

    let jenis = match hal.as_deref() {
        Some(h) => classify_jenis(h, JENIS_VOCABULARY),
        None => Jenis::Unknown(String::new()),
    };

    Letter {
        source_filename: None,
        nomor,
        hal,
        jenis,
        tanggal_surat,
        tanggal_kegiatan,
        acara,
        kepada,
    }
}

fn is_body_marker(lower: &str) -> bool {
    lower.starts_with("dengan hormat")
        || lower.starts_with("mengharapkan")
        || lower.starts_with("sehubungan")
        || lower.starts_with("bersama ini")
        || lower.starts_with("assalamu")
        || lower.starts_with("dalam rangka")
        || lower == "pada:"
        || lower.ends_with("pada:")
}

fn is_yth_stop_line(lower: &str) -> bool {
    is_body_marker(lower)
        || lower == "di"
        || lower.starts_with("di ")
        || lower.starts_with("salam ")
        || lower.starts_with("nomor")
        || lower.starts_with("hal")
        || lower.starts_with("perihal")
        || lower.starts_with("lampiran")
        || lower.starts_with("sifat")
        || lower.starts_with("tanggal")
        || lower.starts_with("hari")
        || lower.starts_with("pukul")
        || lower.starts_with("tempat")
        || lower.starts_with("acara")
}

fn clean_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_weekday(s: &str) -> String {
    re_weekday_prefix().replace(s, "").trim().to_string()
}
